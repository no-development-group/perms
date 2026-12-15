# perms
A command that shows info about a file, including:
- Name
- Type
- Permissions
- File owner(s)
- Size
- Modification date (unix timstamp)

# How to use this:
You should have rustup installed, so you can run this:
```sh
cargo install --git https://github.com/no-development-group/perms
```
Now you can run ``perms`` everywhere, like this:
```sh
perms MyScript.py
```

and get an output like this:
```
File: src/main.rs
Type: regular file

Permissions: -rw-rw-r--  (0664)
Octal:       0664

Owner:       uid 1000
Group:       gid 1000

Size:        8011 bytes
Modified:    1797286357 (unix timestamp)
```
*this output is from main.rs*

# Updating
This project will be maintained. Updates will be uncommon, but in the case of an update you can either:

Reinstall
```sh
cargo install --git https://github.com/no-development-group/perms
```

> [!TIP]
> Using `cargo-update` is recommended; it is easier and can update more than just `perms`.

> [!CAUTION]
> ``cargo update`` currently has an issue ([#350](https://github.com/nabijaczleweli/cargo-update/issues/350)), so seeing something like this should be expected until it is fixed:
> ```
> Package  Installed                                 Latest                                                       Needs update
> perms    9a9f639726f8c6e78846791774015d278c5696ec  git error: there is no TLS stream available; class=Ssl (16)  No
> ```

To update multiple crates from git repos, you can install `cargo-update`:
```sh
cargo install cargo-update
```

To update everything from git repos
```sh
cargo install-update --all --git
```