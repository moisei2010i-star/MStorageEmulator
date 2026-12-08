# MStorageEmulator

**MOISEI** · **v0.5.0-alpha** · **Alpha** · **Linux x86_64**

MStorageEmulator is a desktop emulator for virtual hard disks and NAND SSDs.
Build a drive from a preset or your own parameters, inspect how it handles
data, and optionally present the virtual device to Linux through NBD.

[EN] [English](#english) | [RU] [Русский](#русский) · [Download v0.5.0-alpha](https://github.com/moisei2010i-star/MStorageEmulator/releases/tag/v0.5.0-alpha)

## English

[Перейти к русской версии](#русский)

### Download and first launch

Download the [application](https://github.com/moisei2010i-star/MStorageEmulator/releases/download/v0.5.0-alpha/MStorageEmulator-v0.5.0-alpha-linux-x86_64.run) and its [SHA-256 file](https://github.com/moisei2010i-star/MStorageEmulator/releases/download/v0.5.0-alpha/MStorageEmulator-v0.5.0-alpha-linux-x86_64.run.sha256) from the
[Alpha release](https://github.com/moisei2010i-star/MStorageEmulator/releases/tag/v0.5.0-alpha)
into the same directory. With GitHub's current private visibility, access to the repository is required. Then run:

```bash
sha256sum -c MStorageEmulator-v0.5.0-alpha-linux-x86_64.run.sha256
chmod +x MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
./MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
```

Continue only if the checksum reports `OK`. The portable launcher extracts
its runtime into a private temporary directory and runs as your desktop user.
It includes Qt and the emulator. The host needs Linux x86_64, glibc 2.35 or
later, SQLite, Bash, tar/gzip and working Wayland or X11 libraries and graphics
drivers. If the temporary filesystem disallows execution, set
`MSTORAGE_RUNTIME_DIR` to an existing writable directory that permits it.

Choose **English** or **Русский** in either workspace. Create an HDD or SSD
project in a new directory, start with one small drive, and open the sector
or NAND view. You can inspect the models before connecting a Linux device.

### Updates, projects and removal

A project lives in the folder chosen at creation. The wizard suggests a folder
under Qt's per-user application data location. On Linux the default is
`~/.local/share/MechanicalStorageLab05/Mechanical Storage Lab 0.5/projects/`;
`XDG_DATA_HOME` can override its base. Preferences and recent projects use the
existing Qt application namespace under `XDG_CONFIG_HOME` (normally
`~/.config`). Open an existing project from its folder or pass
`--project /path/to/project` to the launcher. Files from version 0.1 are not
accepted as version 0.5 projects.

Before updating, safely disconnect any attached virtual devices, close the
application, and back up the complete project folder. Verify the new release
file and launch it separately. The portable file can be removed by deleting
it. Project directories and preferences are independent of that file. Keep
the original project copy when testing a release with a different data format.

### What the emulator models

| Area | Available in v0.5.0-alpha |
| --- | --- |
| HDD | Platter geometry, LBA-to-sector mapping, spindle ramps, seeks and settle time. Up to eight independently scheduled heads per disk, a request queue and optional read cache. Writes persist to sparse images. |
| HDD views | Rotating platters and head positions, exact sector inspection, a read/write heat map, write history, health and a supported ext4 allocation map. A separate monitor shows multiple drives. |
| SSD | File-backed NAND with page-level FTL, out-of-place writes, partial-page updates, TRIM, on-demand garbage collection and simulated erase wear. One host command per SSD is active at a time; channels can overlap within a command. |
| SSD views | Inspect pages, erase blocks, channel activity, wear and modeled temperatures. The controller and NAND thermal values come from the RC model. |
| Projects and RAID | Create, reopen and configure virtual drives. Multiple-drive projects can use Linux software RAID 0. RAID 0 stripes data without redundancy. |
| Presets and tuning | 60 HDD presets and 47 SSD profiles. Use them as starting points. Adjust geometry before creation and supported timing, rate or wear controls afterwards. Commercial names identify unofficial reference profiles. |
| Metrics and UI | Throughput, IOPS, queues and latencies. SSD reports NAND counters and write amplification. Both workspaces have a language selector and independent zoom controls. |

Core HDD and SSD emulation and local image persistence are implemented. The
SSD topology exposes chips, dies and planes as addresses. Scheduling is implemented at channel level. SATA and PCIe options model a transfer ceiling
over NBD. Experimental thermal, timing and wear inputs can represent conditions
well outside commercial hardware ranges.

### Connect a virtual drive to Linux

The optional helper uses **polkit**, Linux NBD, udev, kmod and util-linux.
Software RAID 0 uses `mdadm`; creating ext4 uses `e2fsprogs`. Choose between
an existing filesystem, raw virtual devices and ext4 creation on new virtual
images. Read the confirmation before formatting. Finish writes, unmount or
safely disconnect the virtual device, then close the project. Filesystem
allocation maps depend on the layout and filesystem. The Alpha audit covered
Unix-socket I/O and the connection settings, with kernel attachment untested.

### Screenshots

Actual Alpha windows from a test session using temporary images.

![HDD dashboard with two heads per drive and a throughput chart](docs/screenshots/hdd-dashboard.png)

![SSD physical NAND page view with written and free pages](docs/screenshots/ssd-nand.png)

- [HDD creation](docs/screenshots/hdd-create.png), [HDD settings](docs/screenshots/hdd-settings.png), [exact sectors](docs/screenshots/hdd-sectors.png) and [multi-drive monitor](docs/screenshots/project-monitor.png)
- [SSD catalog and creation](docs/screenshots/ssd-catalog.png), [SSD timing settings](docs/screenshots/ssd-settings.png) and [component temperatures](docs/screenshots/ssd-temperature.png)
- [Measured read/write activity](docs/screenshots/hdd-throughput.png) and [RAID 0 project connection dialog](docs/screenshots/raid-connection.png), [interface preferences](docs/screenshots/interface-preferences.png) and [Russian dashboard](docs/screenshots/hdd-russian.png)

### Build from source and learn more

For source development, install Bash, Rust/Cargo, CMake, Ninja, a C++17
compiler, SQLite development headers and Qt 6.8+ with Qt Quick and QML.
From the checkout use `./build.sh`, `./run.sh` and `cargo test --locked`.
Development tools are unnecessary when running the portable release.

- [Drive parameters](docs/PARAMETERS.md) and [full preset catalog](docs/PRESET-CATALOG.md)
- [Architecture and equations](docs/ENGINEERING.md)
- [Test environment and compatibility](docs/TESTING.md), [performance measurements](docs/PERFORMANCE.md) and [troubleshooting](docs/TROUBLESHOOTING.md)
- [Third-party notices review](docs/THIRD-PARTY-REVIEW.md), [changelog](CHANGELOG.md) and [contributing](CONTRIBUTING.md)

## Русский

[Go to the English version](#english)

MStorageEmulator — настольный эмулятор жёстких дисков и NAND SSD. Создайте
виртуальный накопитель на основе пресета или собственных параметров, чтобы
изучить его работу. Накопитель можно подключить к Linux через NBD.

### Скачать и запустить

Скачайте [приложение](https://github.com/moisei2010i-star/MStorageEmulator/releases/download/v0.5.0-alpha/MStorageEmulator-v0.5.0-alpha-linux-x86_64.run) и [файл SHA-256](https://github.com/moisei2010i-star/MStorageEmulator/releases/download/v0.5.0-alpha/MStorageEmulator-v0.5.0-alpha-linux-x86_64.run.sha256) из
[релиза Alpha](https://github.com/moisei2010i-star/MStorageEmulator/releases/tag/v0.5.0-alpha)
в одну папку. Пока репозиторий приватный, для скачивания нужен доступ к нему.
Выполните из этой папки:

```bash
sha256sum -c MStorageEmulator-v0.5.0-alpha-linux-x86_64.run.sha256
chmod +x MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
./MStorageEmulator-v0.5.0-alpha-linux-x86_64.run
```

Продолжайте после сообщения `OK`. Переносимый файл распаковывает среду
в закрытую временную папку и запускается от вашего пользователя. Qt и движок уже внутри.
Система должна предоставлять Linux x86_64, glibc 2.35 или новее, SQLite,
Bash, tar/gzip, библиотеки и драйверы для Wayland или X11. Если запуск из
временной папки запрещён, задайте `MSTORAGE_RUNTIME_DIR` с существующей
доступной для записи папкой, из которой разрешён запуск.

Выберите **English** или **Русский** в любом разделе. Создайте проект HDD или
SSD в новой папке, начните с одного небольшого диска и откройте карту секторов
или NAND. Модели можно изучать до подключения устройств к Linux.

### Обновление, проекты и удаление

Проект хранится в выбранной при создании папке. Мастер предлагает каталог
в пользовательской области данных Qt. В Linux по умолчанию это
`~/.local/share/MechanicalStorageLab05/Mechanical Storage Lab 0.5/projects/`.
Переменная `XDG_DATA_HOME` меняет базовый путь. Настройки и история проектов
сохраняются в прежней области Qt под `XDG_CONFIG_HOME` (обычно `~/.config`).
Откройте папку проекта через интерфейс или передайте приложению
`--project /путь/к/проекту`. Проекты 0.1 в формате 0.5 не открываются.

Перед обновлением безопасно отключите подключённые виртуальные устройства,
закройте приложение и сохраните полную копию папки проекта. Проверьте новый
файл и запустите его отдельно. Чтобы удалить приложение, удалите переносимый
файл. Проекты и настройки хранятся отдельно. Сохраните копию исходного проекта,
если проверяете релиз с другим форматом данных.

### Что моделирует программа

| Раздел | Возможности v0.5.0-alpha |
| --- | --- |
| HDD | Геометрия пластины, перевод LBA в сектор, разгон шпинделя, перемещение и стабилизация головок. До восьми независимо планируемых головок на диск, очередь и опциональный кеш чтения. Запись сохраняется в разрежённом образе. |
| Просмотр HDD | Положение пластины и головок, точная карта секторов, тепловая карта чтения и записи, история записи, здоровье и карта занятости для поддерживаемого ext4. Для нескольких накопителей есть отдельный монитор. |
| SSD | Файловое NAND-хранилище с постраничной FTL, записью в новые физические страницы, обновлением части страницы, TRIM, сборкой мусора по запросу и моделью износа. На SSD активна одна команда хоста; каналы могут работать параллельно внутри неё. |
| Просмотр SSD | Просмотр страниц, блоков стирания, активности каналов, износа и расчётных температур. Температуры контроллера и NAND вычисляет RC-модель. |
| Проекты и RAID | Создание, открытие и настройка виртуальных накопителей. Проекты с несколькими дисками поддерживают программный RAID 0 Linux. Он распределяет данные по дискам без избыточности. |
| Пресеты и настройка | 60 пресетов HDD и 47 профилей SSD. Геометрию выбирают до создания, поддерживаемые задержки, скорости и износ можно менять позже. Коммерческие названия обозначают неофициальные профили. |
| Статистика и интерфейс | Пропускная способность, IOPS, очереди и задержки. У SSD есть счётчики NAND и коэффициент усиления записи. В обоих разделах есть выбор языка и независимый масштаб. |

Основные модели HDD и SSD и локальное хранение образов реализованы.
В топологии SSD видны микросхемы, кристаллы и плоскости. Планирование операций реализовано на уровне каналов. SATA и PCIe задают
предел скорости модели через NBD. Экспериментальные параметры задержек,
температуры и износа могут выходить далеко за пределы реального оборудования.

### Подключение виртуального накопителя к Linux

Для подключения помощнику нужны **polkit**, NBD в ядре Linux, udev, kmod и
util-linux. Программный RAID 0 требует `mdadm`, создание ext4 — `e2fsprogs`.
Доступны подключение существующей файловой системы, выдача виртуального
блочного устройства и создание ext4 на новых образах. Перед форматированием
прочитайте подтверждение. Закончите запись, размонтируйте или безопасно
отключите виртуальное устройство, затем закройте проект. Карта занятости
зависит от формата и расположения файловой системы. В аудите проверяли
ввод-вывод через Unix-сокеты и диалог подключения. Привилегированное
подключение через ядро не тестировали.

### Скриншоты

Реальные окна Alpha из тестовой сессии на временных образах.

![Два HDD с двумя головками и графиком пропускной способности](docs/screenshots/hdd-russian.png)

![Карта физических страниц SSD с записанными и свободными страницами](docs/screenshots/ssd-nand.png)

- [Создание HDD](docs/screenshots/hdd-create.png), [настройки HDD](docs/screenshots/hdd-settings.png), [точные секторы](docs/screenshots/hdd-sectors.png) и [монитор накопителей](docs/screenshots/project-monitor.png)
- [Каталог и создание SSD](docs/screenshots/ssd-catalog.png), [настройки SSD](docs/screenshots/ssd-settings.png) и [температуры компонентов](docs/screenshots/ssd-temperature.png)
- [Реальный график чтения и записи](docs/screenshots/hdd-throughput.png) и [подключение проекта RAID 0](docs/screenshots/raid-connection.png), [настройки интерфейса](docs/screenshots/interface-preferences.png) и [английское окно HDD](docs/screenshots/hdd-dashboard.png)

### Сборка и технические материалы

Для сборки установите Bash, Rust/Cargo, CMake, Ninja, компилятор C++17,
заголовочные файлы SQLite и Qt 6.8+ с Qt Quick и QML. Используйте из корня
репозитория `./build.sh`, `./run.sh` и `cargo test --locked`. Для запуска
готового файла инструменты разработчика не требуются.

- [Справочник параметров](docs/PARAMETERS.md) и [полный каталог пресетов](docs/PRESET-CATALOG.md)
- [Архитектура и формулы](docs/ENGINEERING.md)
- [Тестовая среда и совместимость](docs/TESTING.md), [замеры ресурсов](docs/PERFORMANCE.md) и [известные проблемы](docs/TROUBLESHOOTING.md)
- [Сторонние компоненты](docs/THIRD-PARTY-REVIEW.md), [изменения](CHANGELOG.md) и [правила участия](CONTRIBUTING.md)
