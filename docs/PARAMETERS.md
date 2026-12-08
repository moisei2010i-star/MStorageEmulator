# Drive configuration reference

Values below are for the v0.5.0-alpha engine. Defaults are the Rust defaults unless the wizard differs. MiB and TiB use powers of 1024. A field without an explicit upper limit still has finite numeric representation and can be constrained by the other fields. Validator acceptance does not imply a realistic product or a feasible workload.

## HDD

Source: [model.rs](../src/model.rs), `Config::default` and `Geometry::new`. The project wizard initially applies a preset, which can override these defaults.

| Setting | Default | Engine domain | Effect and validation |
| --- | ---: | --- | --- |
| Capacity | 64 MiB | 8 MiB–1 TiB | Must align to the sector, fit the calculated tracks and pass the project memory estimate. Image length is logical capacity. |
| Logical sector | 512 B | 512 or 4096 B | Sets command alignment, map granularity and the number of sectors on each track. |
| Platter diameter | 95 mm | 20–1000 mm | Sets outer radius and available radial travel. |
| Inner radius | 15 mm | ≥1 mm and < diameter/2 | Sets the inner limit of usable tracks. |
| Track pitch | 0.085 mm | ≥0.0001 mm | A finer pitch fits more tracks. The radial interval and pitch must yield at most 1,000,000 tracks. |
| Linear density | 8,000 bit/mm | ≥1 bit/mm | Controls sectors on each track. The requested capacity can exceed what a geometry fits. |
| Spindle speed | 7,200 RPM | 1–100,000 RPM | Sets rotational arrival and sector window. Extreme values are synthetic. |
| Spindle acceleration | 14,400 RPM/s | finite, >0 | Sets spin-up time. |
| Spindle braking | 14,400 RPM/s | finite, >0 | Sets spindle deceleration when the target is reduced. |
| Carriage speed | 1,200 mm/s | finite, >0 | Caps peak radial speed; a short seek may use a lower peak. |
| Carriage acceleration / braking | 18,000 / 18,000 mm/s² | both finite, >0 | Set the ramp segments of a seek. |
| Settle time | 0.3 ms | 0–1,000 ms | Wait after a nonzero seek. Rust stores seconds. |
| Head processing rate | 300,000,000 B/s | finite, ≥1 B/s | Limits processing per head. The GUI uses MiB/s. It does not change the platter sector clock. |
| Queue | 64 requests | 1–1024 | Bounds pending work. Overlapping writes and flush fences constrain dispatch. |
| Read cache | 0 MiB | 0–256 MiB | Read-result cache. Overlapping writes invalidate entries. |
| Independent heads | 1 | 1–8 | Controls available workers with distinct angular stations. All share one spindle model. |
| Wear enabled | Off | Boolean | Enables simulated wear on writes and weak-sector behavior. |
| Wear limit | 10,000 rewrites | 1–4,294,967,295 | Sets nominal sector lifetime, adjusted by deterministic variation. |
| Wear spread | 20% | 0–90% | Variation around the nominal threshold. |
| Weak threshold | 70% | 1–99% | Damage at which weak-sector behavior starts. |
| Weak retries | 1 revolution | 0–8 | Bounds modeled extra revolutions. |

Manual damage marks a selected LBA range from 1–100%. A value of 100% can make requests fail. Live configuration can update timing and head behavior. Changing recorded disk geometry requires a new disk. HDD project size also depends on the number of bitmaps, cache and file descriptors, independently of sparse file allocation.

## SSD and NAND

Source: [ssd.rs](../src/ssd.rs), `Config::default`, `Config::validate` and `immutable_equal`; [SSD wizard](../gui/SsdPanel.qml). Capacity, sector, page layout and channel hierarchy are fixed after creation.

| Setting | Default | Engine domain | Effect and validation |
| --- | ---: | --- | --- |
| Logical capacity | 128 MiB | 1 MiB–1 PiB | Must align to 512 or 4096 bytes; does not allocate the full payload. |
| Logical sector | 512 B | 512 or 4096 B | Minimum aligned I/O unit; partial-page writes use read-modify-write. |
| NAND page | 16,384 B | power of two, sector size–1 MiB | Programming and mapping granularity. |
| Pages per erase block | 64 | 2–65,536 | Page size × pages per block must be ≤64 MiB. |
| Physical blocks | 160 engine / 162 wizard | ≥ceil(logical pages / pages per block) + 2 | Physical-page count must fit signed 64-bit addressing. More blocks add reserve. |
| Automatic reserve | 25% plus two blocks | 0–100% plus two in wizard | UI calculates the physical block count. The engine receives the resulting count, not a percent. |
| Channels | 4 | 1–4096 | Independent lanes within one host command. |
| Chips per channel | 1 | 1–1024 | Topology and address labeling. Thermal groups may aggregate chips. |
| Dies per chip / planes per die | 1 / 2 | 1–128 each | Address labels, without independent die or plane schedulers. |
| NAND family | TLC | UI: SLC, MLC, TLC, QLC, PLC, custom | Selecting a UI family sets suggested timings; the stored family label alone does not compute timings. |
| Interface model | PCIe Gen 3 in wizard | SATA, PCIe Gen 3/4/5 or custom UI choices | Sets a suggested rate. Linux transport stays NBD. |
| Page read / program | 50 / 600 µs | each finite, >0–10¹² inclusive at upper end | Processing latency before the next dependent NAND event. |
| Block erase | 3,000 µs | finite, >0 and ≤10¹² | Timed block operation during collection, without page transfer. |
| Channel / controller / interface rates | 400 / 2,000 / 3,500 MiB/s | finite, >0 and ≤10¹² | Channel transfer and separate host-path bottleneck. A named profile can override these. |
| Command processing | 10 µs | finite, >0 and ≤10¹² | Initial command overhead. |
| Wear enabled / P/E limit | Off / 3,000 | Boolean / positive integer | Erase wear and block retirement. |
| Wear spread / seed | 20% / 42 | 0–90% / unsigned 64-bit | Deterministic block threshold variation. Seed is stored in configuration. |
| Ambient / initial temperature | 25 / 25 °C | finite, magnitude ≤10⁶ | RC ambient and initial state. |
| Idle / read / write power | 0.3 / 2 / 5 W | finite, 0–10⁶ | Inputs to model heating, not host telemetry. |
| Thermal resistance / heat capacity | 12 K/W / 3 J/K | finite, >0 and ≤10¹² | RC heating and cooling. The wizard also offers cooling choices. |
| Throttle start / end | 70 / 90 °C | finite, magnitude ≤10⁶; end > start | Sets the interval where timing is scaled progressively. |
| Experimental | Off | Boolean | Marks the configuration. Broad numeric limits permit synthetic scenarios. |
| Profile metadata | Empty | strings | Records name, note and source. Metadata alone does not alter I/O. |

The wizard offers capacity shortcuts from 128 MiB to 1 TiB. The project limit is 1–40 SSDs, also subject to a 1 GiB aggregate buffer estimate. The transport caps a request at 32 MiB. Limits on the host filesystem, SQLite and resources still apply.

## Project and RAID geometry

| Setting | Defaults and choices | Effect and limits |
| --- | --- | --- |
| HDD device count | 1 by default, 1–1920 in engine | 1920 is the mdadm 1.2 metadata slot limit used by validation, not a practical capacity estimate. |
| SSD device count | 1 by default, 1–40 | Multiple devices in the wizard select RAID 0. |
| Level | Single, RAID 0 | Stripes data without redundancy. RAID 0 needs at least two members. RAID 1/5/6/10 are unsupported. |
| Stripe/chunk | HDD wizard 64 KiB, SSD wizard 256 KiB | Engine accepts 4, 8, 16, 32, 64, 128, 256, 512 and 1024 KiB. Linux mdadm creates the actual array and may impose additional limits. |
| Number of available NBD devices | Host-dependent | Controlled by kernel/module availability and existing clients. App validation cannot reserve the host's NBD capacity in advance. |
| Filesystem allocation view | ext4, supported layouts | Requires supported image or RAID 0 layout and ext4 features. Written-sector history and ext4 occupancy are separate. |
