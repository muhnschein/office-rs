// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]

use crate::desk;
use cpp::cpp;
use office_core::fingers::{Finger, Heard, Lead, Pinch};
use qmetaobject::prelude::*;
use qmetaobject::{QPointer, QQuickItem};
use std::cell::RefCell;
use std::collections::BTreeMap;

const LEAVE: i32 = 0;
const SWALLOW: i32 = 1;
const TAKE_OVER: i32 = 2;

cpp! {{
    #include <QtCore/QCoreApplication>
    #include <QtCore/QPointer>
    #include <QtCore/QVector>
    #include <QtGui/QTouchEvent>
    #include <QtQuick/QQuickItem>
    #include <QtQuick/QQuickWindow>

    struct OfficeFinger {
        int id;
        double x;
        double y;
        bool lifted;
        bool outside;
    };

    class OfficeTouches : public QObject {
    public:
        OfficeTouches(QQuickItem *item, int number) : QObject(item), item(item), number(number)
        {
            QObject::connect(item, &QQuickItem::windowChanged, this, [this](QQuickWindow *next) { watch(next); });
            watch(item->window());
        }

    protected:
        bool eventFilter(QObject *, QEvent *event) override
        {
            if (passing)
                return false;
            switch (event->type()) {
            case QEvent::TouchCancel:
                hear({}, true);
                tell();
                return false;
            case QEvent::TouchBegin:
            case QEvent::TouchUpdate:
            case QEvent::TouchEnd:
                return touched(static_cast<QTouchEvent *>(event));
            default:
                return false;
            }
        }

    private:
        void watch(QQuickWindow *next)
        {
            if (window) {
                window->removeEventFilter(this);
                window->disconnect(this);
            }
            window = next;
            if (!window)
                return;
            window->installEventFilter(this);
            connect(window.data(), &QQuickWindow::afterAnimating, this, [this] { catchUp(); });
        }

        bool touched(QTouchEvent *event)
        {
            const bool closed = !item->isVisible() || !item->isEnabled();
            QVector<OfficeFinger> fingers;
            for (const QTouchEvent::TouchPoint &point : event->touchPoints()) {
                const QPointF at = item->mapFromScene(point.pos());
                const bool outside = closed || !item->contains(item->mapFromScene(point.startPos()));
                fingers << OfficeFinger{point.id(), at.x(), at.y(), point.state() == Qt::TouchPointReleased, outside};
            }
            const int answer = hear(fingers, false);
            if (answer == 0)
                return false;
            if (answer == 2)
                takeOver(event);
            event->accept();
            tell();
            return true;
        }

        void takeOver(QTouchEvent *event)
        {
            passing = true;
            QCoreApplication::sendEvent(window, event);
            QTouchEvent cancel(QEvent::TouchCancel, event->device(), event->modifiers());
            QCoreApplication::sendEvent(window, &cancel);
            if (QQuickItem *grabber = window->mouseGrabberItem())
                grabber->ungrabMouse();
            passing = false;
        }

        int hear(const QVector<OfficeFinger> &fingers, bool cancelled)
        {
            const OfficeFinger *first = fingers.constData();
            const int count = fingers.size();
            const int number = this->number;
            return rust!(OfficeFingers_hear [number: i32 as "int", first: *const Finger as "const OfficeFinger *",
                                             count: i32 as "int", cancelled: bool as "bool"] -> i32 as "int" {
                let heard = if first.is_null() || count <= 0 {
                    &[]
                } else {
                    // SAFETY: `first` and `count` are those of a QVector that outlives this call.
                    unsafe { std::slice::from_raw_parts(first, count.unsigned_abs() as usize) }
                };
                hear(number, heard, cancelled)
            });
        }

        void tell()
        {
            const int number = this->number;
            const bool behind = rust!(OfficeFingers_tell [number: i32 as "int"] -> bool as "bool" { tell(number) });
            if (behind)
                window->update();
        }

        void catchUp()
        {
            const int number = this->number;
            rust!(OfficeFingers_catch_up [number: i32 as "int"] { catch_up(number) });
        }

        QQuickItem *item;
        QPointer<QQuickWindow> window;
        int number;
        bool passing = false;
    };
}}

thread_local! {
    static WATCHING: RefCell<BTreeMap<i32, QPointer<Fingers>>> = const { RefCell::new(BTreeMap::new()) };
}

#[derive(QObject, Default)]
pub struct Fingers {
    base: qt_base_class!(trait QQuickItem),
    slack: qt_property!(f64),
    began: qt_signal!(px: f64, py: f64),
    moved: qt_signal!(by: f64, px: f64, py: f64),
    ended: qt_signal!(),
    led: qt_signal!(dx: f64, dy: f64),
    number: i32,
    pinch: Pinch,
    lead: Lead,
    heard: Option<Heard>,
    last_move: Option<(f64, f64, f64)>,
}

impl QQuickItem for Fingers {
    fn component_complete(&mut self) {
        self.number = desk::next_number();
        let (number, item) = (self.number, self.get_cpp_object());
        WATCHING.with(|watching| watching.borrow_mut().insert(number, QPointer::from(&*self)));
        // SAFETY: Qt completes a live item, and that item owns and deletes its `OfficeTouches`.
        unsafe {
            cpp!([item as "QQuickItem *", number as "int"] { new OfficeTouches(item, number); });
        }
    }
}

impl Drop for Fingers {
    fn drop(&mut self) {
        let gone = WATCHING.try_with(|watching| watching.borrow_mut().remove(&self.number));
        drop(gone);
    }
}

fn watching(number: i32) -> Option<QPointer<Fingers>> {
    WATCHING.with(|watching| watching.borrow().get(&number).cloned())
}

fn hear(number: i32, fingers: &[Finger], cancelled: bool) -> i32 {
    let item = watching(number);
    let Some(item) = item.as_ref().and_then(QPointer::as_pinned) else {
        return LEAVE;
    };
    let way = item.borrow_mut().lead.hear(fingers);
    if let Some((dx, dy)) = way {
        item.borrow().led(dx, dy);
    }
    let mut item = item.borrow_mut();
    let (before, slack) = (item.pinch.has_taken(), item.slack);
    let heard = if cancelled {
        item.pinch.cancel()
    } else {
        item.pinch.hear(fingers, slack)
    };
    item.heard = Some(heard);
    match heard {
        Heard::NotOurs => LEAVE,
        _ if before => SWALLOW,
        _ => TAKE_OVER,
    }
}

fn tell(number: i32) -> bool {
    let item = watching(number);
    let Some(item) = item.as_ref().and_then(QPointer::as_pinned) else {
        return false;
    };
    let heard = item.borrow_mut().heard.take();
    if let Some(Heard::Moved { by, x, y }) = heard {
        item.borrow_mut().last_move = Some((by, x, y));
        return true;
    }
    if !matches!(heard, Some(Heard::Began { .. } | Heard::Ended)) {
        return false;
    }
    catch_up(number);
    let item = item.borrow();
    if let Some(Heard::Began { x, y }) = heard {
        item.began(x, y);
    } else {
        item.ended();
    }
    false
}

fn catch_up(number: i32) {
    let item = watching(number);
    let Some(item) = item.as_ref().and_then(QPointer::as_pinned) else {
        return;
    };
    let last_move = item.borrow_mut().last_move.take();
    if let Some((by, x, y)) = last_move {
        item.borrow().moved(by, x, y);
    }
}
