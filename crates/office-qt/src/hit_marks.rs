// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]
use crate::desk;
use crate::document::{index, maps};
use cpp::cpp;
use office_core::numbers::single;
use office_core::tiles::{Area, Gap};
use qmetaobject::prelude::*;
use qmetaobject::scenegraph::{ContainerNode, SGNode};
use qmetaobject::QQuickItem;
use qttypes::{QColor, QVariantList};
use std::os::raw::c_void;

cpp! {{
    #include <QtGui/QColor>
    #include <QtQuick/QQuickItem>
    #include <QtQuick/QSGFlatColorMaterial>
    #include <QtQuick/QSGGeometryNode>
}}

#[derive(QObject, Default)]
pub struct HitMarks {
    base: qt_base_class!(trait QQuickItem),
    finder: qt_property!(i32; WRITE setFinder),
    changes: qt_property!(i32; WRITE setChanges),
    page: qt_property!(i32; WRITE setPage),
    within: qt_property!(QRectF; WRITE setWithin),
    zoom: qt_property!(f64; WRITE setZoom),
    gapAt: qt_property!(f64; WRITE setGapAt),
    gapHeight: qt_property!(f64; WRITE setGapHeight),
    color: qt_property!(QColor; WRITE setColor),
    places: qt_method!(fn(&self) -> QVariantList),
}

impl HitMarks {
    fn setFinder(&mut self, finder: i32) {
        self.finder = finder;
        self.redraw();
    }

    fn setChanges(&mut self, changes: i32) {
        self.changes = changes;
        self.redraw();
    }

    fn setPage(&mut self, page: i32) {
        self.page = page;
        self.redraw();
    }

    fn setWithin(&mut self, within: QRectF) {
        self.within = within;
        self.redraw();
    }

    fn setZoom(&mut self, zoom: f64) {
        self.zoom = zoom;
        self.redraw();
    }

    fn setGapAt(&mut self, at: f64) {
        self.gapAt = at;
        self.redraw();
    }

    fn setGapHeight(&mut self, height: f64) {
        self.gapHeight = height;
        self.redraw();
    }

    fn setColor(&mut self, color: QColor) {
        self.color = color;
        self.redraw();
    }

    fn redraw(&self) {
        <dyn QQuickItem>::update(self);
    }

    fn places(&self) -> QVariantList {
        maps(&self.areas())
    }

    fn areas(&self) -> Vec<Area> {
        let Some((found, place)) = desk::found(self.finder) else {
            return Vec::new();
        };
        let QRectF { x, y, width, height } = self.within;
        let gap = Gap {
            at: self.gapAt,
            height: self.gapHeight,
        };
        let within = Area::new(x, y, width, height);
        let areas = found.areas(index(self.page), &within, place).into_iter();
        areas
            .map(|area| area.scaled(self.zoom))
            .map(|area| area.moved(0.0, if area.y < gap.at { 0.0 } else { gap.height }))
            .collect()
    }
}

fn corners(areas: &[Area]) -> Vec<f32> {
    let corner = |x: f64, y: f64| [single(x), single(y)];
    let halves = |area: &Area| {
        let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
        [
            corner(left, top),
            corner(right, top),
            corner(left, bottom),
            corner(right, top),
            corner(right, bottom),
            corner(left, bottom),
        ]
    };
    areas.iter().flat_map(halves).flatten().collect()
}

impl QQuickItem for HitMarks {
    fn component_complete(&mut self) {
        let item = self.get_cpp_object();
        // SAFETY: Qt completes a live item, and `item` is it.
        unsafe {
            cpp!([item as "QQuickItem *"] { item->setFlag(QQuickItem::ItemHasContents); });
        }
        self.redraw();
    }

    fn update_paint_node(&mut self, node: SGNode<ContainerNode>) -> SGNode<ContainerNode> {
        let node = node.into_raw();
        let corners = corners(&self.areas());
        let (from, count, color) = (corners.as_ptr(), corners.len() / 2, self.color);
        // SAFETY: `node` is null or was made here, and `from` holds `count` pairs until the call ends.
        unsafe {
            let node = cpp!([node as "QSGGeometryNode *", from as "const float *", count as "size_t",
                             color as "QColor"] -> *mut c_void as "QSGNode *" {
                QSGGeometryNode *marks = node;
                if (!marks) {
                    marks = new QSGGeometryNode;
                    auto shape = new QSGGeometry(QSGGeometry::defaultAttributes_Point2D(), 0);
                    shape->setDrawingMode(GL_TRIANGLES);
                    marks->setGeometry(shape);
                    marks->setMaterial(new QSGFlatColorMaterial);
                    marks->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
                }
                marks->geometry()->allocate(int(count));
                if (count > 0)
                    memcpy(marks->geometry()->vertexData(), from, count * 2 * sizeof(float));
                static_cast<QSGFlatColorMaterial *>(marks->material())->setColor(color);
                marks->markDirty(QSGNode::DirtyGeometry | QSGNode::DirtyMaterial);
                return marks;
            });
            SGNode::from_raw(node)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_engine::{Found, Hit};
    use std::sync::Arc;

    fn hit(page: usize, y: f64) -> Hit {
        Hit {
            page,
            areas: vec![Area::new(10.0, y, 30.0, 5.0)],
            in_note: None,
        }
    }

    #[test]
    fn marks_lie_on_the_other_hits_in_sight_and_below_an_open_gap() {
        let finder = desk::next_number();
        let hits = vec![
            hit(0, 0.0),
            hit(0, 20.0),
            hit(0, 40.0),
            hit(1, 20.0),
            hit(0, 900.0),
        ];
        let found = Found {
            hits,
            ..Found::default()
        };
        desk::publish_found(finder, (Arc::new(found), 0));
        let marks = HitMarks {
            finder,
            within: QRectF {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
            zoom: 2.0,
            gapAt: 60.0,
            gapHeight: 7.0,
            ..HitMarks::default()
        };
        let areas = marks.areas();
        assert_eq!(
            areas,
            [
                Area::new(20.0, 40.0, 60.0, 10.0),
                Area::new(20.0, 87.0, 60.0, 10.0)
            ]
        );
        desk::withdraw_found(finder);
        assert_eq!(marks.areas().len(), 0);
    }

    #[test]
    fn a_mark_is_drawn_as_two_halves_that_fill_it() {
        let drawn = corners(&[Area::new(1.0, 2.0, 3.0, 4.0), Area::new(5.0, 6.0, 1.0, 1.0)]);
        let first = [1.0, 2.0, 4.0, 2.0, 1.0, 6.0, 4.0, 2.0, 4.0, 6.0, 1.0, 6.0];
        assert_eq!((drawn.len(), &drawn[..12]), (24, &first[..]));
    }
}
