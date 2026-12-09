# Replace a Qt library in the Alpha

Use a new empty location for extraction. Keep projects and settings outside
that directory.

```sh
./MStorageEmulator-v0.5.0-alpha-linux-x86_64.run --extract ./mstorage-alpha-extracted
```

Build or obtain an interface-compatible Qt library for Linux x86_64. Close
the application and put the replacement in the extracted lib/ directory
under the same SONAME filename. Keep the Qt libraries and plugins ABI
compatible with one another. Keep bin/qt.conf with the extracted executable
so it finds its QML imports, platform plugins and translations.

```sh
./mstorage-alpha-extracted/bin/MStorageEmulator
```

Run the extracted executable for further tests. Running the original .run
again starts its original runtime. LGPL permits modifying the covered
libraries and reverse engineering the combined work to debug those changes.
