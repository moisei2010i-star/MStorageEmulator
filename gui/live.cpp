#include "live.h"
#include <QCoreApplication>
#include <QQuickWindow>
#include <QTimer>
#include <cmath>
LiveState::LiveState(QQuickItem *parent) : QQuickItem(parent) {
  // One GUI clock for all visible mechanisms and indicator rows.
  static QTimer *clock = [] {
    auto *t = new QTimer(QCoreApplication::instance());
    t->setTimerType(Qt::PreciseTimer);
    t->start(16);
    return t;
  }();
  connect(clock, &QTimer::timeout, this, &LiveState::tick);
}
QString LiveState::phase() const {
  static const char *names[]={"idle","seek","settle","rotation","processing","read","write","flush","error","retry","switch"};
  return QString::fromLatin1(names[qMin(m_visual.phase, 10u)]);
}
void LiveState::tick() {
  if (!isVisible() || !window() || !window()->isExposed())
    return;
  const QQuickItem *area = width() > 0 && height() > 0 ? this : parentItem();
  if (!area)
    return;
  QRectF rect = area->mapRectToScene(area->boundingRect());
  rect = rect.intersected(QRectF(0, 0, window()->width(), window()->height()));
  for (auto *p = area->parentItem(); p && !rect.isEmpty(); p = p->parentItem())
    if (p->clip())
      rect = rect.intersected(p->mapRectToScene(p->boundingRect()));
  if (rect.isEmpty())
    return;
  MslHeadsVisual heads;
  if(!msl_heads(uint32_t(m_id),&heads) || heads.count<1 || heads.count>8)return;
  m_heads=heads;uint32_t leds=0;const MslHeadVisual *active=&heads.heads[0];
  for(uint32_t i=0;i<heads.count;++i){leds|=heads.heads[i].leds;if(active->phase==0 && heads.heads[i].phase!=0&&heads.heads[i].phase!=8)active=&heads.heads[i];}
  MslVisual next{heads.angle,heads.rpm,active->radius,active->lba,active->track,active->sectorIndex,active->trackSectors,active->phase,leds};
  auto old = m_visual;
  bool first = !m_hasVisual;
  m_visual = next;
  m_hasVisual = true;
  if (first || old.phase != next.phase || old.leds != next.leds)
    emit activityChanged();
  if (first || std::abs(m_notifiedRpm - next.rpm) > .1) {
    m_notifiedRpm = next.rpm;
    emit rpmChanged();
  }
  if (first || old.radius != next.radius || old.lba != next.lba)
    emit positionChanged();
  visualUpdated();
}
