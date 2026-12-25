# Changelog

## 0.6.1-alpha.1

- Added rotating local diagnostics for the GUI, engine, NBD and Native helper.
- Добавлен локальный журнал с ротацией для интерфейса, движка, NBD и системного помощника.


## 0.6.0-alpha.1

- Rootless per-drive NBD for HDD and SSD with QEMU addresses and optional Native mode.
- Экспорт HDD и SSD по NBD без root, адреса для QEMU и дополнительный режим Native.
- CachyOS, 7200 RPM, no cache, 128 synchronous 4 KiB reads at (71 × i mod 2048) × 4096. Mean 9.138 ms on 0.5.4 private socket, 9.140 ms on preview Rootless. Single offscreen run, no kernel attachment.
- CachyOS, 7200 об/мин, без кэша, 128 синхронных чтений 4 КиБ по адресу (71 × i mod 2048) × 4096. Среднее 9,138 мс через внутренний сокет 0.5.4 и 9,140 мс через Rootless предварительной сборки. Один прогон offscreen без подключения к ядру.

## 0.5.4

- Launch the main window directly from an AppImage. Keep the optional .run installer build and the existing 0.5 data locations. Stage the helper outside FUSE and report missing NBD support.
- AppImage открывает главное окно сразу. Сохранены сборка .run и пути данных 0.5. Помощник запускается вне FUSE, при отсутствии NBD выводится пояснение.

## Documentation updates

- Made the bilingual download and first-run guide independent of release filenames and recorded clean-VM verification of the published build.

- Consolidated English and Russian usage instructions and added the Alpha parameter reference, engineering notes, screenshots and measurements.

## 0.5.3

**Interface space optimization / Оптимизация пространства в интерфейсе**

- Reduced spacing in the project sidebar, HDD controls and SSD workspace.
- Fit more projects and drive rows on screen at the same interface scale.

## 0.5.2

- Added an English and Russian setup window to the single-file Linux package.
- Added user-local installation and updates with a desktop launcher.
- Added portable launch with an optional separate data folder alongside the application.

## 0.5.1

- Fixed project deletion when the confirmation dialog passed the creation wizard's path instead of the selected project path.
- Added visible project deletion and folder buttons to the HDD and SSD workspaces.

## 0.5.0-alpha

- Renamed the application and its build targets to MStorageEmulator. The previous 0.5 project formats and settings namespace remain compatible.
- Added an English interface and an in-app English/Russian selector shared by the HDD and SSD workspaces.
- Added bilingual setup documentation, current screenshots, manufacturer references and GitHub contribution templates.

### HDD

- Models seek, spindle acceleration, rotational latency and sustained transfer, with up to eight independently scheduled heads per disk.
- Provides 60 educational presets, exact sector inspection, ext4 allocation maps for supported layouts, write history, heat and wear maps, and controlled injection of virtual sector defects.

### SSD

- Models sparse NAND, page-level FTL, read-modify-write, TRIM, on-demand garbage collection, erase wear and block retirement.
- Persists NAND pages and mapping changes together in SQLite WAL transactions. NBD exposes read, write, FUA, flush and discard.
- Provides a FIFO controller per SSD, parallel channels within a command, component temperatures, modeled throttling, and live I/O statistics.
- Offers exact pages and whole-device NAND overviews in the same GPU-rendered view. The catalog contains 47 profiles and 14 capacity presets from 128 MiB to 1 TiB.

See the [current feature limits](docs/STATUS.md) and [preset assumptions](docs/PRESETS.md).
