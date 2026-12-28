# Installer

Installs Leven OS from a flash drive. Part of [Leven OS](https://github.com/Leven-OS).

## What it does
- Language and keyboard, destination, user, summary
- Next to Windows, into free space, or the whole disk
- Explains why a disk cannot be used
- After booting from the flash drive asks whether to install or try the system first

## Layout
| Folder | Contents |
|---|---|
| `qml/` | the steps of the installer |
| `src/` | window logic |
| `helper/` | Rust helper running as administrator: installation, and the rules what may go where |
| `session/` | starts the setup before the desktop on the live system |
| `launcher/` | program for Windows and other Linux systems: checks the computer, downloads the system and makes a flash drive, see its [README](launcher/README.md) |

Translations are in `translations/` folders; texts in code are English.

## Depends on
[design](https://github.com/Leven-OS/design) (elements and colours), [platform](https://github.com/Leven-OS/platform) (`services, language`).

## Build and test
Ubuntu 26.04 with Qt 6 and KF6.

```bash
cmake -S . -B build -G Ninja && ninja -C build && ctest --test-dir build
```
The shared parts are downloaded from Leven-OS. To use local copies, add `-DPARTS=<folder with design and platform>`.
Click tests that need the whole system are in [leven](https://github.com/Leven-OS/leven).

## Before you change it
Look and behaviour: [9. Design language of the apps](https://github.com/Leven-OS/docs/blob/main/docs/specification/09-app-language.md). Shared elements belong to `design`, no private copies here.
The helper erases disks. Every change needs a separate review and a test in a virtual machine, never on a real disk. Specifications: 27, 28.

Licence: GPL-3.0-or-later.
