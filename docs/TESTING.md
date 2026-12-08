# Test environment and compatibility

## Test environment

Physical laptop, observed 2026-12-09. Device serials and unique identifiers
are intentionally omitted. Hardware inventory used read-only system metadata.
Drive workloads used temporary image files only.

| Component | Configuration |
| --- | --- |
| Laptop | ASUS TUF Gaming F17 FX707ZC4 |
| CPU | Intel Core i5-12500H, 12 cores and 16 logical threads, x86_64 |
| RAM | 16 GB installed class, DDR4. Linux reported 15,972,424 KiB of usable RAM. |
| Graphics | Intel Alder Lake-P GT2 Iris Xe integrated GPU, shared system memory. NVIDIA GeForce RTX 3050 Laptop GPU, 4096 MiB dedicated VRAM, driver 620.85.02. |
| Storage models | Micron 2400 MTFDKBA512QFM, exposed as 476.9 GiB, and ADATA LEGEND 900, exposed as 1.9 TiB. Both NVMe, negotiated PCIe 16.0 GT/s ×4 (Gen 4). Rated media throughput was not sampled. |
| Filesystem | Btrfs on the home workspace. The large-logical-capacity probe used tmpfs. |
| OS | CachyOS rolling, kernel 7.3.8-1-cachyos, glibc 2.44, KDE Plasma 6.8.4 |
| Qt | 6.8.3 bundled in the portable file. Host SDK 6.12.1. |
| Session and power | KDE Wayland, XWayland used for window-timed measurements. AC online, balanced profile, CPU governor powersave. |

## Results

| Environment | Evidence |
| --- | --- |
| Physical CachyOS laptop | Released download matched SHA-256. Portable extraction, Wayland GUI captures, XWayland GUI and measurement runs. Rust unit/integration suite and safe Unix-socket verifiers. |
| Ubuntu 22.04.5 isolated userspace, earlier release verification | Same released artifact. Offscreen language and NAND checks and Unix-socket HDD/SSD verifiers passed. 26 Rust tests passed and the ext4 test was skipped because of the fixed path to mkfs.ext4. The environment used the CachyOS host kernel. |
| Virtual machine | No VM run was performed. |
| Arch Linux, Debian, Fedora, Linux Mint, openSUSE | Candidate platforms with the required host ABI and desktop libraries. Independent runs on these distributions were not performed. |
| Kernel NBD, mounting, mdadm | Implementation and UI reviewed. This audit exercised the socket transport and modeled project configuration. Privileged attachment, mounting and array creation were outside the test run. |

## Requirements

A Linux x86_64 desktop with glibc 2.35 or later, SQLite and the desktop graphics
libraries. For X11, the Qt XCB plugin may require libxcb-cursor and libxkbcommon-x11.
Wayland needs the corresponding client stack. The portable loader needs Bash,
GNU-style core utilities, tar and gzip, plus a writable directory permitting
execution. An installed SDK or compiler is only required for source development.

No formal minimum RAM or GPU model was established. Start with one small
virtual disk, check free memory and filesystem headroom, and increase device
count gradually. A multi-core host with a functioning desktop graphics stack
and free backing storage is recommended for larger projects. The laptop
inventory above describes measured evidence, not a minimum specification.

See [performance measurements](PERFORMANCE.md) and
[packaging details](../packaging/README.md).

### Scope of the checks

- 27 Rust tests rerun on CachyOS. The unit suite includes geometry, mechanics,
  wear, sector accuracy, NAND scheduling, thermal throttling, FTL persistence,
  TRIM, garbage collection and sparse-capacity behavior.
- 21 configuration probes matched expected acceptance or rejection. These
  include HDD capacity, geometry, RPM, cache, head count and wear boundaries,
  SSD alignment, page size, physical reserve, channel count, block size and
  throttle ordering, and SSD project buffer, RAID count and stripe validation.
- Three command-line checks passed: HDD socket/persistence, SSD socket/FTL
  persistence and rollback under an injected file-size limit.
- The GUI review covered 13 captured windows or views, including the two
  workspaces, project creation, presets, drive settings, RAID connection,
  sector and NAND maps, temperatures, language, monitor and interface settings.
- 21 resource runs over seven scenarios are tabulated separately. These are
  measurement repetitions, independent of the validation probes above.

| Function group | Evidence |
| --- | --- |
| 1. HDD wizard, presets and parameter validation | GUI preset and invalid-input check; geometry probes |
| 2. SSD profiles, capacity wizard and defaults | Catalog tests; wizard GUI check |
| 3. Image persistence and reopening | Both socket verifiers and SSD GUI reopen test |
| 4. HDD exact sector map, heat history and allocation | Sector GUI check, heat tests and ext4 unit test |
| 5. HDD spindle, seek and multiple heads | Mechanics and pipelined multihead tests |
| 6. HDD wear, manual damage and I/O errors | Health GUI and wear/error tests |
| 7. SSD page and block maps | Compact-map tests and measured GUI checks |
| 8. SSD channel scheduling and timing | Scheduling regressions and local socket traffic |
| 9. SSD TRIM, garbage collection and retention of live data | Rust and SSD socket tests |
| 10. Simulated temperature and throttling | Thermal tests and component dialog |
| 11. Throughput, IOPS and latency presentation | Real local read/write activity and dashboard capture |
| 12. Multi-drive monitor and interface scaling | GUI lifecycle, scaling and scrolling check |
| 13. English/Russian selection and preferences | Language-switch check, saved settings and real captures |
| 14. Socket read, write, FUA and FLUSH | Both non-privileged verifiers |
| 15. Resource admission and rollback | Boundary probes and file-size failure injection |
| 16. RAID 0 configuration | Connection dialog and count/chunk validation; no kernel array created |
