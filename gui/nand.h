#pragma once
#include <QQuickItem>
#include <QVariantList>
#include <QVariantMap>
class NandView:public QQuickItem{
 Q_OBJECT
 Q_PROPERTY(QVariantMap grid READ grid WRITE setGrid NOTIFY changed)
 Q_PROPERTY(double cellPixels READ cellPixels WRITE setCellPixels NOTIFY changed)
 Q_PROPERTY(QVariantList cells READ cells WRITE setCells NOTIFY changed)
 Q_PROPERTY(QVariantList activity READ activity WRITE setActivity NOTIFY changed)
 Q_PROPERTY(double clock READ clock WRITE setClock NOTIFY changed)
 Q_PROPERTY(int columns READ columns WRITE setColumns NOTIFY changed)
 Q_PROPERTY(QString mode READ mode WRITE setMode NOTIFY changed)
public:
 explicit NandView(QQuickItem*p=nullptr);
 QVariantMap grid()const{return m_grid;}void setGrid(QVariantMap v){m_grid=std::move(v);m_states=m_grid["states"].toString();update();emit changed();}
 double cellPixels()const{return m_cellPixels;}void setCellPixels(double v){m_cellPixels=v;update();}
 QVariantList cells()const{return m_cells;}void setCells(QVariantList v){m_cells=std::move(v);emit changed();update();}
 QVariantList activity()const{return m_activity;}void setActivity(QVariantList v){if(v==m_activity)return;m_activity=std::move(v);update();}
 double clock()const{return m_clock;}void setClock(double v){bool active=false;for(const auto &item:m_activity){auto e=item.toMap();double a=e["start"].toDouble(),b=e["end"].toDouble()+.7;if((m_clock>=a&&m_clock<=b)||(v>=a&&v<=b)){active=true;break;}}m_clock=v;if(active)update();}
 int columns()const{return m_columns;}void setColumns(int n){m_columns=qBound(1,n,4096);emit changed();update();}
 QString mode()const{return m_mode;}void setMode(QString v){m_mode=v;emit changed();update();}
signals:void zoomed(int delta);void panned(double pixels);void changed();void selected(int index);void hovered(int index);
protected:QSGNode*updatePaintNode(QSGNode*,UpdatePaintNodeData*)override;void mousePressEvent(QMouseEvent*)override;void hoverMoveEvent(QHoverEvent*)override;void wheelEvent(QWheelEvent*)override;void mouseMoveEvent(QMouseEvent*)override;void mouseReleaseEvent(QMouseEvent*)override;void geometryChange(const QRectF&,const QRectF&)override;
private:QVariantMap m_grid;QString m_states;double m_cellPixels=0;QPointF m_press,m_last;bool m_dragged=false;QVariantList m_cells,m_activity;double m_clock=0;int m_columns=16;QString m_mode="state";int indexAt(QPointF)const;
};
