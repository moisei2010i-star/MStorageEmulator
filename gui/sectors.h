#pragma once
#include <QJsonArray>
#include <QJsonObject>
#include <QQuickItem>
class SectorView : public QQuickItem {
  Q_OBJECT
  Q_PROPERTY(bool healthMode READ healthMode WRITE setHealthMode NOTIFY changed)
  Q_PROPERTY(int diskId READ diskId WRITE setDiskId NOTIFY changed)
  Q_PROPERTY(QString identity READ identity WRITE setIdentity NOTIFY changed)
  Q_PROPERTY(qulonglong firstLba READ firstLba WRITE setFirstLba NOTIFY changed)
  Q_PROPERTY(qulonglong total READ total NOTIFY changed)
  Q_PROPERTY(int cellSize READ cellSize WRITE setCellSize NOTIFY changed)
  Q_PROPERTY(int columns READ columns NOTIFY changed)
  Q_PROPERTY(int loadedCount READ loadedCount NOTIFY changed)
  Q_PROPERTY(int pageSize READ pageSize NOTIFY changed)
  Q_PROPERTY(bool filesystem READ filesystem WRITE setFilesystem NOTIFY changed)
  Q_PROPERTY(
      bool heatEnabled READ heatEnabled WRITE setHeatEnabled NOTIFY changed)
  Q_PROPERTY(QVariantMap selectedInfo READ selectedInfo NOTIFY changed)
  Q_PROPERTY(QString hoverText READ hoverText NOTIFY hoverChanged)
  Q_PROPERTY(QString message READ message NOTIFY changed)
  Q_PROPERTY(bool busy READ busy NOTIFY changed)
  Q_PROPERTY(double heatSeconds READ heatSeconds WRITE setHeatSeconds NOTIFY changed)
public:
  explicit SectorView(QQuickItem *parent = nullptr);
  bool healthMode()const{return m_healthMode;}
  void setHealthMode(bool v){m_healthMode=v;update();emit changed();}
  int diskId() const { return m_id; }
  void setDiskId(int);
  QString identity() const { return m_identity; }
  void setIdentity(QString);
  qulonglong firstLba() const { return m_first; }
  void setFirstLba(qulonglong);
  qulonglong total() const { return m_total; }
  int cellSize() const { return m_size; }
  void setCellSize(int);
  int columns() const { return qMax(1, int(width()) / m_size); }
  int pageSize() const {
    return qMin(8192, columns() * qMax(1, int(height()) / m_size));
  }
  int loadedCount() const { return m_data["flags"].toArray().size(); }
  bool filesystem() const { return m_fs; }
  void setFilesystem(bool v) {
    m_fs = v;
    update();
    emit changed();
  }
  bool heatEnabled() const { return m_heat; }
  void setHeatEnabled(bool v) {
    m_heat = v;
    update();
    emit changed();
  }
  QVariantMap selectedInfo() const;
  QString hoverText() const { return m_hover; }
  QString message() const { return m_message; }
  double heatSeconds() const {return m_seconds;}
  void setHeatSeconds(double v){m_seconds=qBound(1.,v,30.);emit changed();}
  bool busy() const { return m_pending; }
  Q_INVOKABLE void goTo(qulonglong lba);
  Q_INVOKABLE void nextWritten();
signals:
  void changed();
  void hoverChanged();

protected:
  QSGNode *updatePaintNode(QSGNode *, UpdatePaintNodeData *) override;
  void geometryChange(const QRectF &, const QRectF &) override;
  void hoverMoveEvent(QHoverEvent *) override;
  void mousePressEvent(QMouseEvent *) override;
  void wheelEvent(QWheelEvent *) override;

private:
  void refresh(bool find = false);
  void reset();
  QVariantMap info(qulonglong lba) const;
  int indexAt(QPointF) const;
  int m_id = 0, m_size = 56;
  double m_seconds=10;
  quint64 m_first = 0, m_total = 0, m_selected = 0, m_generation = 0;
  bool m_healthMode=false;
  bool m_fs = false, m_heat = true, m_pending = false;
  QString m_identity, m_hover, m_message;
  QJsonObject m_data;
};
