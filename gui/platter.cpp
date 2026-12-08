#include "platter.h"
#include "bridge.h"
#include <QDateTime>
#include <QHoverEvent>
#include <QJsonDocument>
#include <QCoreApplication>
#include <QPointer>
#include <QRunnable>
#include <QThreadPool>
#include <QSGGeometryNode>
#include <QSGTransformNode>
#include <QSGVertexColorMaterial>
#include <algorithm>
#include <cmath>
#include <vector>
#include <array>
namespace {
constexpr double tau = 6.283185307179586;
struct V {
  float x, y;
  unsigned char r, g, b, a;
};
void vertex(std::vector<V> &v, double x, double y, QColor c) {
  v.push_back({float(x), float(y), (unsigned char)(c.red() * c.alphaF()),
               (unsigned char)(c.green() * c.alphaF()),
               (unsigned char)(c.blue() * c.alphaF()),
               (unsigned char)c.alpha()});
}
void tri(std::vector<V> &v, QPointF a, QPointF b, QPointF c, QColor col) {
  vertex(v, a.x(), a.y(), col);
  vertex(v, b.x(), b.y(), col);
  vertex(v, c.x(), c.y(), col);
}
void rect(std::vector<V> &v, double x, double y, double w, double h, QColor c) {
  tri(v, {x, y}, {x + w, y}, {x + w, y + h}, c);
  tri(v, {x, y}, {x + w, y + h}, {x, y + h}, c);
}
void arc(std::vector<V> &v, double inner, double outer, double a, double b,
         QColor c, int steps = 1) {
  for (int i = 0; i < steps; ++i) {
    double x = a + (b - a) * i / steps, y = a + (b - a) * (i + 1) / steps;
    QPointF p(inner * cos(x), inner * sin(x)),
        q(outer * cos(x), outer * sin(x)), r(outer * cos(y), outer * sin(y)),
        s(inner * cos(y), inner * sin(y));
    tri(v, p, q, r, c);
    tri(v, p, r, s, c);
  }
}
QSGGeometryNode *geometry(std::vector<V> &v) {
  auto *n = new QSGGeometryNode;
  auto *g = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(),
                            int(v.size()));
  g->setDrawingMode(QSGGeometry::DrawTriangles);
  auto *p = g->vertexDataAsColoredPoint2D();
  for (auto &x : v) {
    p->set(x.x, x.y, x.r, x.g, x.b, x.a);
    ++p;
  }
  n->setGeometry(g);
  n->setFlag(QSGNode::OwnsGeometry);
  auto *m = new QSGVertexColorMaterial;
  // These meshes contain overlapping layers in painter order, including the
  // carriage frame and its metal inset. Keep depth writes disabled for them.
  m->setFlag(QSGMaterial::Blending, true);
  n->setMaterial(m);
  n->setFlag(QSGNode::OwnsMaterial);
  return n;
}
void replaceGeometry(QSGNode *parent, const std::vector<V> &vertices) {
  constexpr size_t limit=60000;
  auto *child=parent->firstChild();
  for(size_t offset=0;offset<vertices.size();offset+=limit) {
    const size_t count=qMin(limit,vertices.size()-offset);
    auto *next=child?child->nextSibling():nullptr;
    if(!child) {
      std::vector<V> chunk(vertices.begin()+offset,vertices.begin()+offset+count);
      parent->appendChildNode(geometry(chunk));
    } else {
      auto *node=static_cast<QSGGeometryNode *>(child);auto *g=node->geometry();
      if(g->vertexCount()!=int(count))g->allocate(int(count));
      auto *data=g->vertexDataAsColoredPoint2D();
      for(size_t i=0;i<count;++i){const auto &v=vertices[offset+i];data[i].set(v.x,v.y,v.r,v.g,v.b,v.a);}
      node->markDirty(QSGNode::DirtyGeometry);
    }
    child=next;
  }
  while(child){auto *next=child->nextSibling();parent->removeChildNode(child);delete child;child=next;}
}
void appendGeometry(QSGNode *parent, std::vector<V> &vertices) {
  constexpr size_t limit =
      60000; // Qt Quick's default batch indices are 16-bit.
  for (size_t offset = 0; offset < vertices.size(); offset += limit) {
    std::vector<V> chunk(vertices.begin() + offset,
                         vertices.begin() +
                             qMin(vertices.size(), offset + limit));
    parent->appendChildNode(geometry(chunk));
  }
}
void clear(QSGNode *n) {
  while (auto *c = n->firstChild()) {
    n->removeChildNode(c);
    delete c;
  }
}
struct Mechanism {
 QSGTransformNode *mount=new QSGTransformNode,*carriage=new QSGTransformNode;
 QSGNode *rails=new QSGNode,*marker=new QSGNode;double inner=-1,outer=-1;int headPhase=-1;
 Mechanism(){mount->appendChildNode(marker);mount->appendChildNode(rails);mount->appendChildNode(carriage);}
};
struct Root:QSGNode {
 QSGTransformNode *spin=new QSGTransformNode,*heat=new QSGTransformNode,*fixed=new QSGTransformNode;
 std::array<Mechanism,8> mechanisms; qint64 heatPainted=0;
 Root(){appendChildNode(spin);appendChildNode(heat);appendChildNode(fixed);for(auto &m:mechanisms)fixed->appendChildNode(m.mount);}
};
} // namespace
Platter::Platter(QQuickItem *p) : LiveState(p) {
  setFlag(ItemHasContents, true);
  setAcceptHoverEvents(true);
  connect(this, &QQuickItem::widthChanged, this, [this] {
    ++m_queryGeneration;
    m_cached = false;
    m_heatFetched.invalidate();
    update();
  });
  connect(this, &QQuickItem::heightChanged, this, [this] {
    ++m_queryGeneration;
    m_cached = false;
    m_heatFetched.invalidate();
    update();
  });
}
void Platter::setDisk(QVariantMap v) {
  if (m_disk["socket"] != v["socket"]) {m_hasVisual=false;invalidateMaps();}
  m_disk = v;
  if (!isVisible())
    return;
  auto written = v["written"].toULongLong();
  auto revision = m_healthMode?v["health"].toMap()["revision"].toULongLong():v["fsRevision"].toULongLong();
  auto now = QDateTime::currentMSecsSinceEpoch();
  auto cfg = v["config"].toMap();
  if (cfg.isEmpty() || v["tracks"].toInt() < 1)
    return;
  int first = 0, last = v["tracks"].toInt();
  if (m_detail > 0 && !m_viewport.isEmpty() && width() > 0 && height() > 0) {
    double outer = cfg["diameter"].toDouble() / 2.,
           pitch = cfg["pitch"].toDouble();
    double scale = qMin(width(), height()) / (outer * 2. * 1.22);
    double x0 = (m_viewport.left() - width() / 2.) / scale,
           x1 = (m_viewport.right() - width() / 2.) / scale;
    double y0 = (m_viewport.top() - height() / 2.) / scale,
           y1 = (m_viewport.bottom() - height() / 2.) / scale;
    double rmin = hypot(x0 > 0   ? x0
                        : x1 < 0 ? x1
                                 : 0,
                        y0 > 0   ? y0
                        : y1 < 0 ? y1
                                 : 0);
    double rmax = qMax(qMax(hypot(x0, y0), hypot(x0, y1)),
                       qMax(hypot(x1, y0), hypot(x1, y1)));
    first = qBound(0, int(floor((outer - rmax) / pitch)) - 1, last - 1);
    last = qBound(first + 1, int(ceil((outer - rmin) / pitch)) + 1, last);
  }
  double scale = qMin(width(), height()) / (cfg["diameter"].toDouble() * 1.22);
  int maxRows =
      qMax(1, int((last - first) * cfg["pitch"].toDouble() * scale / 1.4));
  QJsonObject request{{"cmd", m_healthMode?"health_map":"map"},        {"id", m_id},
                      {"level", m_detail},   {"filesystem", m_filesystem},
                      {"firstTrack", first}, {"lastTrack", last},
                      {"maxRows", maxRows}, {"maxColumns", qBound(96, int(tau * cfg["diameter"].toDouble() / 2. * scale / 2.), 4096)}};
  const bool mapNeeded=(!m_cached && now-m_mapTime>80) ||
      ((!m_filesystem && written!=m_written || m_filesystem && revision!=m_fsRevision || m_healthMode && (revision!=m_fsRevision||written!=m_written)) && now-m_mapTime>350);
  const bool heatNeeded=m_heatEnabled && !m_healthMode && (!m_heatFetched.isValid() || m_heatFetched.elapsed()>=m_heatInterval);
  if(!m_queryPending && (mapNeeded || heatNeeded)) {
    static QThreadPool *pool=[] {auto *p=new QThreadPool(QCoreApplication::instance());p->setMaxThreadCount(1);return p;}();
    m_queryPending=true;
    const auto generation=m_queryGeneration;
    const auto identity=m_disk["socket"];
    const double lifetime=m_heatSeconds;
    QPointer<Platter> self(this);
    pool->start(QRunnable::create([self,request,mapNeeded,heatNeeded,generation,identity,written,revision,lifetime] () mutable {
      QJsonObject map,heat;
      if(mapNeeded)map=Bridge::call(request);
      if(heatNeeded){request["cmd"]="heat";request["seconds"]=lifetime;heat=Bridge::call(request);}
      QMetaObject::invokeMethod(QCoreApplication::instance(),[self,map,heat,mapNeeded,heatNeeded,generation,identity,written,revision] {
        if(!self)return;
        self->m_queryPending=false;
        if(self->m_queryGeneration!=generation || self->m_disk["socket"]!=identity)return;
        if(mapNeeded){
          self->m_cells=map["ok"].toBool()?map["data"].toArray():QJsonArray{};
          self->m_cached=true;self->m_rebuild=true;self->m_written=written;self->m_fsRevision=revision;
          self->m_mapTime=QDateTime::currentMSecsSinceEpoch();
        }
        if(heatNeeded && heat["ok"].toBool()){
          self->m_heatCells=heat["data"].toArray();self->m_heatFetched.start();self->m_heatRebuild=true;
        }
        if(!self->m_hasVisual)self->update();
      },Qt::QueuedConnection);
    }));
  }
  if(!m_hasVisual)update();
  emit diskChanged();
}
QSGNode *Platter::updatePaintNode(QSGNode *old, UpdatePaintNodeData *) {
  auto *r = static_cast<Root *>(old);
  if (!r) {
    r = new Root;
    m_rebuild = true;
  }
  auto cfg = m_disk["config"].toMap();
  double diameter = cfg.value("diameter", 95.).toDouble(),
         outer = diameter / 2., inner = cfg.value("inner", 15.).toDouble();
  double scale = qMin(width(), height()) / (diameter * 1.22);
  double cx = width() / 2., cy = height() / 2.;
  QMatrix4x4 fixed;
  fixed.translate(cx, cy);
  fixed.scale(scale, scale);
  r->fixed->setMatrix(fixed);
  auto spin = fixed;
  spin.rotate(-(m_hasVisual?m_visual.angle:m_disk["angle"].toDouble()) * 360. / tau, 0, 0, 1);
  r->spin->setMatrix(spin);
  r->heat->setMatrix(spin);
  if (m_rebuild) {
    clear(r->spin);
    std::vector<V> v;
    arc(v, 0, outer + 0.6, 0, tau, QColor("#73818c"), 160);
    for (int i = 0; i < 160; ++i) {
      double a = tau * i / 160., b = tau * (i + 1) / 160.;
      auto shade = [](double angle) {
        double light = .12 + .18 * std::pow(std::abs(std::cos(angle - .7)), 8);
        return QColor::fromRgbF(.17 + light, .21 + light, .25 + light);
      };
      vertex(v, 0, 0, QColor("#354351"));
      vertex(v, outer * cos(a), outer * sin(a), shade(a));
      vertex(v, outer * cos(b), outer * sin(b), shade(b));
    }
    appendGeometry(r->spin, v);
    v.clear();
    for (auto entry : m_cells) {
      auto row = entry.toObject();
      auto values = row["values"].toArray();
      auto health=row["health"].toArray();
      double ri = row["inner"].toDouble(), ro = row["outer"].toDouble();
      for (int col = 0; col < values.size(); ++col) {
        double occupied = values[col].toDouble();
        double glow = (ro / outer);
        QColor free = QColor::fromRgbF(.16 + .14 * glow, .21 + .13 * glow,
                                       .27 + .13 * glow);
        QColor used("#27c9af");
        QColor color = QColor::fromRgbF(
            free.redF() * (1 - occupied) + used.redF() * occupied,
            free.greenF() * (1 - occupied) + used.greenF() * occupied,
            free.blueF() * (1 - occupied) + used.blueF() * occupied);
        if(m_healthMode && col<health.size() && health[col].toDouble()>0){double damage=health[col].toDouble();color=QColor::fromRgbF(.15+.85*damage,.75*(1-damage),.5*(1-damage));}
        double gap = m_detail > 0 ? qMin((ro - ri) * .12, .025) : 0.;
        double agap =
            m_detail > 1 ? qMin(0.08 / ro, tau / values.size() * .15) : 0.;
        arc(v, ri + gap, ro - gap, tau * col / values.size() + agap,
            tau * (col + 1) / values.size() - agap, color);
      }
    }
    appendGeometry(r->spin, v);
    v.clear();
    arc(v, 0, inner - 0.6, 0, tau, QColor("#a6b3bb"), 128);
    arc(v, 0, inner - 2, 0, tau, QColor("#354550"), 128);
    arc(v, 0, inner * .48, 0, tau, QColor("#a6b0b8"), 96);
    arc(v, 0, inner * .32, 0, tau, QColor("#17212b"), 64);
    for (int i = 0; i < 6; ++i) {
      double a = tau * i / 6.;
      double x = inner * .7 * cos(a), y = inner * .7 * sin(a);
      rect(v, x - .45, y - .45, .9, .9, QColor("#152530"));
    }
    rect(v, inner, 0, outer - inner, .22, QColor("#ccd8dc"));
    r->spin->appendChildNode(geometry(v));
    m_rebuild = false;
  }
  auto now = QDateTime::currentMSecsSinceEpoch();
  if (m_heatRebuild || (!m_heatCells.isEmpty() && now - r->heatPainted >= 33)) {
    std::vector<V> heat;
    if (m_heatEnabled && m_heatFetched.isValid()) {
      double elapsed = m_heatFetched.elapsed() / 1000.;
      for (auto item : m_heatCells) {
        auto cell = item.toObject();
        double age = cell["age"].toDouble() + elapsed;
        if (age >= m_heatSeconds)
          continue;
        QColor color(cell["write"].toBool() ? "#ff9b36" : "#53b9ff");
        color.setAlphaF(.95 * std::pow(1. - age / m_heatSeconds, .65));
        double a = cell["start"].toDouble(), b = cell["end"].toDouble();
        arc(heat, cell["inner"].toDouble(), cell["outer"].toDouble(), a, b,
            color, qMax(1, int(std::ceil((b - a) * 32))));
      }
    }
    replaceGeometry(r->heat, heat);
    m_heatRebuild = false;
    r->heatPainted = now;
  }
  const unsigned count=m_hasVisual?m_heads.count:1;
  for(unsigned i=0;i<8;++i){auto &mechanism=r->mechanisms[i];QMatrix4x4 mount;
   if(i>=count){mount.scale(0);mechanism.mount->setMatrix(mount);continue;}
   const auto h=m_hasVisual?m_heads.heads[i]:MslHeadVisual{m_disk.value("radius",outer).toDouble(),0,0,0,0,1,0,0};
   mount.rotate(h.station*360./tau,0,0,1);mechanism.mount->setMatrix(mount);
  std::vector<V> v;
  double radius=h.radius;
  QString phase=h.phase==5?"read":h.phase==6?"write":"idle";
  if (phase == "read" || phase == "write") {
    double pitch = cfg["pitch"].toDouble();
    auto track=int(h.track);
    double rr = outer - (track + .5) * pitch;
    double n=double(h.trackSectors);
    double start =
        double(h.sectorIndex) / n * tau - (m_hasVisual?m_heads.angle:m_disk["angle"].toDouble()) - h.station;
    arc(v, rr - pitch * .5, rr + pitch * .5, start, start + tau / n,
        QColor(phase == "write" ? "#ffae57" : "#69bfff"),
        2); // Exact sector, plus a visible marker at the actual head.
    arc(v, radius - .5, radius + .5, -.028, .028,
        QColor(phase == "write" ? "#ffae57" : "#69bfff"), 4);
  }
  replaceGeometry(mechanism.marker,v);v.clear();
  if(mechanism.inner!=inner || mechanism.outer!=outer) {
  // Two straight rails; the carriage translates along +X, never pivots.
  for (double y : {-2.7, 2.7}) {
    rect(v, inner - 3, y - .55, outer - inner + 10, 1.1, QColor("#0b121c"));
    rect(v, inner - 3, y - .3, outer - inner + 10, .6, QColor("#a2b1bf"));
    rect(v, inner - 3, y - .3, outer - inner + 10, .15, QColor("#edf5fc"));
  }
    replaceGeometry(mechanism.rails,v);v.clear();mechanism.inner=inner;mechanism.outer=outer;
  }
  QMatrix4x4 carriage;carriage.translate(radius,0);mechanism.carriage->setMatrix(carriage);
  int headPhase=phase=="write"?2:phase=="read"?1:0;
  if(mechanism.headPhase!=headPhase) {
  rect(v, 0 - 2.1, -4.1, 4.2, 8.2, QColor("#080e16"));
  rect(v, 0 - 1.8, -3.8, 3.6, 7.6, QColor("#667b8a"));
  rect(v, 0 - .8, -2.8, 1.6, 5.6, QColor("#263e4e"));
  tri(v, {0 - 1.6, -1.1}, {0 + 1.6, -1.1}, {0, 0},
      QColor("#eafaff"));
  rect(v, 0 - .22, -.22, .44, .44,
       QColor(phase == "write"  ? "#ffb355"
              : phase == "read" ? "#69bfff"
                                : "#e2eff9"));
  replaceGeometry(mechanism.carriage,v);mechanism.headPhase=headPhase;
  }
  }
  return r;
}
void Platter::hoverMoveEvent(QHoverEvent *e) {
  auto cfg = m_disk["config"].toMap();
  double d = cfg.value("diameter", 95.).toDouble();
  double scale = qMin(width(), height()) / (d * 1.22);
  double x = (e->position().x() - width() / 2.) / scale,
         y = (e->position().y() - height() / 2.) / scale;
  double radius = hypot(x, y);
  if (radius < cfg.value("inner", 15.).toDouble() || radius > d / 2.) {
    m_hover.clear();
    emit hoverChanged();
    return;
  }
  auto out =
      Bridge::call({{"cmd", "hover"},
                    {"id", m_id},
                    {"radius", radius},
                    {"angle", atan2(y, x) + (m_hasVisual?m_visual.angle:m_disk["angle"].toDouble())}});
  auto s = out["data"].toObject();
  if (s["unaddressed"].toBool()) {
    m_hover = "Неразмеченная область пластины: логические сектора отсутствуют";
    emit hoverChanged();
    return;
  }
  m_hover =
      QString("LBA %1  ·  дорожка %2  ·  сектор %3  ·  %4 B  ·  %5  ·  %6")
          .arg(s["lba"].toVariant().toString())
          .arg(s["track"].toInt())
          .arg(s["sector"].toInt())
          .arg(s["bytes"].toInt())
          .arg(
              m_filesystem
                  ? (s["allocated"].isNull() ? "ext4: карта недоступна" : s["allocated"].toBool() ? "ext4: занят" : "ext4: свободен")
                  : (s["written"].toBool() ? "записан" : "без записи"))
          .arg(s["last"] == "WRITE" ? "Последняя операция: запись" : s["last"] == "READ" ? "Последняя операция: чтение" : "Последняя операция: —");
  emit hoverChanged();
}
