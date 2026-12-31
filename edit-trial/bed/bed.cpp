// SPDX-License-Identifier: LGPL-2.1-or-later
#include <QtGui/QGuiApplication>
#include <QtGui/QTouchEvent>
#include <QtGui/QTouchDevice>
#include <QtQuick/QQuickView>
#include <QtQuick/QQuickItem>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlExpression>
#include <QtCore/QElapsedTimer>
#include <QtCore/QFile>
#include <QtCore/QTextStream>
#include <cstdio>
#include <QtGui/QScreen>
QRect QScreen::geometry() const{return QRect(0,0,1080,2280);} QRect QScreen::availableGeometry() const{return QRect(0,0,1080,2280);}
QSize QScreen::size() const{return QSize(1080,2280);} QSize QScreen::availableSize() const{return QSize(1080,2280);}
static QQuickView *view; static QTouchDevice *dev; static QElapsedTimer clk;
static void spin(int ms){QElapsedTimer t;t.start();do{QCoreApplication::processEvents(QEventLoop::AllEvents,2);}while(t.elapsed()<ms);}
static void touch(Qt::TouchPointState s,QPointF p){static QPointF start,last;if(s==Qt::TouchPointPressed)start=last=p;
 QTouchEvent::TouchPoint tp(1);tp.setState(s);tp.setPos(p);tp.setScenePos(p);tp.setScreenPos(p);tp.setStartPos(start);tp.setStartScenePos(start);tp.setStartScreenPos(start);tp.setLastPos(last);tp.setLastScenePos(last);tp.setLastScreenPos(last);tp.setPressure(1);last=p;
 QTouchEvent e(s==Qt::TouchPointPressed?QEvent::TouchBegin:s==Qt::TouchPointReleased?QEvent::TouchEnd:QEvent::TouchUpdate,dev,Qt::NoModifier,s,{tp});
 e.setWindow(view);e.setTarget(view);e.setTimestamp(clk.elapsed());QCoreApplication::sendEvent(view,&e);}
#include <QtGui/QInputMethodEvent>
extern "C" void edittrial_register();
static void ime(const QString&pre,const QString&com,int from,int len){QInputMethodEvent e(pre,{});e.setCommitString(com,from,len);if(auto*o=view->focusObject())QCoreApplication::sendEvent(o,&e);else printf("no focus object\n");}
static void key(int k){for(auto t:{QEvent::KeyPress,QEvent::KeyRelease}){QKeyEvent e(t,k,Qt::NoModifier);QCoreApplication::sendEvent(view,&e);}}
static QVariant eval(const QString&x){QQmlExpression q(qmlContext(view->rootObject()),view->rootObject(),x);QVariant v=q.evaluate();if(q.hasError())printf("evalerr %s\n",qPrintable(q.error().toString()));return v;}
extern "C" int edittrial_bed(int c,char**v){QGuiApplication a(c,v);clk.start();dev=new QTouchDevice;dev->setType(QTouchDevice::TouchScreen);dev->setCapabilities(QTouchDevice::Position);
 edittrial_register();QQuickView w;view=&w;w.rootContext()->setContextProperty("samples",QString::fromLocal8Bit(v[3]));w.rootContext()->setContextProperty("startWith",QString::fromLocal8Bit(v[4]));w.setResizeMode(QQuickView::SizeRootObjectToView);w.resize(1080,2280);w.setSource(QUrl::fromLocalFile(v[1]));
 if(!w.rootObject()){for(auto&e:w.errors())printf("%s\n",qPrintable(e.toString()));return 1;}
 spin(300);QFile f(v[2]);f.open(QIODevice::ReadOnly);QTextStream in(&f);
 while(!in.atEnd()){QString l=in.readLine().trimmed();if(l.isEmpty()||l[0]=='#')  {printf("%s\n",qPrintable(l));continue;}
  QString cmd=l.section(' ',0,0),r=l.section(' ',1);
  if(cmd=="eval"){printf("   %s = %s\n",qPrintable(r),qPrintable(eval(r).toString()));}
  else if(cmd=="wait")spin(r.toInt());
  else if(cmd=="key")key(r=="enter"?Qt::Key_Return:Qt::Key_Backspace);
  else if(cmd=="ime"){auto n=r.split('|');ime(n.value(0),n.value(1),n.value(2,"0").toInt(),n.value(3,"0").toInt());}
  else if(cmd=="type"){for(const QString&word:r.split(' ')){for(int i=1;i<=word.size();++i){ime(word.left(i),QString(),0,0);spin(30);}ime(QString(),word+" ",0,0);spin(30);}}
  else if(cmd=="until"){QElapsedTimer t;t.start();while(!eval(r).toBool()&&t.elapsed()<60000)spin(5);printf("   until %s after %lld\n",qPrintable(r),t.elapsed());}
  else if(cmd=="shot"){QImage i=w.grabWindow();i.save(r);printf("   shot %s %dx%d\n",qPrintable(r),i.width(),i.height());}
  else if(cmd=="tap"){auto n=r.split(' ');QPointF p(n[0].toDouble(),n[1].toDouble());touch(Qt::TouchPointPressed,p);spin(n.value(2,"50").toInt());touch(Qt::TouchPointReleased,p);}
  else if(cmd=="swipe"){auto n=r.split(' ');QPointF p(n[0].toDouble(),n[1].toDouble()),q(n[2].toDouble(),n[3].toDouble());int ms=n.value(4,"300").toInt();touch(Qt::TouchPointPressed,p);QElapsedTimer t;t.start();while(t.elapsed()<ms){spin(8);double k=qMin(1.0,t.elapsed()/double(ms));touch(Qt::TouchPointMoved,p+(q-p)*k);
 static QString was;QQuickItem*g=view->mouseGrabberItem();QString now=g?QString("%1 keep=%2").arg(g->metaObject()->className()).arg(g->keepMouseGrab()):QString("none");if(now!=was||t.elapsed()<12){printf("      %.0f%% grab %s left=%s\n",k*100,qPrintable(now),qPrintable(eval("pageStack.pressed+\" \"+pageStack._leftFlickDifference").toString()));was=now;}}touch(Qt::TouchPointReleased,q);}
  else if(cmd=="holddrag"){auto n=r.split(' ');QPointF p(n[0].toDouble(),n[1].toDouble()),q(n[3].toDouble(),n[4].toDouble());touch(Qt::TouchPointPressed,p);spin(n[2].toInt());int ms=n[5].toInt();QElapsedTimer t;t.start();while(t.elapsed()<ms){spin(8);touch(Qt::TouchPointMoved,p+(q-p)*qMin(1.0,t.elapsed()/double(ms)));}spin(n.value(6,"0").toInt());touch(Qt::TouchPointReleased,q);}
  else if(cmd=="tapat"){auto n=eval(r).toString().split(' ');QPointF p(n[0].toDouble(),n[1].toDouble());touch(Qt::TouchPointPressed,p);spin(50);touch(Qt::TouchPointReleased,p);}
  else if(cmd=="swipefrom"){auto a=eval(r.section(' ',0,0)).toString().split(' ');auto n=r.split(' ');QPointF p(a[0].toDouble(),a[1].toDouble()),q(n[1].toDouble(),n[2].toDouble());int ms=n[3].toInt();touch(Qt::TouchPointPressed,p);QElapsedTimer t;t.start();while(t.elapsed()<ms){spin(8);touch(Qt::TouchPointMoved,p+(q-p)*qMin(1.0,t.elapsed()/double(ms)));}spin(n[4].toInt());touch(Qt::TouchPointReleased,q);}
  else if(cmd=="path"){auto n=r.split(' ');int ms=n.takeLast().toInt();QVector<QPointF> q;for(int i=0;i+1<n.size();i+=2)q<<QPointF(n[i].toDouble(),n[i+1].toDouble());touch(Qt::TouchPointPressed,q[0]);QElapsedTimer t;t.start();int seg=q.size()-1;while(t.elapsed()<ms){spin(8);double k=qMin(1.0,t.elapsed()/double(ms))*seg;int i=qMin(seg-1,int(k));touch(Qt::TouchPointMoved,q[i]+(q[i+1]-q[i])*(k-i));}touch(Qt::TouchPointReleased,q.last());}
  fflush(stdout);}
 return 0;}
