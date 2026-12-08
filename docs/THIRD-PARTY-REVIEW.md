# Third-party review for public-release preparation

The project itself has no approved license. The separate proposed project
terms remain a review draft. A public repository should use accurate
licensing language and retain third-party notices.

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

Before public redistribution, review the complete Qt obligations, exact
third-party notices and GitHub's terms for public repositories. A future
project license must preserve permissions granted by third-party licenses.
This inventory is not a legal determination.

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
