#pragma once
#include <QElapsedTimer>
#include <QJsonArray>
#include "live.h"
class Platter : public LiveState {
  Q_OBJECT
  Q_PROPERTY(QVariantMap disk READ disk WRITE setDisk NOTIFY diskChanged)
  Q_PROPERTY(int detail READ detail WRITE setDetail NOTIFY diskChanged)
  Q_PROPERTY(QString hoverText READ hoverText NOTIFY hoverChanged)
  Q_PROPERTY(
      bool filesystem READ filesystem WRITE setFilesystem NOTIFY diskChanged)
  Q_PROPERTY(int renderedHeads READ renderedHeads NOTIFY diskChanged)
  Q_PROPERTY(bool healthMode READ healthMode WRITE setHealthMode NOTIFY diskChanged)
  Q_PROPERTY(QRectF viewport READ viewport WRITE setViewport)
  Q_PROPERTY(
      bool heatEnabled READ heatEnabled WRITE setHeatEnabled NOTIFY heatChanged)
  Q_PROPERTY(double heatSeconds READ heatSeconds WRITE setHeatSeconds NOTIFY
                 heatChanged)
  Q_PROPERTY(int heatInterval READ heatInterval WRITE setHeatInterval NOTIFY
                 heatChanged)
public:
  Platter(QQuickItem *p = nullptr);
  QVariantMap disk() const { return m_disk; }
  void setDisk(QVariantMap v);
  void setDiskId(int v) override {
    if (m_id == v) return;
    LiveState::setDiskId(v);
    invalidateMaps();
    emit diskChanged();
  }
  int detail() const { return m_detail; }
  void setDetail(int v) {
    if (v != m_detail) {
      ++m_queryGeneration; m_detail = v;
      m_cached = false;
      m_heatFetched.invalidate();
      update();
      emit diskChanged();
    }
  }
  QString hoverText() const { return m_hover; }
  bool heatEnabled() const { return m_heatEnabled; }
  void setHeatEnabled(bool enabled) {
    if (m_heatEnabled == enabled)
      return;
    m_heatEnabled = enabled;
    m_heatCells = {};
    m_heatFetched.invalidate();
    m_heatRebuild = true;
    update();
    emit heatChanged();
  }
  double heatSeconds() const { return m_heatSeconds; }
  void setHeatSeconds(double seconds) {
    seconds = qBound(1., seconds, 30.);
    if (m_heatSeconds == seconds)
      return;
    m_heatSeconds = seconds;
    m_heatFetched.invalidate();
    emit heatChanged();
  }
  int heatInterval() const { return m_heatInterval; }
  void setHeatInterval(int ms) {
    ms = qBound(100, ms, 2000);
    if (m_heatInterval == ms)
      return;
    m_heatInterval = ms;
    emit heatChanged();
  }
  bool filesystem() const { return m_filesystem; }
  void setFilesystem(bool v) {
    if (v != m_filesystem) {
      ++m_queryGeneration; m_filesystem = v;
      m_cached = false;
      m_cells = QJsonArray{};
      m_rebuild = true;
      update();
    }
  }
  int renderedHeads()const{return m_hasVisual?int(m_heads.count):0;}
  bool healthMode()const{return m_healthMode;}
  void setHealthMode(bool value){if(m_healthMode==value)return;m_healthMode=value;invalidateMaps();emit diskChanged();}
  QRectF viewport() const { return m_viewport; }
  void setViewport(QRectF v) {
    if (v != m_viewport) {
      ++m_queryGeneration; m_viewport = v;
      m_cached = false;
      m_heatFetched.invalidate();
    }
  }
signals:
  void diskChanged();
  void hoverChanged();
  void heatChanged();

protected:
  void visualUpdated() override { update(); }
  QSGNode *updatePaintNode(QSGNode *, UpdatePaintNodeData *) override;
  void hoverMoveEvent(QHoverEvent *) override;

private:
  void invalidateMaps() {
    ++m_queryGeneration;
    m_cached = false; m_rebuild = true; m_heatRebuild = true;
    m_cells = {}; m_heatCells = {}; m_mapTime = 0;
    m_heatFetched.invalidate();
    m_hover.clear(); emit hoverChanged(); update();
  }
  bool m_queryPending=false;
  quint64 m_queryGeneration=0;
  QVariantMap m_disk;
  int m_detail = 0;
  QJsonArray m_cells;
  bool m_healthMode=false;
  bool m_cached = false, m_rebuild = true, m_filesystem = false;
  QRectF m_viewport;
  quint64 m_written = 0;
  quint64 m_fsRevision = 0;
  qint64 m_mapTime = 0;
  QString m_hover;
  bool m_heatEnabled = true, m_heatRebuild = true;
  double m_heatSeconds = 10.;
  int m_heatInterval = 150;
  QJsonArray m_heatCells;
  QElapsedTimer m_heatFetched;
};
