#include "diagnostics.h"
#include "bridge.h"
#include "language.h"
#include "platter.h"
#include "sectors.h"
#include "nand.h"
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJSValue>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSettings>
#include <QTimer>
#include <cstdio>
#include <memory>
#include <thread>
#include <unistd.h>
int main(int argc, char **argv) {
  diagnostic(QString("startup Qt=") + QString::fromLatin1(qVersion()));
  struct Session {
    ~Session() { diagnostic("session end"); }
  } session;
  qInstallMessageHandler(
      [](QtMsgType type, const QMessageLogContext &context, const QString &s) {
        const auto level = type == QtFatalMsg ? "fatal" : type == QtCriticalMsg ? "critical" :
                           type == QtWarningMsg ? "warning" : type == QtInfoMsg ? "info" : "debug";
        diagnostic(QString("qt %1 category=%2 line=%3").arg(level, failureKind(s)).arg(context.line));
        fprintf(stderr, "%s\n", s.toUtf8().constData());
      });
  QGuiApplication app(argc, argv);
  // Keep the 0.5 settings and application-data namespace.
  app.setApplicationName("Mechanical Storage Lab 0.5");
  app.setOrganizationName("MechanicalStorageLab05");
  app.setApplicationDisplayName("MStorageEmulator");
  app.setApplicationVersion("0.6.1-alpha.1");
  diagnostic("version=" + app.applicationVersion());
  app.setDesktopFileName("MStorageEmulator");
  diagnostic("platform=" + app.platformName() + " kernel=" + QSysInfo::kernelVersion());
  QQuickStyle::setStyle("Basic");
  qmlRegisterType<SectorView>("MechanicalLab", 1, 0, "SectorView");
  qmlRegisterType<LiveState>("MechanicalLab", 1, 0, "LiveState");
  qmlRegisterType<Platter>("MechanicalLab", 1, 0, "Platter");
  qmlRegisterType<NandView>("MechanicalLab", 1, 0, "NandView");
  std::unique_ptr<Bridge> bridgeStorage;
  std::unique_ptr<Language> language;
  QQmlApplicationEngine engine;
  const auto arguments = app.arguments();
  const bool packageMenu = arguments.contains("--package-menu");
  const int languageOption = arguments.indexOf("--language");
  language = std::make_unique<Language>(engine, languageOption >= 0 ? arguments.value(languageOption + 1) : QString(), !packageMenu);
  QQmlEngine::setObjectOwnership(language.get(), QQmlEngine::CppOwnership);
  engine.rootContext()->setContextProperty("uiLanguage", language.get());
  if (packageMenu) {
    engine.rootContext()->setContextProperty("packageInstalled", qEnvironmentVariableIsSet("MSTORAGE_PACKAGE_INSTALLED"));
    engine.rootContext()->setContextProperty("packageError", qEnvironmentVariable("MSTORAGE_PACKAGE_ERROR"));
    QObject::connect(&engine, &QQmlApplicationEngine::exit, &app, &QCoreApplication::exit);
    engine.load(QUrl("qrc:/gui/PackageMenu.qml"));
    return engine.rootObjects().isEmpty() ? 1 : app.exec();
  }
  bridgeStorage = std::make_unique<Bridge>();
  auto &bridge = *bridgeStorage;
  QQmlEngine::setObjectOwnership(&bridge, QQmlEngine::CppOwnership);
  engine.rootContext()->setContextProperty("lab", &bridge);
  engine.load(QUrl("qrc:/gui/Main.qml"));
  if (engine.rootObjects().isEmpty())
    return 1;
  diagnostic("main window ready");
  QStringList args = app.arguments();
  if (args.contains("--language-check")) {
    auto root = engine.rootObjects().first();
    auto hdd = root->findChild<QObject *>("hddLanguagePicker");
    auto ssd = root->findChild<QObject *>("ssdLanguagePicker");
    auto hddWizard = root->findChild<QObject *>("creationWizard");
    auto ssdWizard = root->findChild<QObject *>("ssdWizard");
    if (!hdd || !ssd || !hddWizard || !ssdWizard)
      return 3;
    QSettings settings;
    const auto previousLanguage = settings.value("ui/language");
    const auto matches = [&](int index, const QString &hddTitle, const QString &ssdTitle) {
      return hdd->property("currentIndex").toInt() == index &&
             ssd->property("currentIndex").toInt() == index &&
             hddWizard->property("title").toString() == hddTitle &&
             ssdWizard->property("title").toString() == ssdTitle;
    };
    const bool switched =
        QMetaObject::invokeMethod(hdd, "activated", Q_ARG(int, 1)) &&
        matches(1, QStringLiteral("Новый проект"), QStringLiteral("Новый SSD · настоящая NAND и FTL")) &&
        QMetaObject::invokeMethod(ssd, "activated", Q_ARG(int, 0)) &&
        matches(0, "New project", "New SSD project") &&
        settings.value("ui/language").toString() == "en" &&
        language->text(QStringLiteral("Не удалось прочитать project.json: file missing")) ==
            "Couldn't read project.json: file missing";
    if (previousLanguage.isValid())
      settings.setValue("ui/language", previousLanguage);
    else
      settings.remove("ui/language");
    fprintf(stderr, "%s: both language selectors, live QML labels, saved choice and formatted errors\n",
            switched ? "PASS" : "FAIL");
    return switched ? 0 : 3;
  }
  for (auto option : {QString("--ui-scale"), QString("--ssd-scale"), QString("--card-size")}) {
    int index = args.indexOf(option);
    if (index >= 0 && index + 1 < args.size()) {
      bool ok = false;
      double value = args[index + 1].toDouble(&ok);
      if (ok) engine.rootObjects()[0]->setProperty(option == "--ui-scale" ? "uiScale" : option == "--ssd-scale" ? "ssdScale" : "cardSize",
          qBound(option != "--card-size" ? .65 : 170., value, option != "--card-size" ? 1.6 : 600.));
    }
  }
  if (args.contains("--ui-check") || args.contains("--sector-check") || args.contains("--health-check") || args.contains("--ssd-check") || args.contains("--ssd-grid-check")) {
    auto *root = engine.rootObjects().first();
    auto objects = engine.newObject();
    for (auto name : {"creationWizard", "diskPreset", "diskCount", "diskCapacity", "diskRpm", "diskGrid", "projectMonitor", "monitorList", "mainZoom", "monitorZoom", "monitorGrid", "connectDialog", "connectMode", "sectorDetail", "sectorMode", "exactSectorGrid", "creationHeadCount", "creationWear", "creationWearLife", "physicalSettings", "liveHeadCount", "liveWear", "mediaFaultDialog", "mediaFaultConfirm", "mediaFaultFirst", "mediaFaultCount", "mediaFaultDamage", "applyMediaFault", "ssdPanel", "ssdWizard", "nandMap", "ssdPresetSearch", "ssdPresetPicker", "ssdTemperatures", "ssdCreateButton", "ssdProjectPath", "ssdBrandFilter", "ssdTierFilter", "ssdBusFilter", "ssdOverviewButton", "ssdExpandMap", "ssdDensity", "ssdCapacity", "mainErrorDialog", "deleteProjectDialog", "ssdCapacityPreset", "ssdPhysicalBlocks", "ssdReserveCapacity", "ssdAutoCapacity", "ssdPageBytes", "ssdPagesPerBlock"}) {
      auto *object = root->findChild<QObject *>(name);
      if (!object) { fprintf(stderr, "Missing UI object: %s\n", name); return 3; }
      objects.setProperty(name, engine.newQObject(object));
    }
    engine.globalObject().setProperty("ui", objects);
    engine.globalObject().setProperty("window", engine.newQObject(root));
    engine.globalObject().setProperty("lab", engine.newQObject(&bridge));
    bool sectorCheck=args.contains("--sector-check")||args.contains("--health-check")||args.contains("--ssd-check")||args.contains("--ssd-grid-check");
    QFile checks(args.contains("--ssd-grid-check")?":/tests/ssd_grid_checks.js":args.contains("--ssd-check")?":/tests/ssd_checks.js":args.contains("--health-check")?":/tests/health_checks.js":sectorCheck?":/tests/sector_checks.js":":/tests/ui_checks.js");
    if (!checks.open(QIODevice::ReadOnly)) return 3;
    auto result = engine.evaluate(QString::fromUtf8(checks.readAll()), "ui_checks.js");
    if (result.isError()) { fprintf(stderr, "%s\n", qPrintable(result.toString())); return 3; }
    for (int stage = 0; stage < (sectorCheck?6:4); ++stage)
      QTimer::singleShot(300 + stage * 500, &app, [stage, sectorCheck, &engine, &app] {
        auto result = engine.evaluate(QString("stage(%1)").arg(stage));
        if (result.isError()) { fprintf(stderr, "Stage %d: %s\n%s\n",stage,qPrintable(result.toString()),qPrintable(result.property("stack").toString())); app.exit(3); }
        else if (stage == (sectorCheck?5:3)) app.exit(0);
        if(stage==2&&QCoreApplication::arguments().contains("--ssd-check")){
          QTimer::singleShot(200,&app,[&engine,&app]{
            auto *root=engine.rootObjects().first();auto *map=root->findChild<QQuickItem *>("nandMap");
            auto *win=qobject_cast<QQuickWindow *>(root);int count=map->property("cells").toList().size();
            int cols=map->property("columns").toInt(),rows=(count+cols-1)/cols;
            if(count<3072){fprintf(stderr,"FAIL: render fixture missing\n");app.exit(3);return;}
            auto image=win->grabWindow();
            for(int i:{0,count/2,count-1}){
              auto p=map->mapToScene(QPointF((i%cols+.5)*map->width()/cols,(i/cols+.5)*map->height()/rows));
              auto pixel=image.pixelColor(qBound(0,int(p.x()*image.width()/win->width()),image.width()-1),qBound(0,int(p.y()*image.height()/win->height()),image.height()-1));
              if(qAbs(pixel.red()-38)>5||qAbs(pixel.green()-57)>5||qAbs(pixel.blue()-75)>5){
                fprintf(stderr,"FAIL: NAND GPU cell %d is absent or clipped: %s\n",i,qPrintable(pixel.name()));app.exit(3);return;
              }
            }
            fprintf(stderr,"PASS: NAND GPU first/middle/last cell visible, including geometry beyond 65536 vertices\n");
          });
        }
      });
  }
  if(args.contains("--ssd"))engine.rootObjects().first()->setProperty("section","ssd");
  int pageZoom=args.indexOf("--nand-pixels");
  if(pageZoom>=0&&pageZoom+1<args.size()){
    bool ok=false;double pixels=args[pageZoom+1].toDouble(&ok);
    if(ok){auto*panel=engine.rootObjects().first()->findChild<QObject*>("ssdPanel");panel->setProperty("exactPages",true);panel->setProperty("pagePixels",qBound(2.,pixels,128.));}
  }

  if(args.contains("--health-map"))engine.rootObjects().first()->setProperty("healthMap",true);
  int create = args.indexOf("--create-project");
  if (create >= 0 && create + 1 < args.size()) {
    QFile f(args[create + 1]);
    if (!f.open(QIODevice::ReadOnly))
      return 2;
    QJsonParseError error;
    auto spec = QJsonDocument::fromJson(f.readAll(), &error).object();
    if (error.error != QJsonParseError::NoError)
      return 2;
    bridge.createProject(spec["path"].toString(), spec["name"].toString(),
                         spec["count"].toInt(), spec["raid"].toBool(),
                         spec["stripe"].toInt(64),
                         spec["config"].toObject().toVariantMap());
    if (!bridge.error().isEmpty()) {
      fprintf(stderr, "%s\n", bridge.error().toUtf8().constData());
      return 2;
    }
  }
  int p = args.indexOf("--project");
  if (p >= 0 && p + 1 < args.size())
    bridge.openProject(args[p + 1]);
  if(args.contains("--idle-rate-check"))QTimer::singleShot(2200,&app,[&bridge,&app]{bool ok=true;for(auto v:bridge.history()){auto p=v.toMap();if(p["read"].toDouble()!=0||p["write"].toDouble()!=0||p["iops"].toDouble()!=0)ok=false;}fprintf(stderr,"%s: idle persistent counters do not become live rates\n",ok?"PASS":"FAIL");app.exit(ok?0:4);});
  int folderArg = args.indexOf("--folder");
  QString folder = folderArg >= 0 && folderArg + 1 < args.size()
                       ? args[folderArg + 1]
                       : QString{};
  auto lastMount = std::make_shared<QString>();
  QObject::connect(&bridge, &Bridge::statusChanged, &app,
                   [&bridge, args, folder, lastMount] {
                     auto mount = bridge.mountPath();
                     if (mount.isEmpty() || mount == *lastMount)
                       return;
                     *lastMount = mount;
                     if (!folder.isEmpty()) {
                       QFileInfo old(folder);
                       bool allowed = !old.exists() && !old.isSymLink();
                       if (old.isSymLink() &&
                           old.symLinkTarget().startsWith(
                               QString("/run/media/msl05-%1-").arg(getuid())))
                         allowed = QFile::remove(folder);
                       if (!allowed || !QFile::link(mount, folder))
                         fprintf(stderr, "Cannot create folder link: %s\n",
                                 folder.toUtf8().constData());
                     }
                     fprintf(stderr, "MSL_MOUNT=%s\n",
                             mount.toUtf8().constData());
                     fflush(stderr);
                     if (args.contains("--open-folder"))
                       bridge.openFolder();
                   });
  if (args.contains("--connect-new") || args.contains("--connect") ||
      args.contains("--attach-only"))
    QTimer::singleShot(350, &bridge, [&bridge, args] {
      bridge.connectDevices(args.contains("--connect-new"),
                            args.contains("--attach-only"));
    });
  if (args.contains("--monitor"))
    QTimer::singleShot(300, engine.rootObjects().first(), [root = engine.rootObjects().first()] {
      QMetaObject::invokeMethod(root, "showMonitor");
    });
  if (args.contains("--rootless"))
    QTimer::singleShot(300, engine.rootObjects().first(), [root = engine.rootObjects().first()] {
      QMetaObject::invokeMethod(root, "showRootless");
    });
  int shot = args.indexOf("--screenshot");
  int allocationReport = args.indexOf("--allocation-report");
  if (allocationReport >= 0 && allocationReport + 1 < args.size()) {
    auto lastRevision = std::make_shared<quint64>(0);
    QObject::connect(
        &bridge, &Bridge::filesystemChanged, &app,
        [&bridge, &engine, args, allocationReport, lastRevision] {
          auto state = bridge.state();
          auto revision = state["fsRevision"].toULongLong();
          if (bridge.filesystemBusy() || !state["fsAvailable"].toBool() ||
              revision == *lastRevision)
            return;
          *lastRevision = revision;
          QJsonArray used;
          for (auto disk : state["disks"].toList())
            used.append(
                QJsonValue::fromVariant(disk.toMap()["allocatedBytes"]));
          QFile report(args[allocationReport + 1]);
          if (report.open(QIODevice::WriteOnly))
            report.write(
                QJsonDocument(
                    QJsonObject{{"revision", qint64(revision)},
                                {"used", used},
                                {"message", bridge.filesystemMessage()}})
                    .toJson());
          QTimer::singleShot(200, &bridge, [&engine, args, allocationReport] {
            auto *w = qobject_cast<QQuickWindow *>(engine.rootObjects()[0]);
            if (w)
              w->grabWindow().save(args[allocationReport + 1] + ".png");
          });
        });
  }
  if (args.contains("--filesystem-map"))
    QTimer::singleShot(100, &bridge,
                       [&bridge] { bridge.setFilesystemMap(true); });
  if (shot >= 0 && shot + 1 < args.size())
    QTimer::singleShot(1600, &app, [&engine, args, shot] {
      auto *w = qobject_cast<QQuickWindow *>(engine.rootObjects()[0]);
      if (w)
        w->grabWindow().save(args[shot + 1]);
      for (auto *window : QGuiApplication::allWindows())
        if (window->objectName() == "projectMonitor" && window->isVisible())
          if (auto *quick = qobject_cast<QQuickWindow *>(window))
            quick->grabWindow().save(args[shot + 1] + ".monitor.png");
    });
  if (args.contains("--smoke"))
    QTimer::singleShot(2500, &app, &QCoreApplication::quit);
  if (args.contains("--inspect"))
    QTimer::singleShot(500, &app, [&engine] {
      QMetaObject::invokeMethod(engine.rootObjects()[0], "inspectSectors");
    });
  if (args.contains("--ui-verify")) {
    auto phase = std::make_shared<int>(0);
    auto passed = std::make_shared<bool>(false);
    QObject::connect(
        &bridge, &Bridge::statusChanged, &app, [&bridge, &app, phase, passed] {
          if (bridge.busy())
            return;
          if (*phase == 0 && !bridge.mountPath().isEmpty()) {
            *phase = 1;
            QString mount = bridge.mountPath();
            std::thread([&bridge, &app, phase, passed, mount] {
              QByteArray expected(256 * 1024, 0);
              for (int i = 0; i < expected.size(); ++i)
                expected[i] = char((i * 31 + 7) % 251);
              QFile f(mount + "/gui-verification.bin");
              bool ok = f.open(QIODevice::WriteOnly) &&
                        f.write(expected) == expected.size() && f.flush() &&
                        ::fsync(f.handle()) == 0;
              f.close();
              QFile r(mount + "/gui-verification.bin");
              ok = ok && r.open(QIODevice::ReadOnly) && r.readAll() == expected;
              QMetaObject::invokeMethod(
                  &app,
                  [&bridge, phase, passed, ok] {
                    *passed = ok;
                    *phase = 2;
                    bridge.disconnectDevices();
                  },
                  Qt::QueuedConnection);
            }).detach();
          } else if (*phase == 2 && bridge.mountPath().isEmpty()) {
            *phase = 3;
            fprintf(stderr,
                    "%s: GUI bridge, polkit agent, RAID/ext4, actual file "
                    "write/read, safe disconnect\n",
                    *passed ? "PASS" : "FAIL");
            app.exit(*passed ? 0 : 1);
          } else if (*phase == 0 && !bridge.error().isEmpty()) {
            fprintf(stderr, "FAIL: %s\n", bridge.error().toUtf8().constData());
            app.exit(1);
          }
        });
    QTimer::singleShot(250, &bridge,
                       [&bridge] { bridge.connectDevices(false); });
  }
  return app.exec();
}
