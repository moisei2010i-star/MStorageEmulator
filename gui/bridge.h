#pragma once
#include <QElapsedTimer>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariant>
#include <thread>
class Bridge : public QObject {
  Q_OBJECT
  Q_PROPERTY(QVariantMap ssdGridState READ ssdGridState NOTIFY ssdGridChanged)
  Q_PROPERTY(QVariantMap ssdMapState READ ssdMapState NOTIFY ssdMapChanged)
  Q_PROPERTY(QVariantMap state READ state NOTIFY changed)
  Q_PROPERTY(QString error READ error NOTIFY errorChanged)
  Q_PROPERTY(bool busy READ busy NOTIFY statusChanged)
  Q_PROPERTY(QString systemMessage READ systemMessage NOTIFY statusChanged)
  Q_PROPERTY(QString mountPath READ mountPath NOTIFY statusChanged)
  Q_PROPERTY(QVariantList history READ history NOTIFY historyChanged)
  Q_PROPERTY(QVariantList projects READ projects NOTIFY projectsChanged)
  Q_PROPERTY(double cpu READ cpu NOTIFY historyChanged)
  Q_PROPERTY(double ram READ ram NOTIFY historyChanged)
  Q_PROPERTY(QVariantMap storage READ storage NOTIFY statusChanged)
  Q_PROPERTY(bool filesystemMode READ filesystemMode NOTIFY filesystemChanged)
  Q_PROPERTY(bool filesystemBusy READ filesystemBusy NOTIFY filesystemChanged)
  Q_PROPERTY(
      QString filesystemMessage READ filesystemMessage NOTIFY filesystemChanged)
public:
  explicit Bridge(QObject *parent = nullptr);
  ~Bridge() override;
  static QJsonObject call(QJsonObject v);
  QVariantMap ssdGridState() const {return m_ssdGrid;}
  Q_INVOKABLE void requestSsdGrid(int id, qulonglong first, int count);
  QVariantMap ssdMapState() const {return m_ssdMap;}
  Q_INVOKABLE void configureSsd(int id, QVariantMap config);
  Q_INVOKABLE void requestSsdMap(int id, qulonglong first, int count, bool pages, bool overview = false);
  QVariantMap state() const { return m_state; }
  QString error() const { return m_error; }
  bool busy() const { return m_busy; }
  QString systemMessage() const { return m_systemMessage; }
  QString mountPath() const { return m_mount; }
  QVariantList history() const { return m_history; }
  QVariantList projects() const { return m_projects; }
  double cpu() const { return m_cpu; }
  double ram() const { return m_ram; }
  Q_INVOKABLE QVariantMap command(QVariantMap args);
  Q_INVOKABLE void openProject(QString path);
  Q_INVOKABLE bool createProject(QString path, QString name, int count,
                                 bool raid, int stripe, QVariantMap config);
  Q_INVOKABLE void connectDevices(bool initialize, bool attachOnly = false);
  Q_INVOKABLE void disconnectDevices();
  Q_INVOKABLE void markHealth(QVariantList ids, qulonglong first, qulonglong count, int damage);
  Q_INVOKABLE void mountFilesystems();
  Q_INVOKABLE void openPartitionManager();
  Q_INVOKABLE void openFolder();
  Q_INVOKABLE void forgetProject(QString path);
  Q_INVOKABLE bool closeProject();
  Q_INVOKABLE bool createSsdProject(QString path, QString name, int count, bool raid, int stripe, QVariantMap config);
  Q_INVOKABLE QVariantMap ssdMap(int id, qulonglong first, int count, bool pages);
  Q_INVOKABLE QVariantMap defaults();
  Q_INVOKABLE QString projectRoot() const;
  Q_INVOKABLE bool isVirginProject() const;
  Q_INVOKABLE QVariantMap validateConfig(QVariantMap config) const;
  Q_INVOKABLE QVariant preference(QString key, QVariant fallback) const;
  Q_INVOKABLE void setPreference(QString key, QVariant value);
  Q_INVOKABLE QVariantList presets() const;
  Q_PROPERTY(int maxDisks READ maxDisks CONSTANT)
  int maxDisks() const;
  Q_INVOKABLE void clearError() {
    m_error.clear();
    emit errorChanged();
  }
  Q_INVOKABLE QString rootlessUri(QString socket) const;
  Q_INVOKABLE bool canClose();
  Q_INVOKABLE void openProjectFolder(QString path);
  Q_INVOKABLE void deleteProject(QString path);
  QVariantMap storage() const { return m_storage; }
  void refresh();
  bool filesystemMode() const { return m_fsMode; }
  bool filesystemBusy() const { return m_fsBusy; }
  QString filesystemMessage() const { return m_fsMessage; }
  Q_INVOKABLE void setFilesystemMap(bool enabled);
  Q_INVOKABLE void refreshFilesystemMap();
signals:
  void ssdMapChanged();
  void ssdGridChanged();
  void ssdConfigured(bool success);
  void changed();
  void errorChanged();
  void statusChanged();
  void historyChanged();
  void projectsChanged();
  void filesystemChanged();

private:
  void fail(QString s);
  void remember(QString path, QString name);
  void helper(QString cmd, QJsonObject input = {});
  void sample();
  QVariantMap m_state, m_storage;
  QVariantMap m_ssdMap,m_ssdGrid; bool m_ssdMapBusy=false,m_ssdGridBusy=false;
  QString m_error, m_mount, m_pending;
  QString m_systemMessage;
  QByteArray m_helperBuffer;
  bool m_busy = false;
  QVariantList m_history, m_projects, m_previous, m_rates;
  QProcess *m_process = nullptr;
  quint64 m_read = 0, m_write = 0, m_ops = 0;
  QElapsedTimer m_clock;
  double m_cpu = 0, m_ram = 0;
  quint64 m_ticks = 0;
  bool m_hasProject = false;
  bool m_testMode = false;
  bool m_fsMode = false, m_fsBusy = false;
  QString m_fsMessage = "Карта занятости ещё не получена";
  std::thread m_fsThread;
};
