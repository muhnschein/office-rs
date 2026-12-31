// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]
use cpp::cpp;
use office_core::layers::Shown;
use office_core::tiles::{Area, Tile};
use qttypes::QRectF;
use std::os::raw::c_void;

cpp! {{
    #include <QtCore/QHash>
    #include <QtCore/QPair>
    #include <QtCore/QSet>
    #include <QtGui/QImage>
    #include <QtQuick/QQuickItem>
    #include <QtQuick/QQuickWindow>
    #include <QtQuick/QSGNode>
    #include <QtQuick/QSGSimpleTextureNode>
    #include <QtQuick/QSGTexture>

    typedef QPair<quint64, quint64> OfficeTile;

    struct OfficePaper : QSGNode {
        QHash<OfficeTile, QSGTexture *> tiles;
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

fn key(layer: u32, tile: Tile) -> [u64; 2] {
    [layer.into(), u64::from(tile.row) << 32 | u64::from(tile.column)]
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
    pub unsafe fn on(node: *mut c_void) -> Self {
        // SAFETY: the caller promises a node of the right kind, and null gets a new one.
        let node = cpp!(unsafe [node as "QSGNode *"] -> *mut c_void as "QSGNode *" {
            return node ? node : new OfficePaper;
        });
        Self { node }
    }

    pub fn into_raw(self) -> *mut c_void {
        self.node
    }

    pub fn put(&mut self, item: *mut c_void, at: (u32, Tile), size: (u32, u32), pixels: &[u32]) {
        let fits = u64::try_from(pixels.len()) == Ok(u64::from(size.0).saturating_mul(size.1.into()));
        let (width, height) = if fits { size } else { (0, 0) };
        let (node, [layer, tile]) = (self.node, key(at.0, at.1));
        let pixels = pixels.as_ptr();
        // SAFETY: `on` vouches for `node`, `item` is that of its view, and Qt copies the pixels counted above.
        unsafe {
            cpp!([node as "OfficePaper *", item as "QQuickItem *", layer as "quint64", tile as "quint64",
                  width as "int", height as "int", pixels as "const uchar *"] {
                if (!item || !item->window())
                    return;
                const OfficeTile key(layer, tile);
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

    pub fn keep(&mut self, tiles: &[(u32, Tile)]) {
        let keys: Vec<[u64; 2]> = tiles.iter().map(|(layer, tile)| key(*layer, *tile)).collect();
        let (node, keys, count) = (self.node, keys.as_ptr(), keys.len());
        // SAFETY: `on` vouches for `node`, and `keys` holds `count` pairs until the call ends.
        unsafe {
            cpp!([node as "OfficePaper *", keys as "const quint64 *", count as "size_t"] {
                QSet<OfficeTile> kept;
                for (size_t i = 0; i < count; ++i)
                    kept.insert(OfficeTile(keys[2 * i], keys[2 * i + 1]));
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

    pub fn show(&mut self, pieces: &[Shown]) {
        let mut shown: i32 = 0;
        for piece in pieces {
            shown = shown.saturating_add(self.place(shown, piece));
        }
        let node = self.node;
        // SAFETY: `on` vouches for `node`, which owns its children and the replaced textures.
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

    fn place(&mut self, at: i32, shown: &Shown) -> i32 {
        let (node, [layer, tile]) = (self.node, key(shown.layer, shown.piece.tile));
        let (source, target) = (rect(&shown.piece.source), rect(&shown.piece.target));
        let stretched = shown.stretched;
        // SAFETY: `on` vouches for `node`, whose children are all made here.
        unsafe {
            cpp!([node as "OfficePaper *", at as "int", layer as "quint64", tile as "quint64",
                  source as "QRectF", target as "QRectF", stretched as "bool"] -> i32 as "int" {
                QSGTexture *texture = node->tiles.value(OfficeTile(layer, tile));
                if (!texture)
                    return 0;
                auto piece = static_cast<QSGSimpleTextureNode *>(node->childAtIndex(at));
                if (!piece)
                    piece = new QSGSimpleTextureNode;
                if (piece->texture() != texture) {
                    piece->setTexture(texture);
                    piece->markDirty(QSGNode::DirtyGeometry);
                }
                piece->setFiltering(stretched ? QSGTexture::Linear : QSGTexture::Nearest);
                piece->setSourceRect(source);
                piece->setRect(target);
                if (!piece->parent())
                    node->appendChildNode(piece);
                return 1;
            })
        }
    }
}
