// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(missing_debug_implementations, non_snake_case, unsafe_code)]
#![allow(clippy::needless_pass_by_value, clippy::unused_self)]

use cpp::cpp;
use qmetaobject::prelude::*;
use qmetaobject::qml_register_type;
use qttypes::QVariantMap;

cpp! {{
    #include <QtGui/QGuiApplication>
    #include <QtGui/QInputMethodEvent>
    #include <QtGui/QKeyEvent>
    #include <QtGui/QWindow>
}}

#[derive(QObject, Default)]
pub struct Keyboard {
    base: qt_base_class!(trait QObject),
    write: qt_method!(fn(&self, composed: QString, finished: QString)),
    replace: qt_method!(fn(&self, from: i32, length: i32, composed: QString, finished: QString)),
    moveCaret: qt_method!(fn(&self, to: i32)),
    press: qt_method!(fn(&self, key: i32, modifiers: i32, text: QString) -> bool),
    ask: qt_method!(fn(&self) -> QVariantMap),
}

impl Keyboard {
    fn write(&self, composed: QString, finished: QString) {
        self.replace(0, 0, composed, finished);
    }

    fn replace(&self, from: i32, length: i32, composed: QString, finished: QString) {
        // SAFETY: QML calls this on Qt's main thread, and the tests call it only while an item has the focus.
        unsafe {
            cpp!([from as "int", length as "int", composed as "QString", finished as "QString"] {
                QInputMethodEvent event(composed, QList<QInputMethodEvent::Attribute>());
                event.setCommitString(finished, from, length);
                QCoreApplication::sendEvent(QGuiApplication::focusObject(), &event);
            });
        }
    }

    fn moveCaret(&self, to: i32) {
        // SAFETY: QML calls this on Qt's main thread, and the tests call it only while an item has the focus.
        unsafe {
            cpp!([to as "int"] {
                const QInputMethodEvent::Attribute caret(QInputMethodEvent::Selection, to, 0, QVariant());
                QInputMethodEvent event(QString(), QList<QInputMethodEvent::Attribute>() << caret);
                QCoreApplication::sendEvent(QGuiApplication::focusObject(), &event);
            });
        }
    }

    fn press(&self, key: i32, modifiers: i32, text: QString) -> bool {
        // SAFETY: QML calls this on Qt's main thread, and the tests call it only while an item has the focus.
        unsafe {
            cpp!([key as "int", modifiers as "int", text as "QString"] -> bool as "bool" {
                QKeyEvent event(QEvent::KeyPress, key, Qt::KeyboardModifiers(modifiers), text);
                QCoreApplication::sendEvent(QGuiApplication::focusWindow(), &event);
                return event.isAccepted();
            })
        }
    }

    fn ask(&self) -> QVariantMap {
        // SAFETY: QML calls this on Qt's main thread, and the tests call it only while an item has the focus.
        unsafe {
            cpp!([] -> QVariantMap as "QVariantMap" {
                QInputMethodQueryEvent event(Qt::ImQueryAll);
                QCoreApplication::sendEvent(QGuiApplication::focusObject(), &event);
                QVariantMap answers;
                answers["enabled"] = event.value(Qt::ImEnabled);
                answers["text"] = event.value(Qt::ImSurroundingText);
                answers["caret"] = event.value(Qt::ImCursorPosition);
                answers["anchor"] = event.value(Qt::ImAnchorPosition);
                answers["selection"] = event.value(Qt::ImCurrentSelection);
                answers["hints"] = event.value(Qt::ImHints);
                answers["place"] = event.value(Qt::ImCursorRectangle);
                return answers;
            })
        }
    }
}

pub fn register_keyboard() {
    qml_register_type::<Keyboard>(c"OfficeTest", 1, 0, c"Keyboard");
}
