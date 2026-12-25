# MStorageEmulator

**MOISEI** · **Alpha development status**

![Platform: Linux](https://img.shields.io/badge/platform-Linux-334155)
![Architecture: x86-64](https://img.shields.io/badge/architecture-x86--64-334155)
![Interface: English and Russian](https://img.shields.io/badge/interface-EN%20%2F%20RU-0f766e)
![Technologies: Rust, C++ and Qt Quick](https://img.shields.io/badge/built%20with-Rust%20%2F%20C%2B%2B%20%2F%20Qt%20Quick-1d4ed8)

MStorageEmulator is a Linux desktop application for exploring how virtual
hard disk drives (HDDs) and solid-state drives (SSDs) store and access data.
Build a drive from a preset or your own parameters, then inspect how
geometry, timing and workload affect its behavior.

[EN] [English](#english) | [RU] [Русский](#русский) · [Download](https://github.com/moisei2010i-star/MStorageEmulator/releases) · [Documentation](docs/ENGINEERING.md) · [Changelog](CHANGELOG.md) · [Report an issue](https://github.com/moisei2010i-star/MStorageEmulator/issues/new/choose)

![HDD dashboard with two heads per drive and a throughput chart](docs/screenshots/hdd-dashboard.png)

## English

[Перейти к русской версии](#русский)

### Diagnostic log

The GUI automatically records startup, Qt error categories, project commands, NBD connections, active I/O totals and helper exit codes in `~/.local/state/MStorageEmulator/logs/session.log`. If set, an absolute `XDG_STATE_HOME` replaces `~/.local/state`. Timestamps are Unix milliseconds. The previous file is `session.log.1` (2 MiB per file). Review logs before sharing. Raw messages stay out of the file. Logging is best effort, so early crashes and concurrent sessions can leave gaps.

[Russian guide](README.ru.md)

### Rootless HDD and SSD

Open a project and select **Rootless · NBD**. Pick a disk and copy its address.
With QEMU tools installed, paste it in place of ADDRESS for a read-only check.

```sh
qemu-io -r -f raw -c 'read 0 4096' 'ADDRESS'
```

Each open disk has a writable oldstyle NBD Unix socket (0600, same user).
Treat processes under your account as trusted. Use one client per disk, align
I/O to its logical sector (512 or 4096 bytes for HDD), and stop the client
before closing the project. Addresses change on reopen. Never edit backing
files directly. QEMU is optional. No Docker, kernel module or polkit is needed.
The original queue, timing, cache and media models handle requests.

**Native · Linux** retains optional privileged host devices, mounting and mdadm
RAID 0. Rootless exposes individual members only. Writing to a member outside
its array can destroy data. Ordinary file managers need a mounted filesystem.
Use a Linux desktop with glibc 2.35+, SQLite, X11/Wayland, OpenGL/EGL,
xkbcommon and fonts. Minimal cloud images lack desktop libraries.
See [build instructions](packaging/README.md) and [measurements](CHANGELOG.md).

### Download and first launch

**Recommended for Linux x86_64** · [Releases](https://github.com/moisei2010i-star/MStorageEmulator/releases)

Download the AppImage and SHA256SUMS into one folder. For optional verification
run `sha256sum -c SHA256SUMS` there. In Dolphin open Properties → Permissions,
allow execution and double-click the AppImage. The main window opens directly.
No installation, Internet or development tools are needed for local simulation.
Keep the file on a filesystem that permits execution. The runtime uses FUSE.
Without FUSE, use `./filename.AppImage --appimage-extract-and-run` with the actual filename.

#### Alternative installer (when a .run is provided)

1. Open [Releases](https://github.com/moisei2010i-star/MStorageEmulator/releases)
   and select the release you want. Under **Assets**, download the Linux x86_64
   application ending in `.run` and its matching `.run.sha256` file from the
   same release. Save both files in the same folder.
2. **Graphical setup (0.5.2 and later).** In your file manager, mark the
   `.run` executable in its file properties and open it. Choose English
   or Russian, then install or update for your user, or run in portable mode.
   Installation adds a desktop entry and keeps existing projects and settings.
3. **Terminal.** Open Bash in the download folder. Run the command below and
   enter the exact filename, including `.run`. It verifies SHA-256, marks the
   file executable and starts the portable app.

```bash
read -r -p 'Application filename (including .run): ' app && sha256sum -c -- "$app.sha256" && chmod +x -- "$app" && "./$app"
```

With a setup-capable package, use `"./$app" --setup` in the same terminal to
open the installer window, or `"./$app" --install` to install or update
without the window. If checksum verification fails, download both files
again from the same release. See [Linux packaging](packaging/README.md)
for portable data and launchers that read desktop entries, including those
used with Niri.

### System requirements

The portable launcher includes Qt and the emulator and runs as your desktop
user. It needs Linux x86_64, glibc 2.35 or later, SQLite, Bash, GNU core utilities
including `sha256sum`, tar/gzip (for .run) and working Wayland or X11 libraries and
graphics drivers. Minimal X11 installations may also need the XCB cursor and
XKB runtime libraries and, on Debian 12, `libxcb-shape0`. For .run, if the temporary filesystem disallows execution, set
`MSTORAGE_RUNTIME_DIR` to an existing writable directory that permits it.

### Create your first drive

1. Choose **English** or **Русский** in either workspace, then open the HDD or
   SSD project wizard. Pick a new project folder and start with one small drive.
2. Choose a preset and review its capacity and timing fields. Set the HDD
   geometry or the SSD's NAND flash page and erase-block layout before
   creating it. You can change supported timing and wear settings later.
3. Open the sector or NAND view to inspect addresses and written data. Compare
   settings with the same workload so changes in throughput, latency or
   activity are easier to interpret. Local inspection is available before
   connecting a virtual device to Linux.

### Updates, projects and removal

Use **Show project folder** to find the active project and its images. **Delete project** asks for confirmation before moving the entire project folder and its images to the desktop trash. Disconnect attached devices first.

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

| Area | Features |
| --- | --- |
| HDD | Platter geometry, logical block address (LBA) mapping, spindle ramps, seeks and settle time. Up to eight independently scheduled heads per disk, a request queue and optional read cache. Writes persist to sparse images. |
| HDD views | Rotating platters and head positions, exact sector inspection, a read/write heat map, write history, health and a supported ext4 allocation map. A separate monitor shows multiple drives. |
| SSD | File-backed NAND with a page-level flash translation layer (FTL), out-of-place writes, partial-page updates, discard (TRIM), on-demand garbage collection and simulated erase wear. One host command per SSD is active at a time; channels can overlap within a command. |
| SSD views | Inspect pages, erase blocks, channel activity, wear and modeled temperatures. The controller and NAND thermal values come from a thermal resistance–capacitance (RC) model. |
| Projects and RAID | Create, reopen and configure virtual drives. Multiple-drive projects can use Linux software RAID 0 (striping across independent disks). It distributes data across drives without redundancy. |
| Presets and tuning | 60 HDD presets and 47 SSD profiles. Use them as starting points. Adjust geometry before creation and supported timing, rate or wear controls afterwards. Commercial names identify unofficial reference profiles. |
| Metrics and UI | Throughput, input/output operations per second (IOPS), queues and latencies. SSD reports NAND counters and write amplification. Both workspaces have a language selector and independent zoom controls. |

Core HDD and SSD emulation and local image persistence are implemented. The
SSD topology exposes chips, dies and planes as addresses. Scheduling is implemented at channel level. SATA and PCIe options model a transfer ceiling
over Network Block Device (NBD). Preset names are educational references to
drive classes or products. Experimental thermal, timing and wear inputs can
represent conditions outside commercial hardware ranges. Temperatures and
wear are simulated. Measured I/O also depends on the host filesystem,
caching and scheduling. A model's speed setting is a ceiling for part of the
model; observed throughput includes host overhead.

### Connect a virtual drive to Linux

The optional helper uses **polkit**, Linux NBD, udev, kmod and util-linux.
Software RAID 0 uses `mdadm`; creating ext4 uses `e2fsprogs`. Choose between
an existing filesystem, raw virtual devices and ext4 creation on new virtual
images. Read the confirmation before formatting. Finish writes, unmount or
safely disconnect the virtual device, then close the project. Filesystem
allocation maps depend on layout and filesystem. RAID 0 has no redundancy.
Keep backups of complete project directories, and monitor host free space as
sparse HDD images and SSD databases grow. See [verified configurations](docs/TESTING.md)
for coverage of desktop, socket and kernel integration.

### Screenshots

Application screenshots captured with temporary virtual drives.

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
- [Third-party licenses](docs/THIRD-PARTY-LICENSES.md), [changelog](CHANGELOG.md) and [contributing](CONTRIBUTING.md)

## Русский

[Go to the English version](#english)

MStorageEmulator — приложение для Linux, с которым можно изучать работу
виртуальных жёстких дисков (HDD) и твердотельных накопителей (SSD). Создайте
накопитель из пресета или задайте параметры вручную и посмотрите, как
геометрия, задержки и нагрузка влияют на его поведение.

### Журнал диагностики

Приложение автоматически записывает запуск, категории ошибок Qt, команды проекта, подключения NBD, суммарную активность дисков и коды выхода помощника в `~/.local/state/MStorageEmulator/logs/session.log`. Если задан абсолютный путь `XDG_STATE_HOME`, он заменяет `~/.local/state`. Время указано в миллисекундах Unix. Предыдущий файл — `session.log.1` (по 2 МиБ на файл). Перед отправкой просмотрите журнал. Исходные тексты сообщений в файл не попадают. При раннем сбое или одновременной работе нескольких экземпляров возможны пропуски.

### HDD и SSD без root

Откройте проект и нажмите **Rootless · NBD**. Выберите диск и скопируйте адрес.
При наличии утилит QEMU подставьте его вместо ADDRESS для проверки только чтением.

```sh
qemu-io -r -f raw -c 'read 0 4096' 'ADDRESS'
```

У каждого открытого диска есть доступный для записи Unix-сокет NBD oldstyle
(0600, тот же пользователь). Доверяйте только проверенным приложениям своей
учётной записи. Используйте один клиент на диск, выравнивайте запросы по
логическому сектору (512 или 4096 байт у HDD) и завершайте клиент перед
закрытием проекта. При открытии адрес меняется. Не редактируйте образы напрямую.
QEMU необязателен. Docker, модуль ядра и polkit не нужны. Запросы проходят
через прежние очередь, модели задержек, кэша и носителей.

**Native · Linux** сохраняет системные устройства, монтирование и RAID 0
через mdadm с повышенными правами. Rootless отдаёт только отдельных участников.
Запись вне массива может уничтожить данные. Файловым менеджерам нужна
смонтированная ФС. Требуется рабочий стол Linux с glibc 2.35+, SQLite,
X11/Wayland, OpenGL/EGL, xkbcommon и шрифтами. В минимальных облачных
образах нет графических библиотек. См. [сборку](packaging/README.md)
и [замеры](CHANGELOG.md).

### Скачать и запустить

**Рекомендуется для Linux x86_64** · [Релизы](https://github.com/moisei2010i-star/MStorageEmulator/releases)

Скачайте AppImage и SHA256SUMS в одну папку. Для проверки выполните там
`sha256sum -c SHA256SUMS`. В Dolphin откройте «Свойства» → «Права доступа»,
разрешите выполнение и дважды щёлкните по AppImage. Сразу откроется главное окно.
Для локальной эмуляции установка, интернет и инструменты разработки не нужны.
Выберите раздел, где разрешён запуск программ. Для монтирования нужен FUSE.
Без него выполните `./имя.AppImage --appimage-extract-and-run`, подставив имя файла.

#### Другой вариант (если в релизе есть .run)

1. Откройте [Releases](https://github.com/moisei2010i-star/MStorageEmulator/releases)
   и выберите нужный выпуск. В разделе **Assets** скачайте приложение для
   Linux x86_64 с расширением `.run` и соответствующий файл `.run.sha256`
   из того же выпуска. Сохраните оба файла в одну папку.
2. **Графический установщик (начиная с 0.5.2).** В свойствах файла
   `.run` разрешите выполнение и откройте его. Выберите русский или
   английский язык, затем установку, обновление или переносимый запуск.
   Установка добавляет ярлык для текущего пользователя и сохраняет проекты
   и настройки.
3. **Через терминал.** Откройте Bash в папке загрузки. Выполните команду
   ниже и введите точное имя файла с расширением `.run`. Команда проверит
   SHA‑256, выдаст разрешение на выполнение и запустит переносимую программу.

```bash
read -r -p 'Имя файла приложения (включая .run): ' app && sha256sum -c -- "$app.sha256" && chmod +x -- "$app" && "./$app"
```

В том же терминале команда `"./$app" --setup` откроет окно установки,
а `"./$app" --install` выполнит установку или обновление без окна. Эти
параметры доступны в выпусках с установщиком. Если проверка SHA‑256 не
прошла, скачайте оба файла из одного выпуска. В разделе
[«Упаковка для Linux»](packaging/README.md) описаны переносимые данные и
запуск через меню с поддержкой `.desktop`, в том числе в Niri.

### Системные требования

Qt и движок уже внутри переносимого файла. Приложение запускается от вашего
пользователя. Нужны Linux x86_64, glibc 2.35 или новее, SQLite, Bash, утилиты GNU
включая `sha256sum`, tar/gzip (для .run), библиотеки и драйверы для Wayland или X11.
В минимальной среде X11 могут понадобиться библиотеки курсора XCB и XKB,
а в Debian 12 также `libxcb-shape0`.
Для .run, если запуск из временной папки запрещён, задайте `MSTORAGE_RUNTIME_DIR`
с существующей папкой, доступной для записи и запуска программ.

### Создайте первый накопитель

1. Выберите **English** или **Русский**, затем откройте мастер HDD или SSD.
   Выберите новую папку проекта и начните с одного небольшого накопителя.
2. Выберите пресет и проверьте ёмкость и задержки. Перед созданием задайте
   геометрию HDD либо размеры страниц и блоков стирания флеш-памяти NAND
   для SSD. Поддерживаемые настройки задержек и износа можно менять позже.
3. Откройте карту секторов или NAND, чтобы изучить адреса и записанные данные.
   Сравнивайте настройки на одинаковой нагрузке, чтобы было проще
   интерпретировать пропускную способность, задержки и активность. Локальный
   просмотр доступен до подключения устройства к Linux.

### Обновление, проекты и удаление

Кнопка **Показать проект в папке** открывает папку активного проекта и его образов. Кнопка **Удалить проект** запрашивает подтверждение перед перемещением всей папки проекта и образов в корзину. Сначала отключите подключённые накопители.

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

| Раздел | Возможности |
| --- | --- |
| HDD | Геометрия пластины, перевод логического адреса блока (LBA) в сектор, разгон шпинделя, перемещение и стабилизация головок. До восьми независимо планируемых головок на диск, очередь и опциональный кеш чтения. Запись сохраняется в разрежённом образе. |
| Просмотр HDD | Положение пластины и головок, точная карта секторов, тепловая карта чтения и записи, история записи, здоровье и карта занятости для поддерживаемого ext4. Для нескольких накопителей есть отдельный монитор. |
| SSD | Файловое NAND-хранилище с постраничным слоем трансляции флеш-памяти (FTL), записью в новые физические страницы, обновлением части страницы, освобождением диапазонов (TRIM), сборкой мусора по запросу и моделью износа. На SSD активна одна команда хоста; каналы могут работать параллельно внутри неё. |
| Просмотр SSD | Просмотр страниц, блоков стирания, активности каналов, износа и расчётных температур. Температуры контроллера и NAND вычисляет модель теплового сопротивления и теплоёмкости (RC). |
| Проекты и RAID | Создание, открытие и настройка виртуальных накопителей. Проекты с несколькими дисками поддерживают программный RAID 0 Linux. Он распределяет данные по дискам без избыточности. |
| Пресеты и настройка | 60 пресетов HDD и 47 профилей SSD. Геометрию выбирают до создания, поддерживаемые задержки, скорости и износ можно менять позже. Коммерческие названия обозначают неофициальные профили. |
| Статистика и интерфейс | Пропускная способность, число операций ввода-вывода в секунду (IOPS), очереди и задержки. У SSD есть счётчики NAND и коэффициент усиления записи. В обоих разделах есть выбор языка и независимый масштаб. |

Основные модели HDD и SSD и локальное хранение образов реализованы.
В топологии SSD видны микросхемы, кристаллы и плоскости. Планирование операций реализовано на уровне каналов. SATA и PCIe задают
предел скорости модели через сетевое блочное устройство Linux (NBD).
Названия пресетов обозначают учебные сценарии или модели-ориентиры.
Экспериментальные параметры могут выходить за диапазоны реального
оборудования. Температура и износ рассчитываются. Измеряемая скорость
также зависит от файловой системы, кеширования и планирования на хосте.
Заданная скорость ограничивает часть модели, поэтому наблюдаемая пропускная
способность учитывает и накладные расходы хоста.

### Подключение виртуального накопителя к Linux

Для подключения помощнику нужны **polkit**, NBD в ядре Linux, udev, kmod и
util-linux. Программный RAID 0 требует `mdadm`, создание ext4 — `e2fsprogs`.
Доступны подключение существующей файловой системы, выдача виртуального
блочного устройства и создание ext4 на новых образах. Перед форматированием
прочитайте подтверждение. Закончите запись, размонтируйте или безопасно
отключите виртуальное устройство, затем закройте проект. Карта занятости
зависит от формата и расположения файловой системы. RAID 0 не обеспечивает
избыточности. Сохраняйте копии полных папок проектов и следите за свободным
местом на хосте, пока разрежённые образы HDD и базы SSD растут. Результаты
проверок интерфейса, сокетов и интеграции с ядром описаны в
[проверенных конфигурациях](docs/TESTING.md).

### Скриншоты

Скриншоты приложения сняты с временными виртуальными накопителями.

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
- [Лицензии сторонних компонентов](docs/THIRD-PARTY-LICENSES.md), [изменения](CHANGELOG.md) и [правила участия](CONTRIBUTING.md)
