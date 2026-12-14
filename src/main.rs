use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        process::exit(if args.is_empty() { 1 } else { 0 });
    }

    // Parse: support both `perms file +x` and `perms +x file`
    let (path_str, mode_change) = parse_args(&args);

    let path = Path::new(&path_str);

    // Apply mode change first if requested
    if let Some(change) = mode_change {
        if let Err(e) = apply_mode_change(path, &change) {
            eprintln!("error: failed to change mode: {e}");
            process::exit(1);
        }
        println!("Updated permissions for {}", path.display());
    }

    // Always show the (new) permissions
    match show_permissions(path) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("error: {e}");
            process::exit(1);
        }
    }
}

fn parse_args(args: &[String]) -> (String, Option<String>) {
    if args.len() == 1 {
        return (args[0].clone(), None);
    }

    if args.len() == 2 {
        let a = &args[0];
        let b = &args[1];

        // Detect which one looks like a mode change
        let a_is_mode = is_mode_change(a);
        let b_is_mode = is_mode_change(b);

        if a_is_mode && !b_is_mode {
            return (b.clone(), Some(a.clone()));
        }
        if b_is_mode && !a_is_mode {
            return (a.clone(), Some(b.clone()));
        }
        // Ambiguous or both modes — treat first as path, second as mode
        return (a.clone(), Some(b.clone()));
    }

    // Fallback
    (args[0].clone(), args.get(1).cloned())
}

fn is_mode_change(s: &str) -> bool {
    if s.starts_with('+') || s.starts_with('-') || s.starts_with('=') {
        return true;
    }
    // Octal mode: 3 or 4 digits, all 0-7
    if s.len() == 3 || s.len() == 4 {
        s.chars().all(|c| c.is_ascii_digit() && c <= '7')
    } else {
        false
    }
}

fn apply_mode_change(path: &Path, change: &str) -> io::Result<()> {
    let meta = fs::metadata(path)?;
    let mut perms = meta.permissions();
    let current = perms.mode();

    let new_mode = if change.starts_with('+') || change.starts_with('-') || change.starts_with('=') {
        apply_symbolic(current, change)
    } else {
        // Octal
        parse_octal(change).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, format!("invalid octal mode: {change}"))
        })?
    };

    perms.set_mode(new_mode);
    fs::set_permissions(path, perms)?;
    Ok(())
}

fn apply_symbolic(current: u32, change: &str) -> u32 {
    let mode = current & 0o777; // only permission bits

    let (op, bits) = match change.chars().next() {
        Some('+') => ('+', &change[1..]),
        Some('-') => ('-', &change[1..]),
        Some('=') => ('=', &change[1..]),
        _ => return current,
    };

    let mut mask = 0u32;
    for c in bits.chars() {
        match c {
            'r' => mask |= 0o444,
            'w' => mask |= 0o222,
            'x' => mask |= 0o111,
            'X' => {
                // +X: add execute only where already readable (common chmod behavior)
                if (mode & 0o444) != 0 {
                    mask |= 0o111;
                }
            }
            's' => mask |= 0o6000, // setuid/setgid (simplified)
            't' => mask |= 0o1000, // sticky
            _ => {}
        }
    }

    match op {
        '+' => mode | mask,
        '-' => mode & !mask,
        '=' => {
            // Keep special bits, replace rwx
            (mode & 0o7000) | (mask & 0o777)
        }
        _ => mode,
    }
}

fn parse_octal(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 8).ok()
}

fn show_permissions(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?; // don't follow symlink for the entry itself
    let is_symlink = meta.file_type().is_symlink();

    // For the actual content permissions we may want the followed one, but
    // show both when it's a symlink.
    let target_meta = if is_symlink {
        fs::metadata(path).ok()
    } else {
        Some(meta.clone())
    };

    let display_meta = target_meta.as_ref().unwrap_or(&meta);

    let mode = display_meta.permissions().mode();
    let file_type = file_type_char(&meta);

    println!("File: {}", path.display());
    if is_symlink {
        if let Ok(target) = fs::read_link(path) {
            println!("Type: symbolic link -> {}", target.display());
        } else {
            println!("Type: symbolic link");
        }
    } else {
        println!("Type: {}", type_name(&meta));
    }

    println!();
    println!("Permissions: {}{}  ({:04o})", file_type, mode_string(mode), mode & 0o7777);
    println!("Octal:       {:04o}", mode & 0o7777);

    // Special bits
    let mut special = Vec::new();
    if mode & 0o4000 != 0 { special.push("setuid"); }
    if mode & 0o2000 != 0 { special.push("setgid"); }
    if mode & 0o1000 != 0 { special.push("sticky"); }
    if !special.is_empty() {
        println!("Special:     {}", special.join(", "));
    }

    // Owner / group (numeric only — no extra deps)
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        println!();
        println!("Owner:       uid {}", display_meta.uid());
        println!("Group:       gid {}", display_meta.gid());
    }

    println!();
    println!("Size:        {} bytes", display_meta.len());
    if let Ok(modified) = display_meta.modified() {
        if let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH) {
            println!("Modified:    {} (unix timestamp)", duration.as_secs());
        }
    }

    Ok(())
}

fn file_type_char(meta: &fs::Metadata) -> char {
    if meta.file_type().is_dir() {
        'd'
    } else if meta.file_type().is_symlink() {
        'l'
    } else if meta.file_type().is_file() {
        '-'
    } else {
        '?'
    }
}

fn type_name(meta: &fs::Metadata) -> &'static str {
    if meta.is_dir() {
        "directory"
    } else if meta.is_file() {
        "regular file"
    } else {
        "other"
    }
}

fn mode_string(mode: u32) -> String {
    let mut s = String::with_capacity(9);
    let bits = [
        (0o400, 'r'), (0o200, 'w'), (0o100, 'x'),
        (0o040, 'r'), (0o020, 'w'), (0o010, 'x'),
        (0o004, 'r'), (0o002, 'w'), (0o001, 'x'),
    ];
    for (bit, ch) in bits {
        if mode & bit != 0 {
            // Special treatment for setuid/setgid/sticky on execute positions
            s.push(if ch == 'x' {
                if bit == 0o100 && mode & 0o4000 != 0 { 's' }
                else if bit == 0o010 && mode & 0o2000 != 0 { 's' }
                else if bit == 0o001 && mode & 0o1000 != 0 { 't' }
                else { 'x' }
            } else {
                ch
            });
        } else {
            s.push(if ch == 'x' {
                if bit == 0o100 && mode & 0o4000 != 0 { 'S' }
                else if bit == 0o010 && mode & 0o2000 != 0 { 'S' }
                else if bit == 0o001 && mode & 0o1000 != 0 { 'T' }
                else { '-' }
            } else {
                '-'
            });
        }
    }
    s
}

fn print_help() {
    let _ = writeln!(
        io::stdout(),
        r#"perms — explore and modify file permissions

USAGE:
    perms <file>                 Show permissions of a file
    perms <file> +x              Make executable (chmod +x)
    perms +x <file>              Same as above
    perms <file> -x              Remove execute permission
    perms <file> 755             Set absolute octal mode
    perms <file> +rw             Add read+write (and other simple combinations)

EXAMPLES:
    perms script.sh
    perms script.sh +x
    perms +x script.sh
    perms mydir 755

Notes:
  - Works on Unix-like systems (uses mode bits)
  - Shows setuid/setgid/sticky bits correctly
  - Zero dependencies
"#
    );
}