# Launcher

One program for people who still have Windows or another Linux: `leven-os.exe` and `leven-os.flatpak`. It says whether Leven OS fits the computer and where it could go, downloads it, checks that it is genuine and makes a flash drive to install from.

**It never changes the disks of the computer, only a flash drive the person chose and agreed to erase.** Restarting straight into the installer is switched off (`RESTART` in `helper/src/main.rs`) until a safe return to Windows and Linux is proven, see specification 27.

## One installer, not two
| What | Where it comes from |
|---|---|
| Pages "Where to install" and "Is everything right?", first screen, frame, progress | `../qml/`, the same files the installer uses |
| What may be installed where | `../helper/src/drives.rs`, the only copy of the rules |
| Look | [design](https://github.com/Leven-OS/design), built with `PORTABLE` (without KDE) |
| Only here | `qml/Sticks.qml`, `qml/FlashDrive.qml`, downloading (`src/`), facts about disks from Windows and from Flatpak, the check of the signature and writing the flash drive (`helper/`) |

`src/launcher.h` answers the shared pages under the name `Installer`, with the same properties as `../src/installer.h`.

## Making a flash drive
- Offered are only drives that call themselves removable, are out of use and large enough (`sticks` in `../helper/src/drives.rs`). External disks are not offered, somebody could have backups on them.
- Before writing the drive is looked up again and compared with what the person saw.
- The beginning is written last, so a drive pulled out halfway does not start a computer. Then everything is read back and compared with the signed offer.
- Linux: UDisks2 opens the one drive and asks for the password; the program itself has no access to disks, also in Flatpak.
- Windows: the helper starts once more as administrator and takes the one job through a pipe. **Off in normal builds**, because it was never tried on a real Windows: there the program only explains how to write the file. `-DLEVEN_WINDOWS_STICKS=ON` turns it on for a trial in a virtual machine.

## Where it downloads from
Nowhere yet: Leven OS isn't published, so a normal build only checks the computer. A build that downloads needs both:

- `LEVEN_RELEASE_URL`: https address of the offer, a small JSON file. Its [minisign](https://jedisct1.github.io/minisign/) signature is next to it with `.minisig`, the image too.
- `LEVEN_RELEASE_KEY`: the public key. The secret one never belongs in a repository.

```json
{"product":"leven-os","version":"26.12","architecture":"x86_64","file":"leven-26.12.iso","size":3509760000,"sha256":"…","expires":1800000000}
```
With `"part": N` the image lies next to the offer in pieces of N bytes, `<file>.001`, `<file>.002` and on (GitHub takes at most 2 GiB a file). `size` and `sha256` stay those of the whole image.

An offer that is changed, signed by somebody else or past `expires` (seconds since 1970) is refused before downloading. The image is compared with `size` and `sha256`; what does not match is removed.

## Build
Ubuntu 26.04. `<parts>` is a folder with `platform` and `design` side by side.

```bash
cmake -S . -B build -G Ninja -DPARTS=<parts> && ninja -C build && ctest --test-dir build   # to try it here
bash packaging/flatpak.sh <parts> build-flatpak                                              # leven-os.flatpak
bash packaging/windows.sh <Qt for MinGW> build-windows -DPARTS=<parts>                       # leven-os.exe
```
Qt for MinGW is the official build of the same version as Qt in the system, for example `aqt install-qt windows desktop 6.10.2 win64_mingw -m qtshadertools`. What else is needed is at the top of each script. The exe isn't signed, Windows will warn about it.

## Test
```bash
options=$(bash tests/release.sh release)       # a pretended release and a throwaway key
cmake -S . -B build -G Ninja -DPARTS=<parts> $options && ninja -C build
RELEASE=$PWD/release LAUNCHER=$PWD/build bash <leven>/tree/tools/test-linux/shell.sh tests/scenario-launcher.sh <folder for screenshots> 1366 768
```
