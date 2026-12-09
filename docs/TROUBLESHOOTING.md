# Troubleshooting & known issues

| Symptom or constraint | Cause and affected scope | Safe response | Status |
| --- | --- | --- | --- |
| English labels include awkward or mixed-language text | Catalog coverage and local Linux diagnostic strings vary. Observed in English captions and status text. | Use the in-app Russian selector if helpful. Include the specific text and screen in a report. | Open |
| Different SSD names behave alike | The catalog contains 47 names for 42 distinct modeled configurations. | Compare the fields and profile notes before selecting. | Documented |
| X11 fails to initialize the Qt platform plugin | Missing host XCB/XKB libraries can prevent launch. | Use the applicable desktop libraries or the Wayland session. Read the launcher's dependency output. | Host-dependent |
| NBD attachment, ext4 or RAID cannot find a system command | The helper expects certain binaries in `/usr/bin`. Some distributions use `/usr/sbin`. | Use local image/simulation mode on affected hosts. Report the missing path and distro. | Open portability issue |
| No ext4 allocation map | Requires a supported ext4 image or supported RAID 0 mapping. Written history is independent of the filesystem. | Use the written-sector map or a supported ext4 layout. | Documented |
| RAID 0 shown as disconnected | The project can describe an array before Linux attaches it. | Treat aggregate raw capacity as preliminary. The mounted filesystem and usable capacity need actual OS attachment. | Expected |
| SSD temperature differs from laptop telemetry | The NAND/controller values are calculated virtual temperatures. | Compare model runs with the same thermal inputs. Use host tools for physical telemetry. | Expected |
| Short measurements vary | UI rendering, host load, buffering, sync, SQLite and scheduling affect wall time. | Run repeated workloads and report sampling and host conditions. | Documented |

## Capacity, timing and failure behavior

| Problem | Cause and trigger | Consequence | Prevention or response | Audit status |
| --- | --- | --- | --- | --- |
| Virtual capacity exceeds free storage | Sparse HDD files and sparse SSD page allocation defer consumption | A project can be created even if writing its entire logical address space is impossible on the current backing filesystem | Keep free space, write bounded test ranges, monitor allocated bytes including WAL | An empty 1 TiB SSD was created with about 6.0 GiB free in the temporary filesystem. Database used 36,864 bytes after close. |
| Backing storage cannot complete a write | Quota, file size limit or host allocation failure | A write or flush can fail. The socket transport can return an I/O error. | Preserve headroom and close cleanly. Avoid benchmarking on a nearly full filesystem. | Injected file-size failure and rollback passed. A real disk-full event was not run. |
| Very high model rate with lower throughput | Rates are timing inputs, and timing sums exclude some wall-clock host overhead | Measured throughput can remain far below the configured ceiling | Compare end-to-end time with the same workload and report timing and storage separately | A 10⁹ MiB/s SSD rate was accepted; eight 4 KiB durable writes achieved about 4.67 MiB/s in one short probe. |
| Too many drives or buffers | HDD uses memory and FD admission estimates; SSD limits aggregate estimated buffers | Project creation can be rejected despite valid individual device fields | Reduce counts, block size, cache or capacity | A 40-drive default SSD manifest exceeded the aggregate limit and was rejected before opening files. Actual system OOM was not induced. |
| Extra heads do not yield proportional throughput | Shared spindle, request ordering and conflicts limit scheduling; more workers and GUI work use CPU | Parallel independent work may improve, but ordered writes and synchronous storage constrain scaling | Compare equal queue depth and vary one setting at a time | Multihead regression passed. The resource scenario changed both device count and view, so it cannot isolate the effect of heads. |
| Extremely wide timing range allows implausible devices | Educational validation bounds are broader than commercial designs | Accepted values are useful for controlled experiments and may produce long waits or unrealistic timing | Begin with presets and change one parameter per experiment | 100,000 RPM and 1 B/s head processing passed HDD validation without executing those configurations. |

For reports, include the application version, distribution and the smallest virtual project that reproduces the problem.
