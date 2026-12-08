#include "sectors.h"
#include "bridge.h"
#include <QCoreApplication>
#include <QHoverEvent>
#include <QMouseEvent>
#include <QPointer>
#include <QRunnable>
#include <QSGGeometryNode>
#include <QSGVertexColorMaterial>
#include <QThreadPool>
#include <QTimer>
#include <QWheelEvent>
#include <cmath>
namespace {
QThreadPool *workers() {
  static auto *pool = [] {
    auto *p = new QThreadPool(QCoreApplication::instance());
    p->setMaxThreadCount(1);
    return p;
  }();
  return pool;
}
}
SectorView::SectorView(QQuickItem *p) : QQuickItem(p) {
  setFlag(ItemHasContents, true);
  setAcceptHoverEvents(true);
  setAcceptedMouseButtons(Qt::LeftButton);
  auto *timer = new QTimer(this);
  timer->setInterval(250);
  connect(timer, &QTimer::timeout, this, [this] { refresh(); });
  timer->start();
}
void SectorView::reset() {
  ++m_generation;
  m_data = {};
  m_total = 0;
  m_hover.clear();
  update();
  emit changed();
  emit hoverChanged();
}
void SectorView::setDiskId(int v) {
  if (m_id == v)
    return;
  m_id = v;
  m_first = m_selected = 0;
  reset();
}
void SectorView::setIdentity(QString v) {
  if (m_identity == v)
    return;
  m_identity = v;
  m_first = m_selected = 0;
  reset();
}
void SectorView::setFirstLba(qulonglong v) {
  if (m_total)
    v = qMin(v, m_total - 1);
  if (m_first == v)
    return;
  m_first = v;
  ++m_generation;
  m_data = {};
  update();
  emit changed();
  refresh();
}
void SectorView::goTo(qulonglong lba) {
  m_selected = m_total ? qMin(lba, m_total - 1) : lba;
  setFirstLba(m_selected);
  emit changed();
  update();
  refresh();
}
void SectorView::setCellSize(int v) {
  v = qBound(12, v, 160);
  if (v == m_size)
    return;
  m_size = v;
  ++m_generation;
  m_data = {};
  emit changed();
  update();
  refresh();
}
void SectorView::geometryChange(const QRectF &a, const QRectF &b) {
  QQuickItem::geometryChange(a, b);
  if(a.size()!=b.size()){++m_generation;emit changed();update();}
}
void SectorView::nextWritten() { refresh(true); }
void SectorView::refresh(bool find) {
  if (!isVisible() || !window() || m_pending || m_identity.isEmpty() ||
      width() < 1 || height() < 1)
    return;
  m_pending = true;
  emit changed();
  const auto generation = m_generation;
  QPointer<SectorView> self(this);
  QJsonObject request{{"cmd", find ? "next_written" : "sector_window"},
                      {"id", m_id},
                      {"first", double(m_first)},
                      {"count", pageSize()},
                      {"from", double(m_selected + 1)}, {"seconds",m_seconds}};
  workers()->start(QRunnable::create([self, request, generation, find] {
    auto result = Bridge::call(request);
    QMetaObject::invokeMethod(
        QCoreApplication::instance(),
        [self, result, generation, find] {
          if (!self)
            return;
          self->m_pending = false;
          if (generation != self->m_generation) {
            emit self->changed();
            return;
          }
          if (!result["ok"].toBool()) {
            self->m_message = result["error"].toString();
            emit self->changed();
            return;
          }
          const auto data = result["data"].toObject();
          if (find) {
            if (data["found"].toBool()) {
              self->m_message = data["wrapped"].toBool()
                                    ? "Поиск продолжен с начала диска"
                                    : "Найден записанный сектор";
              self->goTo(data["lba"].toVariant().toULongLong());
            } else
              self->m_message = "Записанных секторов нет";
          } else {
            self->m_data = data;
            self->m_total = data["total"].toVariant().toULongLong();
            self->m_first = data["first"].toVariant().toULongLong();
            self->m_selected = qMin(self->m_selected, self->m_total - 1);
            self->update();
          }
          emit self->changed();
        },
        Qt::QueuedConnection);
  }));
}
QVariantMap SectorView::info(qulonglong lba) const {
  auto flags = m_data["flags"].toArray();
  if (lba < m_first || lba - m_first >= quint64(flags.size()))
    return {};
  const auto tracks = m_data["tracks"].toArray();
  int lo = 0, hi = tracks.size();
  while (lo < hi) {
    int mid = (lo + hi) / 2;
    if (tracks[mid].toObject()["first"].toVariant().toULongLong() <= lba)
      lo = mid + 1;
    else
      hi = mid;
  }
  if (lo == 0)
    return {};
  auto track = tracks[lo - 1].toObject();
  const auto sector = lba - track["first"].toVariant().toULongLong();
  const int flag = flags[int(lba - m_first)].toInt();
  return {{"lba", lba},
          {"track", track["track"].toVariant()},
          {"sector", sector},
          {"radius", track["radius"].toDouble()},
          {"angle", 360. * double(sector) / track["count"].toDouble()},
          {"bytes", m_data["bytes"].toInt()},
          {"written", bool(flag & 1)}, {"damage",m_data["damage"].toArray()[int(lba-m_first)].toInt()},{"rewrites",m_data["rewrites"].toArray()[int(lba-m_first)].toVariant()},
          {"filesystemAvailable", m_data["filesystemAvailable"].toBool()},
          {"allocated", bool(flag & 2)},
          {"last", flag & 8   ? "Запись"
                   : flag & 4 ? "Чтение"
                              : "—"}};
}
QVariantMap SectorView::selectedInfo() const { return info(m_selected); }
int SectorView::indexAt(QPointF p) const {
  if (p.x() < 0 || p.y() < 0)
    return -1;
  int col = int(p.x()) / m_size, row = int(p.y()) / m_size;
  if (col >= columns())
    return -1;
  int n = row * columns() + col;
  return n < loadedCount() ? n : -1;
}
void SectorView::hoverMoveEvent(QHoverEvent *e) {
  int n = indexAt(e->position());
  if (n < 0) {
    m_hover.clear();
  } else {
    auto v = info(m_first + n);
    m_hover = QString("LBA %1 · дорожка %2 · сектор %3 · %4 байт · %5 · %6")
                  .arg(v["lba"].toString(), v["track"].toString(),
                       v["sector"].toString(), v["bytes"].toString(),
                       v["written"].toBool() ? "есть запись" : "без записи",
                       v["last"].toString());
  }
  emit hoverChanged();
}
void SectorView::mousePressEvent(QMouseEvent *e) {
  int n = indexAt(e->position());
  if (n >= 0) {
    m_selected = m_first + n;
    update();
    emit changed();
  }
  e->accept();
}
void SectorView::wheelEvent(QWheelEvent *e) {
  qint64 step = qint64(columns()) * 3 * (e->angleDelta().y() < 0 ? 1 : -1);
  goTo(qulonglong(qMax<qint64>(0, qint64(m_first) + step)));
  e->accept();
}
QSGNode *SectorView::updatePaintNode(QSGNode *old, UpdatePaintNodeData *) {
  auto *node = static_cast<QSGGeometryNode *>(old);
  auto flags = m_data["flags"].toArray();
  const int count = flags.size();
  if (!node) {
    node = new QSGGeometryNode;
    auto *g =
        new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 0);
    g->setDrawingMode(QSGGeometry::DrawTriangles);
    node->setGeometry(g);
    node->setFlag(QSGNode::OwnsGeometry);
    auto *m = new QSGVertexColorMaterial;
    m->setFlag(QSGMaterial::Blending, true);
    node->setMaterial(m);
    node->setFlag(QSGNode::OwnsMaterial);
  }
  auto *g = node->geometry();
  const bool selection=m_healthMode&&m_selected>=m_first&&m_selected-m_first<quint64(count);
  const int vertices=count*6+(selection?24:0);
  if(g->vertexCount()!=vertices)g->allocate(vertices);
  auto *v = g->vertexDataAsColoredPoint2D();
  for (int i = 0; i < count; ++i) {
    int f = flags[i].toInt();
    bool occupied = m_fs ? bool(f & 2) : bool(f & 1);
    QColor c = m_fs && !m_data["filesystemAvailable"].toBool()
                   ? QColor("#55475e")
               : occupied ? QColor("#27c9af")
                          : QColor("#344454");
    if(m_healthMode){double damage=m_data["damage"].toArray()[i].toDouble()/100.;if(damage>0)c=QColor::fromRgbF(.15+.85*damage,.75*(1-damage),.5*(1-damage));}
    if (!m_healthMode && m_heat && (f & 12))
      c = f & 8 ? QColor("#ff9b36") : QColor("#53b9ff");
    if (!m_healthMode && m_first + quint64(i) == m_selected)
      c = QColor("#e8d98a");
    float x = (i % columns()) * m_size + 1, y = (i / columns()) * m_size + 1,
          w = m_size - 2;
    const QPointF p[] = {{x, y}, {x + w, y},     {x + w, y + w},
                         {x, y}, {x + w, y + w}, {x, y + w}};
    for (int j = 0; j < 6; ++j)
      v[i * 6 + j].set(p[j].x(), p[j].y(), c.red(), c.green(), c.blue(), 255);
  }
  if(selection){const int index=int(m_selected-m_first);const float x=(index%columns())*m_size+1,y=(index/columns())*m_size+1,w=m_size-2;int at=count*6;
   auto line=[&](float a,float b,float c,float d){const QPointF p[]={{a,b},{a+c,b},{a+c,b+d},{a,b},{a+c,b+d},{a,b+d}};for(auto q:p)v[at++].set(q.x(),q.y(),245,239,204,255);};
   line(x,y,w,2);line(x,y+w-2,w,2);line(x,y,2,w);line(x+w-2,y,2,w);
  }
  node->markDirty(QSGNode::DirtyGeometry);
  return node;
}
