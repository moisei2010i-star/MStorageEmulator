# Third-party components and licensing

A project-wide license has not been declared. The third-party components
retain their own licenses and notices.

The Cargo resolution includes libraries under MIT, Apache-2.0 alternatives
and several additional terms. Foldhash is Zlib, memchr offers Unlicense or MIT,
and unicode-ident includes Unicode-3.0 alongside its MIT/Apache terms. Check
the exact version and metadata of each dependency in Cargo.lock and retain
the notices from the exact distributed crate sources.

The portable file dynamically links Qt 6.8.3 and includes Qt modules, ICU 73.2,
Qt source archives and license notices, and Rust notices. The workstation's
SQLite, glibc and graphics libraries are supplied by the host. The bundle
can be extracted to inspect its sources and replace compatible shared
libraries. See [packaging notices](../packaging/THIRD-PARTY.txt).

Distribution of the portable bundle is subject to the applicable Qt and
other third-party terms, including any obligations for source and notices.
See the [distribution notices](../packaging/THIRD-PARTY.txt).

## Cargo dependency license metadata

| Package | Locked version | Declared license |
| --- | --- | --- |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| fallible-iterator | 0.3.0 | MIT/Apache-2.0 |
| fallible-streaming-iterator | 0.1.9 | MIT/Apache-2.0 |
| foldhash | 0.1.5 | Zlib |
| hashbrown | 0.15.5 | MIT OR Apache-2.0 |
| hashlink | 0.10.0 | MIT OR Apache-2.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libsqlite3-sys | 0.35.0 | MIT |
| memchr | 2.8.3 | Unlicense OR MIT |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| rusqlite | 0.37.0 | MIT |
| serde | 1.0.229 | MIT OR Apache-2.0 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 |
| smallvec | 1.16.5 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| vcpkg | 0.2.15 | MIT/Apache-2.0 |
| zmij | 1.0.23 | MIT |

## Portable artifact verification

For the published v0.5.0-alpha artifact, the five Qt 6.8.3 source archives
matched the SHA-256 files published by Qt. The checked modules were Qt Base,
Declarative, SVG, Translations and Wayland. Their source archives include
license texts and material that may have different terms from the runtime
binaries. A source tree can contain GPL tools and compositor code that do
not form part of the application's linked runtime.

ELF metadata confirms dynamic linkage to Qt and an origin-relative library
search path. In an extracted copy of the bundle, a Qt Quick Controls shared
library with an added test section loaded and passed the language check.
This demonstrates replacement of a compatible shared library. It does not
reconstruct the Qt SDK build.

| Component | Redistribution considerations |
| --- | --- |
| Qt runtime, plugins and translations | Verify the applicable license option and notices for every shipped file. When relying on LGPL, provide the applicable GPL and LGPL texts, corresponding source and any required build information. Preserve compatible library replacement and debugging rights. |
| ICU 73.2 | Retain its Unicode license and third-party notices, including the applicable data notices. |
| Rust dependencies | Preserve the copyright and license notices required by the chosen terms. Where using Apache-2.0, retain applicable notices and comply with the requirements for modified files. |
| Host SQLite, glibc, C++ runtime, desktop and graphics libraries | These are loaded from the system. The bundle does not supply their shared library files. Any later bundling requires a separate redistribution review. |

A separate license for original project code is possible in principle where
the linked runtime is available under compatible terms, such as LGPL, and
its conditions are met. The project terms cannot narrow third-party rights.
Before public distribution, confirm the official SDK build inputs and
corresponding-source coverage for the exact shipped binaries and embedded
components, and complete the binary-to-license inventory for Qt plugins,
translations and assets. This verification does not establish that the
current bundle has completed that compliance review.
