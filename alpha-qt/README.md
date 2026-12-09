# Qt corresponding-source companion for MStorageEmulator v0.5.0-alpha

Source companion for the existing private release. The Qt Wayland wl-shell plugin licensing discrepancy is documented in evidence/SDK.md. This companion applies
to the existing MStorageEmulator-v0.5.0-alpha-linux-x86_64.run:

```text
SHA-256 ff02a25d29e30aa6f2d112e782c62b7f43f57b40da29d0747acdc4a152ecbdb1
```

- sources/qt contains the five official Qt 6.8.3 source archives shipped in
  the Alpha. Keep their source and build scripts intact.
- notices contains the notices shipped in Alpha, including the Qt GPL and
  LGPL texts, Rust notices and the ICU notice.
- build contains the release-tag launcher and packaging recipe. These inputs
  package prebuilt Qt libraries and change their RPATH. SDK build information
  is documented under evidence.
- build/BUILD-QT.md documents the compatible-library build procedure.
- REPLACE-QT.md gives the replacement instructions for the existing runtime.

For public distribution, publish the completed companion alongside the binary
download, without extra charge, and identify this exact SHA-256. Keep a direct
source link accessible for as long as the corresponding binary is offered.
