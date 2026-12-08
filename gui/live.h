#pragma once
#include <QQuickItem>
#include <cstdint>
// Stable, allocation-free ABI. Coordinates are calculated by the Rust engine.
struct MslVisual {
  double angle, rpm, radius;
  uint64_t lba, track, sectorIndex, trackSectors;
  uint32_t phase, leds;
};
struct MslHeadVisual { double radius,station; uint64_t lba,track,sectorIndex,trackSectors; uint32_t phase,leds; };
struct MslHeadsVisual {uint32_t count,reserved;double angle,rpm;MslHeadVisual heads[8];};
static_assert(sizeof(MslHeadVisual)==56);
static_assert(sizeof(MslHeadsVisual)==472);
extern "C" bool msl_heads(uint32_t id,MslHeadsVisual *out);
extern "C" bool msl_visual(uint32_t id, MslVisual *out);
class LiveState : public QQuickItem {
  Q_OBJECT
  Q_PROPERTY(int diskId READ diskId WRITE setDiskId NOTIFY diskIdChanged)
  Q_PROPERTY(double rpm READ rpm NOTIFY rpmChanged)
  Q_PROPERTY(QString phase READ phase NOTIFY activityChanged)
  Q_PROPERTY(bool ready READ ready NOTIFY activityChanged)
  Q_PROPERTY(bool reading READ reading NOTIFY activityChanged)
  Q_PROPERTY(bool writing READ writing NOTIFY activityChanged)
  Q_PROPERTY(bool seeking READ seeking NOTIFY activityChanged)
  Q_PROPERTY(bool failed READ failed NOTIFY activityChanged)
  Q_PROPERTY(double radius READ radius NOTIFY positionChanged)
  Q_PROPERTY(qulonglong lba READ lba NOTIFY positionChanged)
  Q_PROPERTY(qulonglong track READ track NOTIFY positionChanged)
public:
  explicit LiveState(QQuickItem *parent = nullptr);
  int diskId() const { return m_id; }
  virtual void setDiskId(int id) {
    if (m_id == id)
      return;
    m_id = id;
    m_hasVisual = false;
    emit diskIdChanged();
  }
  double rpm() const { return m_visual.rpm; }
  QString phase() const;
  bool ready() const { return m_visual.leds & 1; }
  bool reading() const { return m_visual.leds & 2; }
  bool writing() const { return m_visual.leds & 4; }
  bool seeking() const { return m_visual.leds & 8; }
  bool failed() const { return m_visual.leds & 16; }
  double radius() const { return m_visual.radius; }
  qulonglong lba() const { return m_visual.lba; }
  qulonglong track() const { return m_visual.track; }
signals:
  void diskIdChanged();
  void activityChanged();
  void rpmChanged();
  void positionChanged();

protected:
  virtual void visualUpdated() {}
  MslVisual m_visual{};
  MslHeadsVisual m_heads{};
  bool m_hasVisual = false;
  int m_id = 0;
  double m_notifiedRpm = -1;

private:
  void tick();
};
