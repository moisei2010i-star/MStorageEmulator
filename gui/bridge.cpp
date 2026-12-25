#include "diagnostics.h"
#include "bridge.h"
#include <QCoreApplication>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSettings>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QUrl>
#include <QTemporaryDir>
#include <memory>
#include <QPointer>
#include <QThreadPool>
#include <QRunnable>
#include <unistd.h>
extern "C" {
char *msl_command(const char *);
void msl_free(char *);
}
QJsonObject Bridge::call(QJsonObject v) {
  auto cmd = v["cmd"].toString();
  if (!cmd.contains(QRegularExpression("^[a-z_]{1,40}$"))) cmd = "unknown";
  const bool trace = cmd != "snapshot" && cmd != "ssd_grid" && cmd != "ssd_map" &&
                     cmd != "validate" && cmd != "virgin" && cmd != "heat" &&
                     cmd != "map" && cmd != "hover" && cmd != "limits" &&
                     cmd != "health_map" && cmd != "sector_window";
  QElapsedTimer elapsed;
  elapsed.start();
  if (trace) diagnostic("engine begin " + cmd);
  auto bytes = QJsonDocument(v).toJson(QJsonDocument::Compact);
  char *s = msl_command(bytes.constData());
  auto out = QJsonDocument::fromJson(s).object();
  msl_free(s);
  if (trace || !out["ok"].toBool()) {
    const auto status = out["ok"].toBool() ? QString("ok") :
        "failed reason=" + failureKind(out["error"].toString());
    diagnostic(QString("engine %1 %2 ms=%3").arg(cmd, status).arg(elapsed.elapsed()));
  }
  return out;
}
Bridge::Bridge(QObject *p) : QObject(p) {
  m_testMode = QCoreApplication::arguments().contains("--language-check") || QCoreApplication::arguments().contains("--ssd-grid-check") || QCoreApplication::arguments().contains("--idle-rate-check") || QCoreApplication::arguments().contains("--ssd-check") || QCoreApplication::arguments().contains("--ui-check") || QCoreApplication::arguments().contains("--smoke") || QCoreApplication::arguments().contains("--sector-check") || QCoreApplication::arguments().contains("--health-check");
  QSettings s;
  m_projects = s.value("projects").toList();
  for (int i=m_projects.size()-1;i>=0;--i) {
    auto path=m_projects[i].toMap()["path"].toString();
    if (!QFile::exists(path+"/project.json") || path.startsWith("/tmp/msl-05-verify-") || path.startsWith("/tmp/msl-dense-map-")) m_projects.removeAt(i);
  }
  if (!m_testMode) s.setValue("projects",m_projects);
  auto *t = new QTimer(this);
  connect(t, &QTimer::timeout, this, &Bridge::refresh);
  connect(this, &Bridge::changed, t, [this, t] {
    int count = m_state["disks"].toList().size();
    int interval = count > 200 ? 500 : 250;
    if (t->interval() != interval) t->setInterval(interval);
  });
  t->start(250);
  auto *h = new QTimer(this);
  connect(h, &QTimer::timeout, this, &Bridge::sample);
  h->start(1000);
  m_clock.start();
  auto *fsTimer = new QTimer(this);
  connect(fsTimer, &QTimer::timeout, this, [this] {
    if (m_fsMode)
      refreshFilesystemMap();
  });
  fsTimer->start(5000);
  for (int i = 0; i < 60; ++i)
    m_history.append(QVariantMap{{"read", 0.}, {"write", 0.}, {"iops", 0.}});
}
void Bridge::fail(QString s) {
  if (!s.contains(QRegularExpression("[А-Яа-яЁё]")))
    s = "Операция не выполнена. Подробности системы: " + s;
  diagnostic("gui error reason=" + failureKind(s));
  m_error = s;
  emit errorChanged();
}
QVariantMap Bridge::command(QVariantMap args) {
  auto out = call(QJsonObject::fromVariantMap(args));
  if (!out["ok"].toBool())
    fail(out["error"].toString());
  return out.toVariantMap();
}
void Bridge::refresh() {
  if (!m_hasProject)
    return;
  auto out = call({{"cmd", "snapshot"}, {"nonblocking", true}});
  if (out["ok"].toBool()) {
    auto previous=m_state["disks"].toList();
    m_state = out["data"].toObject().toVariantMap();
    auto disks = m_state["disks"].toList();
    for (int i = 0; i < disks.size() && i < m_rates.size(); ++i) {
      auto disk = disks[i].toMap();
      disk["rates"] = m_rates[i];
      if(disk["health"].toMap()["busy"].toBool()&&i<previous.size())disk["health"]=previous[i].toMap()["health"];
      disks[i] = disk;
    }
    m_state["disks"] = disks;
    emit changed();
  }
}
QVariantMap Bridge::validateConfig(QVariantMap config) const {
  return call({{"cmd", "validate"}, {"config", QJsonObject::fromVariantMap(config)}}).toVariantMap();
}
bool Bridge::isVirginProject() const {
  auto result=call({{"cmd","virgin"}});
  return result["ok"].toBool() && result["data"].toBool();
}
QVariantMap Bridge::defaults() {
  return call({{"cmd", "defaults"}})["data"].toObject().toVariantMap();
}
QVariant Bridge::preference(QString key, QVariant fallback) const {
  return QSettings().value("ui/" + key, fallback);
}
void Bridge::setPreference(QString key, QVariant value) {
  if (m_testMode) return;
  QSettings().setValue("ui/" + key, value);
}
QVariantList Bridge::presets() const {
  return call({{"cmd", "presets"}})["data"].toArray().toVariantList();
}
int Bridge::maxDisks() const {
  return call({{"cmd", "limits"}})["data"].toObject()["maxDisks"].toInt();
}
void Bridge::remember(QString path, QString name) {
  if (m_testMode) return;
  for (int i = m_projects.size() - 1; i >= 0; --i)
    if (m_projects[i].toMap()["path"].toString() == path)
      m_projects.removeAt(i);
  m_projects.prepend(QVariantMap{{"path", path}, {"name", name}});
  QSettings().setValue("projects", m_projects);
  emit projectsChanged();
}
void Bridge::forgetProject(QString path) {
  for (int i = m_projects.size() - 1; i >= 0; --i)
    if (m_projects[i].toMap()["path"].toString() == path)
      m_projects.removeAt(i);
  QSettings().setValue("projects", m_projects);
  emit projectsChanged();
}
void Bridge::openProject(QString path) {
  if (m_busy || m_fsBusy) { fail("Дождитесь окончания подключения, отключения или анализа перед сменой проекта."); return; }
  if (m_hasProject &&
      QFileInfo(path).canonicalFilePath() ==
          QFileInfo(m_state["path"].toString()).canonicalFilePath())
    return;
  auto out = call({{"cmd", "open"}, {"path", path}});
  if (!out["ok"].toBool()) {
    fail(out["error"].toString());
    return;
  }
  m_hasProject = true;
  m_state = out["data"].toObject().toVariantMap();
  m_read = m_write = m_ops = 0;
  m_previous.clear();
  m_rates.clear();
  for (auto &entry : m_history) entry = QVariantMap{{"read", 0.}, {"write", 0.}, {"iops", 0.}};
  m_clock.restart();
  emit historyChanged();
  m_storage.clear();
  m_mount.clear();
  emit statusChanged();
  remember(path, m_state["manifest"].toMap()["name"].toString());
  refresh();
}
bool Bridge::createProject(QString path, QString name, int count, bool raid,
                           int stripe, QVariantMap config) {
  if (m_busy || m_fsBusy) { fail("Дождитесь окончания текущей операции перед созданием проекта."); return false; }
  if (count < 1 || count > maxDisks()) { fail("Число HDD должно быть от 1 до " + QString::number(maxDisks())); return false; }
  QJsonArray disks;
  for (int i = 0; i < count; ++i)
    disks.append(QJsonObject::fromVariantMap(config));
  auto out = call({{"cmd", "create"},
                   {"path", path},
                   {"manifest", QJsonObject{{"version", 1},
                                            {"name", name},
                                            {"disks", disks},
                                            {"raid", raid},
                                            {"stripe", stripe}}}});
  if (!out["ok"].toBool()) {
    fail(out["error"].toString());
    return false;
  }
  m_hasProject = true;
  m_state = out["data"].toObject().toVariantMap();
  m_read = m_write = m_ops = 0;
  m_previous.clear();
  m_rates.clear();
  for (auto &entry : m_history) entry = QVariantMap{{"read", 0.}, {"write", 0.}, {"iops", 0.}};
  m_clock.restart();
  emit historyChanged();
  m_storage.clear();
  m_mount.clear();
  emit statusChanged();
  remember(path, name);
  refresh();
  return true;
}
void Bridge::helper(QString cmd, QJsonObject input) {
  if (m_busy)
    return;
  diagnostic("native requested " + cmd);
  if (!m_process && cmd == "connect" &&
      (QStandardPaths::findExecutable("pkexec").isEmpty() ||
       !QFileInfo("/usr/bin/modprobe").isExecutable())) {
    diagnostic("native missing pkexec or modprobe");
    fail("NBD requires pkexec and /usr/bin/modprobe. Local emulation remains available.\n"
         "Для NBD нужны pkexec и /usr/bin/modprobe. Локальная эмуляция доступна.");
    return;
  }
  m_busy = true;
  m_pending = cmd;
  m_systemMessage = cmd == "disconnect"
                        ? "Сохранение данных и отключение ext4…"
                        : "Подготовка подключения. Ожидание polkit…";
  emit statusChanged();
  if (!m_process) {
    auto *proc = new QProcess(this);
    m_process = proc;
    connect(proc, &QProcess::errorOccurred, this,
            [this, proc](QProcess::ProcessError e) {
              diagnostic(QString("pkexec process error=%1").arg(int(e)));
              fail("Не удалось запустить системный помощник");
              m_busy = false;
              if (e == QProcess::FailedToStart) {
                m_process = nullptr;
                proc->deleteLater();
              }
              emit statusChanged();
            });
    connect(proc, &QProcess::readyReadStandardOutput, this, [this, proc] {
      m_helperBuffer += proc->readAllStandardOutput();
      while (m_helperBuffer.contains('\n')) {
        auto line = m_helperBuffer.left(m_helperBuffer.indexOf('\n'));
        m_helperBuffer.remove(0, line.size() + 1);
        auto result = QJsonDocument::fromJson(line).object();
        if (result["event"].toString() == "stage") {
          m_systemMessage = result["message"].toString();
          emit statusChanged();
          continue;
        }
        diagnostic("native " + m_pending + (result["ok"].toBool() ? " ok" : " failed"));
        if (!result["ok"].toBool())
          fail(result["error"].toString("Ошибка системного помощника"));
        else if (m_pending == "connect" || m_pending == "mount") {
          m_storage = result["data"].toObject().toVariantMap();
          m_mount = m_storage["mounted"].toBool()
                        ? m_storage["mount"].toString()
                        : QString{};
          if (!m_storage["mount_error"].toString().isEmpty())
            m_systemMessage = m_storage["mount_error"].toString();
          else
            m_systemMessage = m_mount.isEmpty()
                                  ? "Блочные устройства подключены"
                                  : "Файловая система смонтирована";
          QFile f(m_state["path"].toString() + "/volume.json");
          if (f.open(QIODevice::WriteOnly))
            f.write(line);
          if (m_fsMode)
            QTimer::singleShot(100, this, &Bridge::refreshFilesystemMap);
        } else if (m_pending == "disconnect") {
          m_mount.clear();
          m_storage.clear();
          m_systemMessage = "Устройства безопасно отключены";
        }
        m_busy = false;
        m_pending.clear();
        emit statusChanged();
        refresh();
      }
    });
    connect(proc, qOverload<int, QProcess::ExitStatus>(&QProcess::finished),
            this, [this, proc](int code, QProcess::ExitStatus status) {
              diagnostic(QString("pkexec exit=%1 status=%2").arg(code).arg(
                  status == QProcess::CrashExit ? "crashed" : code == 126 ? "cancelled" :
                  code == 127 ? "authorization_or_execution_failed" : "exited"));
              if (code != 0 || m_busy)
                fail(QString::fromUtf8(proc->readAllStandardError()).trimmed() +
                     "\nСистемный помощник завершён.");
              m_busy = false;
              m_process = nullptr;
              m_helperBuffer.clear();
              emit statusChanged();
              proc->deleteLater();
            });
#ifdef MSTORAGE_PORTABLE
    auto helper = QDir(QCoreApplication::applicationDirPath())
                            .absoluteFilePath("../libexec/mstorage-helper");
#else
    const auto helper = QStringLiteral(MSL_HELPER);
#endif
#ifdef MSTORAGE_PORTABLE
    // A user FUSE mount can be inaccessible to the polkit process.
    if (qEnvironmentVariableIsSet("MSTORAGE_APPIMAGE")) {
      auto dir = std::make_shared<QTemporaryDir>();
      const auto copy = dir->filePath("mstorage-helper");
      if (!dir->isValid() || !QFile::copy(helper, copy) ||
          !QFile::setPermissions(copy, QFile::ReadOwner | QFile::ExeOwner)) {
        m_process = nullptr;
        proc->deleteLater();
        m_busy = false;
        emit statusChanged();
        fail("Cannot stage NBD helper / Не удалось подготовить помощник NBD");
        return;
      }
      connect(proc, &QObject::destroyed, [dir] {});
      helper = copy;
    }
#endif
    proc->start("pkexec",
                {helper, "agent",
                 QString::number(QCoreApplication::applicationPid())});
  }
  input["cmd"] = cmd;
  m_process->write(QJsonDocument(input).toJson(QJsonDocument::Compact) + '\n');
}
void Bridge::connectDevices(bool initialize, bool attachOnly) {
  if (!m_mount.isEmpty() || !m_hasProject)
    return;
  if (!initialize && !attachOnly && isVirginProject()) {
    fail("Образы этого проекта пустые: файловая система и RAID ещё не созданы. Выберите «Создать ext4 на новых образах» либо «Только блочные устройства» для ручной разметки.");
    return;
  }
  QJsonArray sockets;
  for (auto d : m_state["disks"].toList())
    sockets.append(d.toMap()["socket"].toString());
  auto m = m_state["manifest"].toMap();
  helper("connect", {{"sockets", sockets},
                     {"raid", m["raid"].toBool()},
                     {"raid_level",m["raid_level"].isValid()?QJsonValue::fromVariant(m["raid_level"]):QJsonValue(m["raid"].toBool()?"raid0":"single")},
                     {"stripe", m["stripe"].toInt()},
                     {"attach_only", attachOnly},
                     {"initialize", initialize}});
}
void Bridge::markHealth(QVariantList ids,qulonglong first,qulonglong count,int damage){
 if(m_busy||!m_hasProject)return;m_busy=true;m_systemMessage="Сохранение повреждений виртуальной поверхности…";emit statusChanged();
 QJsonObject request{{"cmd","health_mark"},{"ids",QJsonArray::fromVariantList(ids)},{"first",double(first)},{"count",double(count)},{"damage",damage}};
 QPointer<Bridge> self(this);QThreadPool::globalInstance()->start(QRunnable::create([self,request]{auto result=call(request);QMetaObject::invokeMethod(QCoreApplication::instance(),[self,result]{if(!self)return;self->m_busy=false;if(!result["ok"].toBool())self->fail(result["error"].toString());else self->m_systemMessage="Повреждения сохранены. Сектора с состоянием100% дают ошибку ввода-вывода.";self->refresh();emit self->statusChanged();},Qt::QueuedConnection);}));
}
void Bridge::disconnectDevices() { helper("disconnect"); }
void Bridge::mountFilesystems() { helper("mount"); }
void Bridge::openPartitionManager() {
  auto devices = m_storage["devices"].toList();
  if (devices.isEmpty()) {
    fail("Сначала подключите блочное устройство");
    return;
  }
  auto program = QStandardPaths::findExecutable("partitionmanager");
  if (program.isEmpty()) {
    fail("KDE Partition Manager не установлен");
    return;
  }
  auto path = "/dev/nbd" + devices.first().toMap()["index"].toString();
  if (!QProcess::startDetached(program, {"--device", path}))
    fail("Не удалось открыть KDE Partition Manager");
}
void Bridge::openFolder() {
  if (!m_mount.isEmpty())
    QDesktopServices::openUrl(QUrl::fromLocalFile(m_mount));
}
bool Bridge::canClose() {
  if (m_fsBusy) {
    fail("Дождитесь завершения обновления карты занятости.");
    return false;
  }
  if (m_busy || !m_mount.isEmpty()) {
    fail("Сначала безопасно отключите виртуальные устройства.");
    return false;
  }
  if (m_hasProject) {
    for (auto d : m_state["disks"].toList())
      if (d.toMap()["connected"].toBool()) {
        fail(m_storage.isEmpty()
                 ? "Rootless NBD: close the client first. / Сначала завершите работу клиента."
                 : "NBD подключён. Используйте безопасное отключение.");
        return false;
      }
    auto result = call({{"cmd", "flush"}});
    if (!result["ok"].toBool()) { fail("Не удалось сохранить данные перед закрытием: " + result["error"].toString()); return false; }
  }
  return true;
}
void Bridge::sample() {
  double secs = qMax(.001, m_clock.restart() / 1000.);
  quint64 read = 0, write = 0, ops = 0;
  auto disks = m_state["disks"].toList();
  bool initialSample = m_previous.size()!=disks.size();
  for (int i = 0; i < disks.size(); ++i) {
    auto s = disks[i].toMap();
    auto r = s["read"].toULongLong(), w = s["written"].toULongLong(),
         o = s["ops"].toULongLong();
    read += r;
    write += w;
    ops += o;
    auto old = !initialSample && i < m_previous.size() ? m_previous[i].toMap() : s;
    QVariantMap rate{{"read", double(r >= old["read"].toULongLong() ? r - old["read"].toULongLong() : 0) / secs},
                     {"write", double(w >= old["written"].toULongLong() ? w - old["written"].toULongLong() : 0) / secs},
                     {"iops", double(o >= old["ops"].toULongLong() ? o - old["ops"].toULongLong() : 0) / secs}};
    if (i < m_rates.size())
      m_rates[i] = rate;
    else
      m_rates.append(rate);
  }
  if(initialSample){m_read=read;m_write=write;m_ops=ops;}
  m_previous.clear();
  for (auto d : disks) {
    auto s = d.toMap();
    s.remove("rates");
    m_previous.append(s);
  }
  m_history.removeFirst();
  m_history.append(QVariantMap{{"read", double(read >= m_read ? read - m_read : 0) / secs},
                               {"write", double(write >= m_write ? write - m_write : 0) / secs},
                               {"iops", double(ops >= m_ops ? ops - m_ops : 0) / secs}});
  if (ops > m_ops)
    diagnostic(QString("io drives=%1 ops=%2 read_bytes=%3 written_bytes=%4")
                   .arg(disks.size()).arg(ops - m_ops).arg(read >= m_read ? read - m_read : 0)
                   .arg(write >= m_write ? write - m_write : 0));
  m_read = read;
  m_write = write;
  m_ops = ops;
  QFile stat("/proc/self/stat");
  if (stat.open(QIODevice::ReadOnly)) {
    auto b = stat.readAll();
    auto fields = b.mid(b.lastIndexOf(')') + 2).split(' ');
    if (fields.size() > 21) {
      auto ticks = fields[11].toULongLong() + fields[12].toULongLong();
      m_cpu = m_ticks
                  ? double(ticks - m_ticks) / sysconf(_SC_CLK_TCK) / secs * 100.
                  : 0;
      m_ticks = ticks;
      m_ram = fields[21].toDouble() * sysconf(_SC_PAGESIZE) / 1048576.;
    }
  }
  emit historyChanged();
}

void Bridge::openProjectFolder(QString path) {
  if (!QFileInfo(path).isDir() || !QDesktopServices::openUrl(QUrl::fromLocalFile(path)))
    fail("Не удалось открыть папку проекта.");
}
void Bridge::deleteProject(QString path) {
  if (m_busy || m_fsBusy) {
    fail("Дождитесь окончания операции");
    return;
  }
  QFile marker(path+"/msl05.json");if(QFileInfo(marker).isSymLink()||!marker.open(QIODevice::ReadOnly)||QJsonDocument::fromJson(marker.readAll()).object()["format"].toInt()!=5){fail("Удалять из версии 0.5 можно только её собственные проекты. Проекты 0.1 защищены.");return;}
  if (!QFile::exists(path + "/project.json")) {
    fail("В папке отсутствует project.json");
    return;
  }
  if (m_hasProject && QFileInfo(path).canonicalFilePath() ==
                          QFileInfo(m_state["path"].toString()).canonicalFilePath()) {
    if (!canClose() || !closeProject())
      return;
  }
  QString trash;
  if (!QFile::moveToTrash(path, &trash)) {
    fail("Не удалось переместить проект в корзину");
    return;
  }
  diagnostic("project moved to trash");
  forgetProject(path);
}
Bridge::~Bridge() {
  if (m_fsThread.joinable())
    m_fsThread.join();
  if (m_process) {
    auto *proc = m_process;
    proc->closeWriteChannel();
    proc->waitForFinished(2000);
  }
  if (m_hasProject)
    call({{"cmd", "close"}});
}
void Bridge::setFilesystemMap(bool enabled) {
  m_fsMode = enabled;
  emit filesystemChanged();
  if (enabled)
    refreshFilesystemMap();
}
void Bridge::refreshFilesystemMap() {
  if (!m_hasProject || m_busy || m_fsBusy)
    return;
  if (m_mount.isEmpty() && m_state["manifest"].toMap()["raid"].toBool()) {
    m_fsMessage = "Подключите ext4, чтобы обновить карту RAID";
    emit filesystemChanged();
    return;
  }
  if (m_fsThread.joinable())
    m_fsThread.join();
  auto request = QJsonObject::fromVariantMap(m_storage);
  request["cmd"] = "analyze";
  request["mount"] = m_mount;
  m_fsBusy = true;
  m_fsMessage = "Обновление снимка ext4…";
  emit filesystemChanged();
  m_fsThread = std::thread([this, request] {
    auto result = call(request);
    QMetaObject::invokeMethod(
        this,
        [this, result] {
          m_fsBusy = false;
          if (result["ok"].toBool()) {
            refresh();
            m_fsMessage = "Обновлено " +
                          QDateTime::currentDateTime().toString("HH:mm:ss") +
                          " · авто: 5 с";
          } else
            m_fsMessage = "Не обновлено: " + result["error"].toString();
          emit filesystemChanged();
        },
        Qt::QueuedConnection);
  });
}

QString Bridge::projectRoot() const {auto p=QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation)+"/projects";QDir().mkpath(p);return p;}

bool Bridge::closeProject(){
 if(m_busy||m_fsBusy){fail("Дождитесь окончания операции");return false;}
 auto out=call({{"cmd","close"}});if(!out["ok"].toBool()){fail(out["error"].toString());return false;}
 m_hasProject=false;m_fsMode=false;m_state.clear();m_storage.clear();m_mount.clear();emit changed();emit statusChanged();return true;
}
bool Bridge::createSsdProject(QString path,QString name,int count,bool raid,int stripe,QVariantMap config){
 if(m_busy||m_fsBusy)return false;QJsonArray disks;for(int i=0;i<count;++i)disks.append(QJsonObject::fromVariantMap(config));
 auto result=call({{"cmd","create_ssd"},{"path",path},{"manifest",QJsonObject{{"version",5},{"kind","ssd"},{"name",name},{"disks",disks},{"raid",raid},{"stripe",stripe}}}});
 if(!result["ok"].toBool()){fail(result["error"].toString());return false;}
 m_hasProject=true;m_fsMode=false;for(auto &entry:m_history)entry=QVariantMap{{"read",0.},{"write",0.},{"iops",0.}};m_state=result["data"].toObject().toVariantMap();m_previous.clear();m_rates.clear();m_read=m_write=m_ops=0;m_clock.restart();m_storage.clear();m_mount.clear();remember(path,name);emit changed();emit statusChanged();return true;
}
QVariantMap Bridge::ssdMap(int id,qulonglong first,int count,bool pages){
 return call({{"cmd","ssd_map"},{"id",id},{"first",double(first)},{"count",count},{"pages",pages}}).toVariantMap();
}

void Bridge::requestSsdMap(int id,qulonglong first,int count,bool pages,bool overview){
 if(m_ssdMapBusy||m_state["kind"].toString()!="ssd")return;
 auto disks=m_state["disks"].toList();if(id<0||id>=disks.size())return;
 m_ssdMapBusy=true;auto path=m_state["path"].toString();auto token=disks[id].toMap()["socket"].toString();QPointer<Bridge> self(this);
 QThreadPool::globalInstance()->start(QRunnable::create([self,path,token,id,first,count,pages,overview]{
 auto result=call({{"cmd","ssd_map"},{"id",id},{"first",double(first)},{"count",qBound(1,count,16384)},{"pages",pages},{"overview",overview}}).toVariantMap();
 result["_id"]=id;result["_first"]=first;result["_pages"]=pages;result["_count"]=count;result["_overview"]=overview;
 QMetaObject::invokeMethod(QCoreApplication::instance(),[self,path,token,id,result]{
 if(!self)return;self->m_ssdMapBusy=false;auto disks=self->m_state["disks"].toList();
 if(self->m_state["path"].toString()!=path||id>=disks.size()||disks[id].toMap()["socket"].toString()!=token)return;
 self->m_ssdMap=result;emit self->ssdMapChanged();},Qt::QueuedConnection);
 }));
}

void Bridge::requestSsdGrid(int id,qulonglong first,int count){
 if(m_ssdGridBusy||m_state["kind"].toString()!="ssd")return;
 auto disks=m_state["disks"].toList();if(id<0||id>=disks.size())return;
 m_ssdGridBusy=true;auto path=m_state["path"].toString();auto token=disks[id].toMap()["socket"].toString();QPointer<Bridge> self(this);
 QThreadPool::globalInstance()->start(QRunnable::create([self,path,token,id,first,count]{
 auto result=call({{"cmd","ssd_grid"},{"id",id},{"first",double(first)},{"count",qBound(1,count,524288)}}).toVariantMap();
 result["_id"]=id;result["_first"]=first;result["_count"]=count;
 QMetaObject::invokeMethod(QCoreApplication::instance(),[self,path,token,id,result]{
 if(!self)return;self->m_ssdGridBusy=false;auto disks=self->m_state["disks"].toList();
 if(self->m_state["path"].toString()!=path||id>=disks.size()||disks[id].toMap()["socket"].toString()!=token)return;
 self->m_ssdGrid=result;emit self->ssdGridChanged();},Qt::QueuedConnection);
 }));
}

void Bridge::configureSsd(int id,QVariantMap config){
 if(m_busy)return;m_busy=true;m_systemMessage="Применение настроек SSD между командами…";emit statusChanged();QPointer<Bridge> self(this);
 QThreadPool::globalInstance()->start(QRunnable::create([self,id,config]{auto out=call({{"cmd","ssd_configure"},{"id",id},{"config",QJsonObject::fromVariantMap(config)}});QMetaObject::invokeMethod(QCoreApplication::instance(),[self,out]{if(!self)return;self->m_busy=false;if(!out["ok"].toBool())self->fail(out["error"].toString());self->refresh();emit self->statusChanged();emit self->ssdConfigured(out["ok"].toBool());},Qt::QueuedConnection);}));
}

QString Bridge::rootlessUri(QString socket) const {
  if (!socket.endsWith(".sock"))
    return {};
  socket.chop(5);
  return "nbd+unix:///?socket=" +
         QString::fromLatin1(QUrl::toPercentEncoding(socket + ".nbd", "/"));
}
