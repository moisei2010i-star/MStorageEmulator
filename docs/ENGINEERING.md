# Architecture and mathematical models

The equations describe the emulator’s educational timing and address models.
Real HDD firmware, SSD firmware and host device performance are outside the model.

## Structure

File counts describe the source snapshot tagged [v0.5.0-alpha](https://github.com/moisei2010i-star/MStorageEmulator/tree/v0.5.0-alpha).

| Directory | Files in the measured source snapshot | Purpose |
| --- | ---: | --- |
| `src/` | 13 | Rust library, persistent device models, transport, helper and verifiers |
| `gui/` | 17 | Qt Quick/QML, JavaScript profiles, C++ bridge and scene graph items |
| `tests/` | 6 | Rust catalog tests and QML interaction scenarios |
| `translations/` | 1 | English catalog and runtime string mappings, with Russian source strings in QML |
| `packaging/` | 4 | Portable bundle, launcher and third-party notices |
| `docs/` | 5 | Subsystem guides and engineering references. |

```mermaid
flowchart LR
  Q[QML workspaces and JavaScript presets] --> C[C++ Bridge and Qt Quick renderer]
  C -->|JSON commands and snapshots| R[Rust shared library]
  R --> H[HDD mechanics and health]
  R --> S[SSD timing and NAND FTL]
  H --> I[Raw images and sector maps]
  S --> D[SQLite NAND database]
  K[Linux NBD and optional mdadm] --> P[Polkit-authorized helper]
  P -->|Unix socket per virtual device| R
```

QML owns interactive controls and C++ `Bridge` marshals commands and periodically samples counters. Rendering uses Qt scene graph geometry and device snapshots. Rust owns project state and storage. The separate helper binds Linux's block layer to virtual devices. The GUI is a normal desktop process. The portable loader needs no privilege. The helper is only needed for OS attachment.

## Request path and persistence

```mermaid
sequenceDiagram
  participant OS as Linux client or socket verifier
  participant B as Device socket
  participant E as HDD scheduler or SSD controller
  participant F as Host filesystem
  OS->>B: READ / WRITE / FLUSH
  B->>E: Validate range and sector alignment
  E->>E: Queue, time and execute media work
  E->>F: Read image or persist write and metadata
  F-->>E: Complete or error
  E-->>B: Response
  B-->>OS: Data, success or I/O error
```

HDD images are sparse raw files with a written-sector bitmap and optional health file. SSD projects instead persist physical-page payloads, FTL mappings and block counters in SQLite with WAL and full synchronization. A project manifest and version marker describe the directory. Copy the complete directory only after disconnecting and closing it. The on-disk files are data, and editing one metadata file by hand can invalidate the whole project.

## HDD

Track geometry uses the following radius and sector count before the last
track is clipped to the configured capacity.

```math
r_i = \frac{D}{2} - \left(i + \frac{1}{2}\right)p,
\qquad n_i = \left\lfloor \frac{2\pi r_i \rho}{8S} \right\rfloor.
```

| Model | Variables and units | Implementation |
| --- | --- | --- |
| Track geometry | Radius `rᵢ = D/2 − (i+½)p` (mm), tracks `floor((D/2−r_inner)/p)`. Sector count on a track is `floor(2πrᵢρ/(8S))` where `ρ` is bit/mm and `S` is B/sector. Empty tracks are skipped and the last is trimmed to requested capacity. | [model.rs](../src/model.rs), `Geometry::new` |
| LBA | Prefix sum of prior track sectors selects the track. `s = LBA − track_start`, angle `θ = 2πs/n` rad for `n` track sectors. | `Geometry::locate` |
| Spindle | Convert RPM to rad/s by multiplying by `2π/60`. Ramp duration is `abs((ωtarget−ω0)/a)`. Integrate `ω0·t ± a·t²/2` during the ramp, then add target speed × remaining time. Wrap angle to one turn. | `Spin::at`, `Spin::change` |
| Seek | For distance `d` mm, accelerations `a,b` mm/s², peak speed `v=min(vmax, √(2d/(1/a+1/b)))`. Ramp durations are `v/a`, `v/b`, with cruise `max(0,(d−v(ta+tb)/2)/v)` when `v>0`. Settle follows a nonzero seek. | `Move::new`, `Move::at`; [disk.rs](../src/disk.rs) |
| Rotation | After spin settles, delay is `((θsector−θhead−θspindle) mod 2π)/ω` s. Retries add whole revolutions. | [disk.rs](../src/disk.rs), `Disk::perform` and `station` |
| Transfer | Burst covers the remaining request and track, at most 1 MiB before fault adjustment. Media time `n/(rev_per_s·track_sectors)` s. Additional processing is `max(0,n·S/head_rate−media_time)`. | [disk.rs](../src/disk.rs), `Disk::perform` |
| Scheduling and cache | Heads have independent radial state and angular stations on one spindle. Dispatch avoids conflicting writes and preserves flush ordering. An exact cached read can skip media work; writes invalidate overlapping cached ranges. | [disk.rs](../src/disk.rs), `submit` and `invalidate_cache` |

```mermaid
flowchart LR
  A[LBA request] --> B[Select head and track]
  B --> C[Seek and settle]
  C --> D[Wait for sector]
  D --> E[Transfer bounded burst]
  E --> F[Read or commit image and maps]
```

## SSD, RAID and statistics

| Model | Variables and units | Implementation |
| --- | --- | --- |
| Addressing | Logical pages `ceil(capacity/page_bytes)`. Physical pages `blocks·pages_per_block`. A physical address's block is integer division by pages per block; channel is block modulo channels. | [ssd.rs](../src/ssd.rs), `Config`, `Plan::nand` |
| NAND scheduling | Lane start `max(lane_ready, dependency)` s. End adds `(operation_µs/10⁶ + transfer_s)·slow`. Page transfer is `page_bytes/(channel_MiB_s·2²⁰)` except erase, where it is zero. Command starts after command overhead. Host transfer adds `bytes/(min(controller,interface)·2²⁰)·slow`. | `Plan::nand`, `Plan::transfer` |
| FTL | A write programs a spare physical page then updates its map; partial writes first merge an old logical page. Reads follow the map. TRIM invalidates complete pages or preserves unaffected bytes. On-demand GC relocates live pages, then erases a victim. | [ssd.rs](../src/ssd.rs), write/trim/GC paths and `execute` |
| Thermal | `T(t)=Tamb+PR+(T0−Tamb−PR)exp(−t/(RC))`. Temperature is °C, power W, thermal resistance K/W and capacity J/K. Timing multipliers progress from 1 to 10 between thresholds. | [ssd.rs](../src/ssd.rs), thermal model and plan timing |
| RAID mapping | In the allocation-reader's supported md layout, stripe index is `logical/chunk`; member is `stripe mod member_count`; byte offset is `member_offset+(stripe/member_count)·chunk+logical mod chunk` with integer division. Actual array I/O is handled by Linux md. | [fsmap.rs](../src/fsmap.rs), `Layout::position` |
| Counters | GUI rates are snapshot counter deltas divided by elapsed sample time. Mean latency is cumulative latency divided by operations. SSD write amplification is NAND bytes written / host bytes written, or zero before host writes. Percentiles use the recent bounded latency sample. | [bridge.cpp](../gui/bridge.cpp), `Bridge::sample`; [ssd.rs](../src/ssd.rs), snapshot |

```mermaid
flowchart LR
  Q[One active host command per SSD] --> L[FTL and dependencies]
  L --> C[Parallel channel schedules]
  C --> W[Timing deadline]
  W --> T[SQLite transaction]
  T --> R[Reply and counters]
```

Linux NBD is a block transport. SATA and PCIe options are model inputs. SSD TRIM support is expressed through the NBD command set. GUI sampling, host cache, SQLite synchronization, filesystem allocation and OS scheduling can all affect observed latency. Measured speed is therefore meaningful only with the workload, settings and host stated.

### Transport details

The Unix stream begins with a 24-byte emulator handshake containing the
`MSL05R01` marker, logical byte capacity, sector size and flags.
The helper uses this metadata to configure a virtual Linux NBD device.
The request and reply frames use the Linux NBD wire format. The process
separation allows the same device transport to be exercised by unprivileged
socket verifiers without configuring a kernel device. HDD requests follow
`Disk::serve`; SSD requests follow the generic `serve` in
[block.rs](../src/block.rs). Successful SSD writes publish data and mapping
together. A kernel attachment therefore exposes the virtual media model
through a familiar Linux block interface without a separate physical disk
controller.

```mermaid
flowchart LR
  A[Applications and mounted filesystem] --> B[Optional md RAID 0]
  B --> C[Virtual NBD block devices]
  A -. single drive .-> C
  C --> D[Local NBD streams]
  D --> H[HDD image and maps]
  D --> S[SSD database and WAL]
```
