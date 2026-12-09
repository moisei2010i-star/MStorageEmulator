# Performance on the test laptop

Measured on 2026-12-09 from the downloaded v0.5.0-alpha payload, in KDE Wayland
using XWayland (XCB). See [Test environment](TESTING.md#test-environment).
Three runs per scenario, four samples at one-second intervals after the
window appeared and a 650 ms settling delay. No Linux NBD device was connected.
The application workloads used temporary project copies on the Btrfs workspace and one Unix socket.
Each I/O alternated a durable 16 KiB write with a 16 KiB read. Sequential
access advanced per write/read pair. Random access used seed 501 in the
first 4 MiB. A run used at most 192 requests and 1.5 MiB of payload writes.
The four-drive case displayed the sector inspector at idle. The baseline
was the desktop without a running test application.

![PSS and CPU package power measured on the test laptop](figures/resources-alpha.png)

Bars show the mean over the three run means. Error bars show their minimum
and maximum. This small-sample experiment describes the observed session.

## Process measurements

RSS is resident memory and PSS apportions shared pages. Peak RSS is Linux
VmHWM, including startup. CPU percentage uses deltas in per-process user and
system CPU time; 100% is one logical CPU. CPU peak is the highest four-second
run average. Time to window is X11 window registration after starting the
extracted binary. It excludes payload extraction and does not measure first
frame presentation.

| Scenario | CPU mean / max run (%) | Threads mean / max | RSS mean / peak (MiB) | PSS mean / sampled peak (MiB) | Window mean / max (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline | — | — | — | — | — |
| start screen | 1.3 / 1.5 | 6.0 / 6.0 | 209.2 / 249.0 | 164.7 / 201.8 | 0.424 / 0.668 |
| idle HDD | 7.9 / 8.2 | 9.0 / 9.0 | 201.4 / 201.9 | 154.1 / 157.9 | 0.375 / 0.532 |
| idle SSD | 3.7 / 3.7 | 8.0 / 8.0 | 194.3 / 195.1 | 147.0 / 147.7 | 0.580 / 1.114 |
| HDD sequential | 14.0 / 14.6 | 10.2 / 11.0 | 202.3 / 203.0 | 155.1 / 157.8 | 0.300 / 0.331 |
| SSD random | 6.2 / 6.5 | 8.3 / 9.0 | 200.0 / 200.3 | 152.6 / 153.2 | 0.298 / 0.299 |
| four HDD + map | 15.2 / 15.9 | 16.0 / 16.0 | 230.6 / 272.2 | 180.8 / 219.5 | 0.308 / 0.325 |

## GPU, power and I/O

NVML readings are GPU-wide, including the desktop and other applications.
RAPL measures the Intel CPU package, not the laptop at the wall. GPU power
and package energy cannot be added to infer full-system power. Disk I/O
comes from Linux process I/O accounting, and reads served from cache may
produce zero storage read bytes. Socket throughput counts completed request
payload and is separate from backing-store bytes.

| Scenario | GPU busy mean / peak (%) | VRAM mean / peak (MiB) | GPU watts mean / peak | CPU package mean / max run (W) | CPU package energy mean (J) | Host read / write mean (KiB/s) | Socket requests / mean MiB/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| baseline | 19.8 / 29.0 | 1419.0 / 1422.0 | 8.6 / 8.7 | 9.8 / 10.7 | 39.3 | — | — |
| start screen | 2.6 / 13.0 | 1468.3 / 1469.0 | 17.0 / 19.3 | 10.3 / 11.2 | 41.5 | 0.0 / 0.0 | — |
| idle HDD | 10.6 / 23.0 | 1520.8 / 1617.0 | 17.3 / 20.5 | 11.9 / 13.9 | 47.9 | 6.3 / 0.0 | — |
| idle SSD | 4.4 / 12.0 | 1515.7 / 1519.0 | 15.8 / 19.6 | 9.9 / 10.5 | 40.0 | 0.0 / 0.0 | — |
| HDD sequential | 9.8 / 32.0 | 1534.4 / 1544.0 | 18.1 / 19.9 | 12.4 / 15.8 | 50.3 | 0.0 / 3555.2 | 576 / 1.66 |
| SSD random | 3.5 / 10.0 | 1511.0 / 1511.0 | 17.0 / 19.8 | 9.8 / 10.3 | 39.4 | 0.0 / 3450.7 | 576 / 8.53 |
| four HDD + map | 9.9 / 27.0 | 1526.0 / 1528.0 | 17.6 / 19.7 | 10.9 / 11.3 | 44.1 | 0.0 / 17.9 | — |

No reliable frame-presentation rate or whole-laptop power meter was available.
Package energy and GPU measurements include background load. The baseline is
an observation, and differences between short runs should not be attributed
to the app alone.

## Image footprint

Logical/allocated values below are mean file `st_size`/`st_blocks × 512`.
Values include image/map or NAND/WAL files present during the sample. This is
filesystem accounting and may include copy-on-write or compression effects.

| Scenario | Virtual logical capacity | File bytes / allocated bytes |
| --- | ---: | ---: |
| idle HDD | 64 MiB | 67,125,248 / 0 |
| idle SSD | 8 MiB | 69,632 / 69,632 |
| HDD sequential | 64 MiB | 67,125,248 / 1,576,960 |
| SSD random | 8 MiB | 6,016,720 / 6,017,024 |
| four HDD + map | 32 MiB | 33,562,624 / 0 |

## Repeat the measurement

1. Verify and extract the published bundle, then run its binary in XWayland
   with a fresh configuration directory. Keep other desktop workloads steady.
2. Use a fresh project per run. Use the default 64 MiB HDD, the 8 MiB SSD
   with 4 KiB pages, 40 blocks and two channels, or four independent 8 MiB
   HDD images in a RAID 0 project with four heads per drive. Keep all projects
   detached from Linux NBD.
3. For traffic, use the device's Unix stream with the emulator handshake.
   Follow the request framing in the shipped socket verifiers. Send the
   16 KiB workload described above and wait for each completion.
4. Sample `/proc/PID/stat`, `status`, `smaps_rollup` and `io`, NVML and
   the CPU-package RAPL counter at documented intervals. For RAPL, divide
   the wrap-corrected energy delta by elapsed time. Report unsupported
   readings as unavailable. Repeat each case with three fresh runs.

## Controlled HDD head and queue comparison

![Batch wall time and process CPU time](figures/head-scheduling-alpha.png)

A separate engine-only probe used fresh 64 MiB sparse HDD images, the same
geometry, a 650 ms spin-up wait, and 16 reads of 4 KiB alternating between
fixed widely separated LBAs. Each case ran three times. A pipelined batch
submitted all reads before collecting replies. Process CPU time includes the
Rust engine and its lightweight socket client. The GUI was outside this probe.

| Heads and submission | Wall time mean / max (ms) | Process CPU time mean / max (ms) |
| --- | ---: | ---: |
| 1 head, wait after each request | 602.95 / 603.17 | 4.53 / 4.79 |
| 1 head, pipelined | 602.93 / 603.07 | 3.77 / 4.08 |
| 8 heads, pipelined | 80.94 / 81.03 | 3.15 / 3.84 |

The eight-head batch completed sooner for these independent reads. Cumulative
CPU time did not grow proportionally in this small sample. Writes, overlapping
requests, different seek patterns and GUI activity can change the result.
