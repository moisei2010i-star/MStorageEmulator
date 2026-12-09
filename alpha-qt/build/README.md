# Build inputs

Each source archive includes the module's CMake files and upstream build
scripts. Qt Base is built first, then dependent modules are configured
against that Qt installation with qt-configure-module. Qt Translations
uses lrelease from Qt Tools. The SDK target is Linux RHEL 8.10 GCC x86_64.

The Alpha tag packaging script records the application build, library and
plugin selection and post-install RPATH changes. The SDK build options,
source pins and any package-specific patch set have to be established
separately. Read evidence/SDK.md for the evidence and gaps. These scripts
are provided as materials for the published Alpha and need not be run to
install it or to replace an ABI-compatible library.
