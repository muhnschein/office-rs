// SPDX-License-Identifier: LGPL-2.1-or-later
use cpp::cpp;
use office_core::tiles::{Area, Tile};
use qttypes::QRectF;
use std::os::raw::c_void;

cpp! {{
    #include <QtCore/QHash>
    #include <QtCore/QSet>
    #include <QtGui/QImage>
    #include <QtQuick/QQuickItem>
    #include <QtQuick/QQuickWindow>
    #include <QtQuick/QSGNode>
    #include <QtQuick/QSGSimpleTextureNode>
    #include <QtQuick/QSGTexture>

    struct OfficePaper : QSGNode {
        QHash<quint64, QSGTexture *> tiles;
        QList<QSGTexture *> replaced;

        ~OfficePaper() override
        {
            qDeleteAll(tiles);
            qDeleteAll(replaced);
        }
    };
}}

pub struct Paper {
    node: *mut c_void,
}

fn key(tile: Tile) -> u64 {
    u64::from(tile.row) << 32 | u64::from(tile.column)
}

fn rect(area: &Area) -> QRectF {
    QRectF {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    }
}

impl Paper {
    /// # Safety
    /// `node` must be null or a node that `Paper` made for the same item.
    pub unsafe fn on(node: *mut c_void) -> Paper {
        let node = cpp!([node as "QSGNode *"] -> *mut c_void as "QSGNode *" {
            return node ? node : new OfficePaper;
        });
        Paper { node }
    }

    pub fn into_raw(self) -> *mut c_void {
        self.node
    }

    pub fn put(&mut self, item: *mut c_void, tile: Tile, size: (u32, u32), pixels: &[u32]) {
        let fits = pixels.len() == size.0 as usize * size.1 as usize;
        let (width, height) = if fits { size } else { (0, 0) };
        let (node, key) = (self.node, key(tile));
        let pixels = pixels.as_ptr();
        unsafe {
            cpp!([node as "OfficePaper *", item as "QQuickItem *", key as "quint64",
                  width as "int", height as "int", pixels as "const uchar *"] {
                if (!item || !item->window())
                    return;
                QSGTexture *texture = nullptr;
                if (width > 0 && height > 0) {
                    const QImage image = QImage(pixels, width, height, width * 4, QImage::Format_RGB32).copy();
                    texture = item->window()->createTextureFromImage(image, QQuickWindow::TextureIsOpaque);
                }
                if (QSGTexture *old = node->tiles.value(key))
                    node->replaced << old;
                if (texture)
                    node->tiles.insert(key, texture);
                else
                    node->tiles.remove(key);
            });
        }
    }

    pub fn keep(&mut self, tiles: &[Tile]) {
        let keys: Vec<u64> = tiles.iter().map(|tile| key(*tile)).collect();
        let (node, keys, count) = (self.node, keys.as_ptr(), keys.len());
        unsafe {
            cpp!([node as "OfficePaper *", keys as "const quint64 *", count as "size_t"] {
                QSet<quint64> kept;
                for (size_t i = 0; i < count; ++i)
                    kept.insert(keys[i]);
                for (auto tile = node->tiles.begin(); tile != node->tiles.end();) {
                    if (kept.contains(tile.key())) {
                        ++tile;
                    } else {
                        node->replaced << tile.value();
                        tile = node->tiles.erase(tile);
                    }
                }
            });
        }
    }

    pub fn show(&mut self, pieces: &[(Tile, Area, Area)]) {
        let mut shown = 0;
        for (tile, source, target) in pieces {
            shown += self.place(shown, key(*tile), rect(source), rect(target));
        }
        let node = self.node;
        unsafe {
            cpp!([node as "OfficePaper *", shown as "int"] {
                while (node->childCount() > shown) {
                    QSGNode *last = node->lastChild();
                    node->removeChildNode(last);
                    delete last;
                }
                qDeleteAll(node->replaced);
                node->replaced.clear();
            });
        }
    }

    fn place(&mut self, at: i32, key: u64, source: QRectF, target: QRectF) -> i32 {
        let node = self.node;
        unsafe {
            cpp!([node as "OfficePaper *", at as "int", key as "quint64",
                  source as "QRectF", target as "QRectF"] -> i32 as "int" {
                QSGTexture *texture = node->tiles.value(key);
                if (!texture)
                    return 0;
                auto piece = static_cast<QSGSimpleTextureNode *>(node->childAtIndex(at));
                if (!piece)
                    piece = new QSGSimpleTextureNode;
                if (piece->texture() != texture) {
                    piece->setTexture(texture);
                    piece->markDirty(QSGNode::DirtyGeometry);
                }
                piece->setSourceRect(source);
                piece->setRect(target);
                if (!piece->parent())
                    node->appendChildNode(piece);
                return 1;
            })
        }
    }
}
