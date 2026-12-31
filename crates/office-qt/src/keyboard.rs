// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code, clippy::mem_forget)]
use crate::document::{self, Document};
use cpp::cpp;
use office_core::typing::{Input, Written};
use office_engine::{Change, TextStep};
use qmetaobject::prelude::*;
use qmetaobject::QQuickItem;
use std::os::raw::c_void;

cpp! {{
    #include <QtGui/QGuiApplication>
    #include <QtGui/QInputMethod>
    #include <QtGui/QInputMethodEvent>
    #include <QtGui/QKeyEvent>
    #include <QtGui/QTransform>
    #include <QtQuick/QQuickItem>

    static void officeTellKeyboard(QQuickItem *item, Qt::InputMethodQueries queries)
    {
        if (!item || !item->hasActiveFocus())
            return;
        QGuiApplication::inputMethod()->setInputItemTransform(item->itemTransform(nullptr, nullptr));
        QGuiApplication::inputMethod()->update(queries);
    }

    static QVariant officeAnswer(QQuickItem *item, Qt::InputMethodQuery query)
    {
        switch (query) {
        case Qt::ImEnabled:
            return item->flags().testFlag(QQuickItem::ItemAcceptsInputMethod);
        case Qt::ImHints:
            return int(Qt::ImhMultiLine);
        case Qt::ImCursorRectangle:
            return item->boundingRect();
        case Qt::ImSurroundingText:
            return rust!(OfficeKeys_text [item: *mut c_void as "QObject *"] -> QString as "QString" {
                // SAFETY: `item` is the live KeyTarget that Qt asks.
                unsafe { KeyTarget::ask(item, |document| document.typing().text().into()) }
            });
        case Qt::ImCursorPosition:
            return rust!(OfficeKeys_caret [item: *mut c_void as "QObject *"] -> i32 as "int" {
                // SAFETY: `item` is the live KeyTarget that Qt asks.
                unsafe { KeyTarget::ask(item, |document| document.typing().caret()) }
            });
        case Qt::ImAnchorPosition:
            return rust!(OfficeKeys_anchor [item: *mut c_void as "QObject *"] -> i32 as "int" {
                // SAFETY: `item` is the live KeyTarget that Qt asks.
                unsafe { KeyTarget::ask(item, |document| document.typing().anchor()) }
            });
        case Qt::ImCurrentSelection:
            return rust!(OfficeKeys_selection [item: *mut c_void as "QObject *"] -> QString as "QString" {
                // SAFETY: `item` is the live KeyTarget that Qt asks.
                unsafe { KeyTarget::ask(item, Document::selectedText) }
            });
        default:
            return QVariant();
        }
    }

    static void officeAnswerAll(QQuickItem *item, QInputMethodQueryEvent *event)
    {
        for (uint bit = 0; bit < 32; ++bit) {
            const auto query = Qt::InputMethodQuery(int(uint(event->queries()) & (1u << bit)));
            if (query)
                event->setValue(query, officeAnswer(item, query));
        }
        event->accept();
    }

    static void officeWrite(QObject *item, QInputMethodEvent *event)
    {
        int caret = -1;
        for (const QInputMethodEvent::Attribute &attribute : event->attributes()) {
            if (attribute.type == QInputMethodEvent::Selection)
                caret = attribute.start;
        }
        const QString composed = event->preeditString();
        const QString finished = event->commitString();
        const int from = event->replacementStart();
        const int length = event->replacementLength();
        rust!(OfficeKeys_write [item: *mut c_void as "QObject *", composed: QString as "QString",
                                finished: QString as "QString", from: i32 as "int", length: i32 as "int",
                                caret: i32 as "int"] {
            for input in written(Written {
                composed: composed.to_string(),
                finished: finished.to_string(),
                from,
                length,
                caret: (caret >= 0).then_some(caret),
            }) {
                // SAFETY: `item` is the live KeyTarget that Qt sent this event to.
                unsafe { KeyTarget::give(item, input) };
            }
        });
        event->accept();
    }

    static bool officePress(QObject *item, QKeyEvent *event)
    {
        if (event->modifiers() & Qt::ControlModifier)
            return false;
        const bool back = event->key() == Qt::Key_Backspace;
        const bool enter = event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter;
        const QString text = event->text();
        const bool taken = rust!(OfficeKeys_press [item: *mut c_void as "QObject *", back: bool as "bool",
                                                   enter: bool as "bool", text: QString as "QString"]
                                                   -> bool as "bool" {
            pressed(back, enter, text.to_string()).is_some_and(|input| {
                // SAFETY: `item` is the live KeyTarget that Qt sent this event to.
                unsafe { KeyTarget::give(item, input) }
            })
        });
        if (taken)
            event->accept();
        return taken;
    }

    struct OfficeKeys : QObject {
        explicit OfficeKeys(QQuickItem *item) : QObject(item)
        {
            const auto moved = [item]() { officeTellKeyboard(item, Qt::ImCursorRectangle); };
            connect(item, &QQuickItem::xChanged, this, moved);
            connect(item, &QQuickItem::yChanged, this, moved);
            connect(item, &QQuickItem::widthChanged, this, moved);
            connect(item, &QQuickItem::heightChanged, this, moved);
            item->installEventFilter(this);
        }

        bool eventFilter(QObject *item, QEvent *event) override
        {
            switch (event->type()) {
            case QEvent::InputMethodQuery:
                officeAnswerAll(static_cast<QQuickItem *>(item), static_cast<QInputMethodQueryEvent *>(event));
                return true;
            case QEvent::InputMethod:
                officeWrite(item, static_cast<QInputMethodEvent *>(event));
                return true;
            case QEvent::KeyPress:
                return officePress(item, static_cast<QKeyEvent *>(event));
            default:
                return false;
            }
        }
    };
}}

#[derive(QObject, Default)]
pub struct KeyTarget {
    base: qt_base_class!(trait QQuickItem),
    document: qt_property!(i32),
    active: qt_property!(bool; WRITE setActive),
    typed: qt_signal!(),
    refresh: qt_method!(fn(&self)),
    filter: Filter,
}

struct Filter(*mut c_void);

impl Default for Filter {
    fn default() -> Self {
        Self(std::ptr::null_mut())
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        let filter = self.0;
        // SAFETY: only QML makes a `KeyTarget`, so its item is still there and has not deleted `filter`.
        unsafe {
            cpp!([filter as "OfficeKeys *"] { delete filter; });
        }
    }
}

impl KeyTarget {
    fn setActive(&mut self, active: bool) {
        self.active = active;
        let item = self.get_cpp_object();
        // SAFETY: only QML calls this, so `item` is live.
        unsafe {
            cpp!([item as "QQuickItem *", active as "bool"] {
                item->setFlag(QQuickItem::ItemAcceptsInputMethod, active);
                officeTellKeyboard(item, Qt::ImEnabled | Qt::ImHints | Qt::ImQueryInput);
            });
        }
    }

    fn refresh(&self) {
        let item = self.get_cpp_object();
        // SAFETY: only a live item is asked to refresh, by QML or by `give`.
        unsafe {
            cpp!([item as "QQuickItem *"] { officeTellKeyboard(item, Qt::ImQueryInput); });
        }
    }

    unsafe fn ask<T: Default>(item: *mut c_void, question: impl FnOnce(&Document) -> T) -> T {
        // SAFETY: the caller promises that `item` is a live `KeyTarget`.
        unsafe {
            let target = Self::get_from_cpp(item);
            document::with(target.borrow().document, question).unwrap_or_default()
        }
    }

    unsafe fn give(item: *mut c_void, input: Input<Change>) -> bool {
        // SAFETY: the caller promises that `item` is a live `KeyTarget`.
        unsafe {
            let target = Self::get_from_cpp(item);
            let target = target.borrow();
            let taken = document::with(target.document, |document| document.write(input)).unwrap_or(false);
            if taken {
                target.refresh();
                target.typed();
            }
            taken
        }
    }
}

impl QQuickItem for KeyTarget {
    fn class_begin(&mut self) {
        let item = self.get_cpp_object();
        // SAFETY: Qt begins a live item, and `item` is it.
        self.filter = Filter(unsafe {
            cpp!([item as "QQuickItem *"] -> *mut c_void as "OfficeKeys *" { return new OfficeKeys(item); })
        });
    }
}

fn written(written: Written) -> Vec<Input<Change>> {
    let is_pasted =
        written.finished.contains(['\n', '\r']) && written.composed.is_empty() && written.length == 0;
    if is_pasted {
        let paste = TextStep::Paste(written.finished);
        vec![
            Input::Written(Written::default()),
            Input::Command(Change::Text(paste)),
        ]
    } else {
        vec![Input::Written(written)]
    }
}

fn pressed(back: bool, enter: bool, text: String) -> Option<Input<Change>> {
    match text.chars().next() {
        _ if back => Some(Input::Backspace),
        _ if enter => Some(Input::Enter),
        Some(first) if !first.is_control() => Some(Input::Typed(text)),
        _ => None,
    }
}
