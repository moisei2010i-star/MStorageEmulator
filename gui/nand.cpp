#include "nand.h"
#include <QSGGeometryNode>
#include <QSGVertexColorMaterial>
#include <QMouseEvent>
#include <QHoverEvent>
#include <QWheelEvent>
#include <algorithm>
#include <cmath>
NandView::NandView(QQuickItem*p):QQuickItem(p){
 setFlag(ItemHasContents,true);setAcceptedMouseButtons(Qt::LeftButton);setAcceptHoverEvents(true);
}
void NandView::geometryChange(const QRectF&n,const QRectF&o){QQuickItem::geometryChange(n,o);update();}
int NandView::indexAt(QPointF p)const{
 int count=m_states.isEmpty()?m_cells.size():m_states.size();int rows=qMax(1,(count+m_columns-1)/m_columns);
 if(width()<=0||height()<=0||p.x()<0||p.y()<0||p.x()>=width()||p.y()>=height())return -1;
 double cw=m_cellPixels>0?m_cellPixels:width()/m_columns,ch=m_cellPixels>0?m_cellPixels:height()/rows;
 int col=p.x()/cw,row=p.y()/ch,i=row*m_columns+col;
 return col<m_columns&&i<count?i:-1;
}
void NandView::mousePressEvent(QMouseEvent*e){forceActiveFocus();m_press=m_last=e->position();m_dragged=false;}
void NandView::mouseMoveEvent(QMouseEvent*e){if((e->position()-m_press).manhattanLength()>5)m_dragged=true;if(m_dragged){emit panned(m_last.y()-e->position().y());m_last=e->position();}}
void NandView::mouseReleaseEvent(QMouseEvent*e){if(!m_dragged){int i=indexAt(e->position());if(i>=0)emit selected(i);}}
void NandView::wheelEvent(QWheelEvent*e){emit zoomed(e->angleDelta().y()!=0?e->angleDelta().y():e->pixelDelta().y());e->accept();}
void NandView::hoverMoveEvent(QHoverEvent*e){emit hovered(indexAt(e->position()));}
QSGNode*NandView::updatePaintNode(QSGNode*old,UpdatePaintNodeData*){
 auto*root=old?old:new QSGNode;
 const bool compact=!m_states.isEmpty();
 const int count=compact?qMin(524288,int(m_states.size())):qMin(16384,int(m_cells.size()));
 const int vertices=compact?6:24;
 // Qt's renderer batches with 16-bit vertex indices. Keep each geometry below 65536 vertices.
 const int chunkSize=2048,chunks=(count+chunkSize-1)/chunkSize;
 while(root->childCount()>chunks){auto*last=root->lastChild();root->removeChildNode(last);delete last;}
 while(root->childCount()<chunks){
  auto*n=new QSGGeometryNode;auto*g=new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(),0);
  g->setDrawingMode(QSGGeometry::DrawTriangles);n->setGeometry(g);n->setFlag(QSGNode::OwnsGeometry);
  n->setMaterial(new QSGVertexColorMaterial);n->setFlag(QSGNode::OwnsMaterial);root->appendChildNode(n);
 }
 const int rows=qMax(1,(count+m_columns-1)/m_columns);
 const float cw=m_cellPixels>0?m_cellPixels:width()/m_columns,ch=m_cellPixels>0?m_cellPixels:height()/rows;
 // Dense maps have hairline dividers, not thick empty grid gutters.
 const float gap=qMin(cw,ch)>=3?0.5f:0.15f;
 QVector<QColor> highlights(count);QVector<double> strengths(count,0.);
 for(const auto &entry:m_activity){
  auto e=entry.toMap();double start=e["start"].toDouble(),end=e["end"].toDouble();
  if(m_clock<start||m_clock-end>0.65)continue;
  const double phys=e["phys"].toDouble();
  int lo=0,hi=count;
  if(compact){double relative=phys-m_grid["first"].toDouble();if(relative<0||relative>=count)continue;lo=int(relative)+1;}
  else{
  while(lo<hi){int mid=(lo+hi)/2;if(m_cells[mid].toMap()["phys_first"].toDouble()<=phys)lo=mid+1;else hi=mid;}
  }
  int i=lo-1;if(i<0||(!compact&&phys>=m_cells[i].toMap()["phys_end"].toDouble()))continue;
  double strength=m_clock<=end?1.:qMax(0.,1.-(m_clock-end)/.65)*.8;
  if(strength<=strengths[i])continue;
  strengths[i]=strength;QString op=e["operation"].toString();
  highlights[i]=op.contains("write")?QColor("#ffbd65"):op=="erase"?QColor("#df87ff"):QColor("#67c4ff");
 }
 const QColor palette[]={QColor("#29c7ae"),QColor("#b58b48"),QColor("#26394b"),QColor("#ed5965")};
 const QColor compactPalette[]={palette[2],palette[0],palette[1],palette[3]};
 const auto wears=m_grid["wear"].toList(),temps=m_grid["temperatures"].toList();
 const quint64 gridFirst=m_grid["first"].toULongLong(),ppb=qMax(1ULL,m_grid["pages_per_block"].toULongLong()),blockFirst=m_grid["block_first"].toULongLong();
 const int channels=qMax(1,m_grid["channels"].toInt());
 auto*node=root->firstChild();
 for(int begin=0;begin<count;begin+=chunkSize,node=node->nextSibling()){
  auto*n=static_cast<QSGGeometryNode*>(node);int end=qMin(count,begin+chunkSize);
  auto*g=n->geometry();g->allocate((end-begin)*vertices);auto*v=g->vertexDataAsColoredPoint2D();
 for(int i=begin;i<end;++i){
  if(compact){
   quint64 phys=gridFirst+i;
   int block=int(phys/ppb-blockFirst);int state=m_states[i].unicode()-'0';
   QColor color=compactPalette[qBound(0,state,3)];
   if(m_mode=="wear"){double w=block>=0&&block<wears.size()?qBound(0.,wears[block].toDouble(),1.):0.;color=QColor::fromRgbF(.15+.85*w,.7*(1-w),.5*(1-w));}
   if(m_mode=="channel")color=QColor::fromHsv((int(phys/ppb%channels)*47)%360,150,210);
   if(m_mode=="temperature"){double t=block>=0&&block<temps.size()?qBound(0.,(temps[block].toDouble()-25.)/60.,1.):0.;color=QColor::fromHsvF((1.-t)*.62,.8,.9);}
   if(m_mode=="activity")color=QColor("#233648");
   if((m_mode=="activity"||m_mode=="state")&&strengths[i]>0){auto h=highlights[i];double a=strengths[i];color=QColor::fromRgbF(color.redF()*(1-a)+h.redF()*a,color.greenF()*(1-a)+h.greenF()*a,color.blueF()*(1-a)+h.blueF()*a);}
   float x=std::floor((i%m_columns)*cw)+gap,y=std::floor((i/m_columns)*ch)+gap;
   float x1=std::floor((i%m_columns+1)*cw)-gap,y1=std::floor((i/m_columns+1)*ch)-gap;
   int k=(i-begin)*6,r=color.red(),gg=color.green(),b=color.blue();
   v[k].set(x,y,r,gg,b,255);v[k+1].set(x1,y,r,gg,b,255);v[k+2].set(x1,y1,r,gg,b,255);v[k+3].set(x,y,r,gg,b,255);v[k+4].set(x1,y1,r,gg,b,255);v[k+5].set(x,y1,r,gg,b,255);continue;
  }
  auto c=m_cells[i].toMap();double total=qMax(1.,c["total_pages"].toDouble());
  const double fractions[]={c["valid_pages"].toDouble()/total,c["stale_pages"].toDouble()/total,
    c["free_pages"].toDouble()/total,c["bad_pages"].toDouble()/total};
  float x=(i%m_columns)*cw+gap,y=(i/m_columns)*ch+gap;
  float available=qMax(0.f,cw-2*gap),bottom=y+qMax(0.f,ch-2*gap),offset=0;
  for(int part=0;part<4;++part){
   QColor color=palette[part];
   if(m_mode=="wear"){double w=qBound(0.,c["wear"].toDouble(),1.);color=QColor::fromRgbF(.15+.85*w,.7*(1-w),.5*(1-w));}
   if(m_mode=="channel")color=c["channel"].isNull()?QColor("#7d8b9e"):QColor::fromHsv((c["channel"].toInt()*47)%360,150,210);
   if(m_mode=="temperature"){double t=qBound(0.,(c["temperature"].toDouble()-25.)/60.,1.);color=QColor::fromHsvF((1.-t)*.62,.8,.9);}
   if(m_mode=="activity")color=QColor("#233648");
   if((m_mode=="activity"||m_mode=="state")&&strengths[i]>0){
    const QColor h=highlights[i];double a=strengths[i];
    color=QColor::fromRgbF(color.redF()*(1-a)+h.redF()*a,color.greenF()*(1-a)+h.greenF()*a,color.blueF()*(1-a)+h.blueF()*a);
   }
   float left=x+offset;offset+=available*fractions[part];float right=x+offset;
   int k=(i-begin)*24+part*6,r=color.red(),gg=color.green(),b=color.blue();
   v[k].set(left,y,r,gg,b,255);v[k+1].set(right,y,r,gg,b,255);v[k+2].set(right,bottom,r,gg,b,255);
   v[k+3].set(left,y,r,gg,b,255);v[k+4].set(right,bottom,r,gg,b,255);v[k+5].set(left,bottom,r,gg,b,255);
  }
 }
 n->markDirty(QSGNode::DirtyGeometry);
 }
 return root;
}
