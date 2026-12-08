# MStorageEmulator

[Русский](README.ru.md)

**v0.5.0-alpha** · **MOISEI** · Linux x86_64

MStorageEmulator models virtual HDD and NAND SSD devices on Linux. It persists
data in local images, models I/O timing, and displays disk or NAND activity in
one Qt Quick application with English and Russian interfaces.

## Run

Download the Linux x86_64 `.run` file and its SHA-256 file from Releases.
Verify the download and launch it as your desktop user:

```bash
sha256sum -c MStorageEmulator-v0.5.0-alpha-linux-x86_64.run.sha256
chmod +x MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
./MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
```

The launcher extracts to a private temporary directory. If your temporary
filesystem disallows execution, set `MSTORAGE_RUNTIME_DIR` to an executable,
writable directory. Qt settings and virtual projects use the existing 0.5
directories. Qt and Rust build tools are unnecessary for the release file.

The host needs glibc 2.35 or later, SQLite, and the Wayland or X11 desktop libraries and
graphics drivers. Virtual block-device attachment additionally uses Linux NBD,
polkit with an authentication agent, udev, kmod and util-linux. RAID 0 uses
mdadm. Creating ext4 uses e2fsprogs. Local emulation works without attachment.

## Alpha status

The release was tested on CachyOS x86_64 with kernel 7.3.6-1-cachyos and
glibc 2.44 on Wayland and XWayland, and in an Ubuntu 22.04 userspace
with offscreen rendering. English localization still has known gaps. This release keeps the existing
0.5 project format and emulation behavior. Privileged NBD attachment, ext4
mounting and RAID 0 require separate host integration testing. See
[packaging details](packaging/README.md) for the tested environments and build
instructions.
