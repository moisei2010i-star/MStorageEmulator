# Contributing to MStorageEmulator

Open an issue for reproducible bugs, feature proposals, and corrections to a drive preset. Use either English or Russian. For a change that affects image compatibility, timing, or privileged device attachment, describe the proposed behavior in an issue before submitting a patch.

## Prepare a change

- Keep the patch focused. Describe the affected mode, configuration and observed behavior.
- Preserve the ability to open existing supported project formats. Explain any proposed on-disk migration or change to NBD behavior.
- For new presets, cite a manufacturer product page or datasheet. Identify which values come from the source and which are modeling assumptions.
- Update both interface languages for visible text and both language sections of the README when changing setup or usage.
- Run `cargo test --locked` and the relevant non-privileged checks in [Test environment and compatibility](docs/TESTING.md). Use fresh temporary virtual images for reproduction.

## Submit a report or patch

Include the application version, Linux distribution and Qt version as applicable. List checks run and provide minimal steps that reproduce the issue. Review logs and screenshots for usernames, absolute local paths, secrets and image contents before attaching them. Keep virtual disk images, generated builds, personal settings and the development archive out of a pull request.
