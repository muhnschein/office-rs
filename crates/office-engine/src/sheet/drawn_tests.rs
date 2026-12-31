// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use crate::resave;
use craft_opc::zip_entries;
use gridcraft_engine::io::{open_bytes, save_bytes};

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const EMU: i64 = 9525;
const WHITE: [u8; 4] = [255; 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 128, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const NO_LINE: &str = "<a:ln><a:noFill/></a:ln>";

type Box = (i64, i64, i64, i64);

fn fill(colour: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill>"#)
}

fn line(width: i64, more: &str) -> String {
    format!(r#"<a:ln w="{}">{}{more}</a:ln>"#, width * EMU, fill("000000"))
}

fn frame((x, y, width, height): Box, turn: &str, child: &str) -> String {
    let [x, y, width, height] = [x, y, width, height].map(|side| side * EMU);
    format!(r#"<a:xfrm {turn}><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/>{child}</a:xfrm>"#)
}

fn preset(name: &str) -> String {
    format!(r#"<a:prstGeom prst="{name}"><a:avLst/></a:prstGeom>"#)
}

fn shape(place: Box, turn: &str, look: &str, rest: &str) -> String {
    let frame = frame(place, turn, "");
    format!(
        r#"<xdr:sp><xdr:nvSpPr><xdr:cNvPr id="2" name="s"/><xdr:cNvSpPr/></xdr:nvSpPr><xdr:spPr>{frame}{look}</xdr:spPr>{rest}</xdr:sp>"#
    )
}

fn plain(name: &str, place: Box, colour: &str) -> String {
    shape(
        place,
        "",
        &format!("{}{}{NO_LINE}", preset(name), fill(colour)),
        "",
    )
}

fn connector(name: &str, place: Box, turn: &str, line: &str) -> String {
    let look = format!("{}{line}", preset(name));
    let frame = frame(place, turn, "");
    format!(
        r#"<xdr:cxnSp><xdr:nvCxnSpPr><xdr:cNvPr id="3" name="c"/><xdr:cNvCxnSpPr/></xdr:nvCxnSpPr><xdr:spPr>{frame}{look}</xdr:spPr></xdr:cxnSp>"#
    )
}

fn picture(place: Box, turn: &str, crop: &str) -> String {
    let look = format!("{}{}", frame(place, turn, ""), preset("rect"));
    format!(
        r#"<xdr:pic><xdr:nvPicPr><xdr:cNvPr id="4" name="p"/><xdr:cNvPicPr/></xdr:nvPicPr><xdr:blipFill><a:blip r:embed="rId1"/>{crop}<a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr>{look}</xdr:spPr></xdr:pic>"#
    )
}

fn group(place: Box, inside: Box, turn: &str, members: &str) -> String {
    let [x, y, width, height] = [inside.0, inside.1, inside.2, inside.3].map(|side| side * EMU);
    let child = format!(r#"<a:chOff x="{x}" y="{y}"/><a:chExt cx="{width}" cy="{height}"/>"#);
    let frame = frame(place, turn, &child);
    format!(
        r#"<xdr:grpSp><xdr:nvGrpSpPr><xdr:cNvPr id="5" name="g"/><xdr:cNvGrpSpPr/></xdr:nvGrpSpPr><xdr:grpSpPr>{frame}</xdr:grpSpPr>{members}</xdr:grpSp>"#
    )
}

fn placed(place: Box, object: &str) -> String {
    let mark = |name: &str, x: i64, y: i64| {
        let (column, row) = (x / 64, y / 20);
        let (dx, dy) = (x % 64 * EMU, y % 20 * EMU);
        format!("<xdr:{name}><xdr:col>{column}</xdr:col><xdr:colOff>{dx}</xdr:colOff><xdr:row>{row}</xdr:row><xdr:rowOff>{dy}</xdr:rowOff></xdr:{name}>")
    };
    let from = mark("from", place.0, place.1);
    let to = mark("to", place.0 + place.2, place.1 + place.3);
    format!("<xdr:twoCellAnchor>{from}{to}{object}<xdr:clientData/></xdr:twoCellAnchor>")
}

fn red_then_blue() -> Vec<u8> {
    let mut picture = b"BM".to_vec();
    for number in [62_u32, 0, 54, 40, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0] {
        picture.extend(number.to_le_bytes());
    }
    picture.extend([0, 0, 255, 255, 0, 0, 0, 0]);
    picture
}

fn theme() -> String {
    let colour = |name: &str, value: &str| format!(r#"<a:{name}><a:srgbClr val="{value}"/></a:{name}>"#);
    let mut colours = colour("dk1", "000000") + &colour("lt1", "FFFFFF");
    colours += &(colour("dk2", "202020") + &colour("lt2", "EEEEEE"));
    for (number, value) in ["FF0000", "0000FF", "008000", "888888", "888888", "888888"]
        .iter()
        .enumerate()
    {
        colours += &colour(&format!("accent{}", number + 1), value);
    }
    colours += &(colour("hlink", "0000FF") + &colour("folHlink", "800080"));
    let own = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let lines: String = [1, 8, 12]
        .map(|width| format!(r#"<a:ln w="{}">{own}</a:ln>"#, width * EMU))
        .concat();
    let fonts = r#"<a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="t"><a:themeElements><a:clrScheme name="t">{colours}</a:clrScheme><a:fontScheme name="t"><a:majorFont>{fonts}</a:majorFont><a:minorFont>{fonts}</a:minorFont></a:fontScheme><a:fmtScheme name="t"><a:fillStyleLst>{own}{own}{own}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{own}{own}{own}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

fn links(links: &[(&str, &str, &str)]) -> Vec<u8> {
    let one = |(id, kind, target): &(&str, &str, &str)| {
        format!(r#"<Relationship Id="{id}" Type="{RELATIONSHIPS}/{kind}" Target="/{target}"/>"#)
    };
    let all: String = links.iter().map(one).collect();
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{all}</Relationships>"#
    )
    .into()
}

fn file(objects: &str) -> Vec<u8> {
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let kind = "application/vnd.openxmlformats-officedocument";
    let parts: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="bmp" ContentType="image/bmp"/><Override PartName="/xl/workbook.xml" ContentType="{kind}.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/sheet1.xml" ContentType="{kind}.spreadsheetml.worksheet+xml"/></Types>"#).into()),
        ("_rels/.rels", links(&[("rId1", "officeDocument", "xl/workbook.xml")])),
        ("xl/workbook.xml", format!(r#"<workbook xmlns="{main}" xmlns:r="{RELATIONSHIPS}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/></sheets></workbook>"#).into()),
        ("xl/_rels/workbook.xml.rels", links(&[("rId1", "worksheet", "xl/sheet1.xml"), ("rId2", "theme", "xl/theme.xml")])),
        ("xl/theme.xml", theme().into()),
        ("xl/sheet1.xml", format!(r#"<worksheet xmlns="{main}" xmlns:r="{RELATIONSHIPS}"><sheetViews><sheetView showGridLines="0" workbookViewId="0"/></sheetViews><sheetData/><drawing r:id="rId1"/></worksheet>"#).into()),
        ("xl/_rels/sheet1.xml.rels", links(&[("rId1", "drawing", "xl/drawing1.xml")])),
        ("xl/drawing1.xml", format!(r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{RELATIONSHIPS}">{objects}</xdr:wsDr>"#).into()),
        ("xl/_rels/drawing1.xml.rels", links(&[("rId1", "image", "xl/media/image1.bmp"), ("rId2", "image", "xl/media/lost.bmp")])),
        ("xl/media/image1.bmp", red_then_blue()),
    ];
    let parts: Vec<(String, Vec<u8>)> = parts
        .into_iter()
        .map(|(name, bytes)| (name.to_owned(), bytes))
        .collect();
    zip_entries(&parts).unwrap()
}

fn read(objects: &str) -> Workbook {
    open_bytes("a.xlsx", &file(objects)).unwrap().0
}

fn view(objects: &str) -> BookView {
    BookView::new(Arc::new(read(objects)), 1024)
}

fn whole(view: &BookView) -> Raster {
    view.paint(0, 1.0, &Area::new(0.0, 0.0, 700.0, 700.0))
}

fn draw(objects: &str) -> Raster {
    whole(&view(objects))
}

fn seen<const N: usize>(raster: &Raster, points: [(u32, u32); N]) -> [[u8; 4]; N] {
    points.map(|(x, y)| raster.pixel(x, y).unwrap())
}

fn painted(raster: &Raster, within: Box) -> usize {
    let (columns, rows) = (within.0..within.0 + within.2, within.1..within.1 + within.3);
    let coordinate = |place: i64| u32::try_from(place).unwrap();
    let points = rows.flat_map(|y| columns.clone().map(move |x| (coordinate(x), coordinate(y))));
    points
        .filter(|(x, y)| raster.pixel(*x, *y) != Some(WHITE))
        .count()
}

#[test]
fn a_shape_without_colours_of_its_own_takes_them_from_the_theme() {
    let style = |fill: &str| {
        format!(
            r#"<xdr:style><a:lnRef idx="2"><a:schemeClr val="accent2"><a:shade val="50000"/></a:schemeClr></a:lnRef><a:fillRef idx="1">{fill}</a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="accent3"/></a:fontRef></xdr:style>"#
        )
    };
    let words = "<xdr:txBody><a:bodyPr/><a:p><a:r><a:t>MMMM</a:t></a:r></a:p></xdr:txBody>";
    let place = (50, 50, 200, 100);
    let rest = style(r#"<a:schemeClr val="accent1"/>"#) + words;
    let raster = draw(&placed(place, &shape(place, "", &preset("rect"), &rest)));
    let [middle, edge] = seen(&raster, [(150, 120), (50, 100)]);
    assert_eq!(middle, RED);
    assert!(
        edge[0] == 0 && edge[1] == 0 && (100..230).contains(&edge[2]),
        "{edge:?}"
    );
    assert!(raster.rgba.as_chunks::<4>().0.contains(&GREEN));
}

#[test]
fn changes_to_a_theme_colour_are_followed() {
    let look = |change: &str| {
        let colour = format!(r#"<a:schemeClr val="accent1">{change}</a:schemeClr>"#);
        format!("{}<a:solidFill>{colour}</a:solidFill>{NO_LINE}", preset("rect"))
    };
    let changed = |change: &str| {
        let place = (50, 50, 100, 100);
        let raster = draw(&placed(place, &shape(place, "", &look(change), "")));
        raster.pixel(100, 100).unwrap()
    };
    let close = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    let paler = changed(r#"<a:lumMod val="40000"/><a:lumOff val="60000"/>"#);
    assert!(close(paler, [255, 153, 153, 255]), "{paler:?}");
    let darker = changed(r#"<a:lumMod val="50000"/>"#);
    assert!(close(darker, [128, 0, 0, 255]), "{darker:?}");
    let clear = changed(r#"<a:alpha val="40000"/>"#);
    assert!(close(clear, [255, 153, 153, 255]), "{clear:?}");
    let tinted = changed(r#"<a:tint val="40000"/>"#);
    assert!(tinted[0] == 255 && tinted[1] > 100, "{tinted:?}");
}

#[test]
fn members_of_a_group_are_drawn_where_the_group_puts_them() {
    let inside = (1000, 1000, 100, 100);
    let turned = group(
        (1050, 1000, 50, 100),
        (0, 0, 50, 100),
        r#"rot="10800000""#,
        &(plain("rect", (0, 0, 50, 50), "0000FF") + &plain("rect", (0, 50, 50, 50), "008000")),
    );
    let members = plain("rect", (1000, 1000, 50, 50), "FF0000") + &turned;
    let place = (100, 100, 400, 200);
    let points = [(200, 150), (200, 250), (400, 150), (400, 250), (520, 150)];
    let upright = draw(&placed(place, &group(place, inside, "", &members)));
    assert_eq!(seen(&upright, points), [RED, WHITE, GREEN, BLUE, WHITE]);
    let flipped = draw(&placed(place, &group(place, inside, r#"flipH="1""#, &members)));
    assert_eq!(seen(&flipped, points), [GREEN, BLUE, RED, WHITE, WHITE]);
}

#[test]
fn a_group_makes_room_on_the_page_and_moves_with_its_rows() {
    let place = (3000, 100, 200, 100);
    let object = placed(place, &group(place, place, "", &plain("rect", place, "FF0000")));
    let mut book = read(&object);
    let colour = |view: &BookView, y: f64| view.paint(0, 1.0, &Area::new(3100.0, y, 1.0, 1.0)).pixel(0, 0);
    let view = BookView::new(Arc::new(book.clone()), 1024);
    assert!(view.page_size(0).0 >= 3200.0);
    assert_eq!(
        (colour(&view, 150.0), colour(&view, 550.0)),
        (Some(RED), Some(WHITE))
    );
    for anchor in book.sheet_mut(0).unwrap().object_anchors_mut() {
        anchor.cell.row += 20;
    }
    let moved = BookView::new(Arc::new(book), 1024);
    assert_eq!(
        (colour(&moved, 150.0), colour(&moved, 550.0)),
        (Some(WHITE), Some(RED))
    );
}

#[test]
fn preset_and_free_shapes_have_their_own_outline() {
    let place = (100, 100, 200, 200);
    let corner = (105, 105);
    let middle = (200, 200);
    for name in ["star5", "diamond", "heart", "flowChartDecision", "hexagon", "sun"] {
        let raster = draw(&placed(place, &plain(name, place, "FF0000")));
        assert_eq!(seen(&raster, [corner, middle]), [WHITE, RED], "{name}");
    }
    let chevron = draw(&placed(place, &plain("chevron", place, "FF0000")));
    assert_eq!(seen(&chevron, [(120, 105), (110, 200)]), [RED, WHITE]);
    let callout = draw(&placed(place, &plain("wedgeRectCallout", place, "FF0000")));
    assert_eq!(seen(&callout, [corner, (158, 310)]), [RED, RED]);
    let half = r#"<a:custGeom><a:pathLst><a:path w="10" h="10"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="10" y="10"/></a:lnTo><a:lnTo><a:pt x="0" y="10"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;
    let look = format!("{half}{}{NO_LINE}", fill("FF0000"));
    let free = draw(&placed(place, &shape(place, "", &look, "")));
    assert_eq!(seen(&free, [(280, 120), (120, 280)]), [WHITE, RED]);
}

#[test]
fn connectors_have_heads_bends_flips_and_dashes() {
    let place = (100, 100, 200, 100);
    let head = r#"<a:tailEnd type="triangle" w="lg" len="lg"/>"#;
    let one = |name: &str, turn: &str, more: &str| {
        draw(&placed(place, &connector(name, place, turn, &line(4, more))))
    };
    let bent = one("bentConnector3", "", head);
    let points = [(150, 100), (200, 150), (250, 200), (150, 200)];
    assert_eq!(seen(&bent, points), [BLACK, BLACK, BLACK, WHITE]);
    let thickness = |raster: &Raster, x: i64, y: i64| painted(raster, (x, y - 40, 1, 80));
    assert!(thickness(&bent, 288, 200) > 2 * thickness(&bent, 250, 200));
    let flipped = one("bentConnector3", r#"flipV="1""#, "");
    assert_eq!(seen(&flipped, points), [WHITE, BLACK, WHITE, BLACK]);
    let dashed = one("bentConnector3", "", r#"<a:prstDash val="dash"/>"#);
    let along = |raster: &Raster| painted(raster, (110, 100, 80, 1));
    assert_eq!(along(&bent), 80);
    assert!((30..75).contains(&along(&dashed)), "{}", along(&dashed));
}

#[test]
fn pictures_are_turned_flipped_and_cut() {
    let place = (100, 100, 200, 100);
    let points = [(120, 150), (280, 150), (200, 70), (200, 230)];
    let one = |turn: &str, crop: &str| {
        let picture = picture(place, turn, crop);
        let alone = seen(&draw(&placed(place, &picture)), points);
        let grouped = seen(&draw(&placed(place, &group(place, place, "", &picture))), points);
        (alone, grouped)
    };
    let upright = [RED, BLUE, WHITE, WHITE];
    assert_eq!(one("", ""), (upright, upright));
    let flipped = [BLUE, RED, WHITE, WHITE];
    assert_eq!(one(r#"flipH="1""#, ""), (flipped, flipped));
    let cut = [RED, RED, WHITE, WHITE];
    assert_eq!(one("", r#"<a:srcRect r="90000"/>"#), (cut, cut));
    let (_, turned) = one(r#"rot="5400000""#, "");
    assert_eq!(turned, [WHITE, WHITE, RED, BLUE]);
}

#[test]
fn a_box_turned_by_a_quarter_fills_the_cells_it_is_anchored_to() {
    let place = (100, 100, 200, 100);
    let raster = draw(&placed(place, &picture(place, r#"rot="5400000""#, "")));
    let points = [(120, 110), (280, 110), (120, 190), (200, 70)];
    assert_eq!(seen(&raster, points), [RED, RED, BLUE, WHITE]);
}

#[test]
fn a_plain_picture_is_left_to_the_shared_pictures() {
    let place = (100, 100, 200, 100);
    let plain = view(&placed(place, &picture(place, "", "")));
    assert_eq!(seen(&whole(&plain), [(120, 150)]), [RED]);
    assert_eq!(plain.pictures.lock().unwrap().len(), 1);
}

#[test]
fn words_in_a_shape_keep_their_looks_and_stay_inside() {
    let place = (100, 100, 200, 60);
    let body = |insets: &str, words: &str| {
        let look = format!("{}<a:noFill/>{NO_LINE}", preset("rect"));
        let words =
            format!(r#"<xdr:txBody><a:bodyPr {insets}/><a:p><a:pPr algn="r"/>{words}</a:p></xdr:txBody>"#);
        draw(&placed(place, &shape(place, "", &look, &words)))
    };
    let run = |look: &str, words: &str| format!("<a:r><a:rPr {look}</a:rPr><a:t>{words}</a:t></a:r>");
    let two = run(&format!(r#"sz="3600">{}"#, fill("FF0000")), "M")
        + &run(&format!(r#"sz="800">{}"#, fill("0000FF")), "M");
    let mixed = body(r#"rIns="0""#, &two);
    let count = |more: usize, less: usize| {
        let pixels = mixed.rgba.as_chunks::<4>().0.iter();
        pixels.filter(|p| p[more] > p[less].saturating_add(80)).count()
    };
    let (red, blue) = (count(0, 2), count(2, 0));
    assert!(blue > 0 && red > 5 * blue, "{red} {blue}");
    assert_eq!(painted(&mixed, (100, 100, 100, 60)), 0);
    assert!(painted(&mixed, (290, 100, 10, 60)) > 0);
    let inset = body(&format!(r#"rIns="{}""#, 60 * EMU), &two);
    assert_eq!(painted(&inset, (241, 100, 59, 60)), 0);
    assert_eq!(body("", &run(">", "Mm")), body("", &run(r#"sz="1100">"#, "Mm")));
    assert_ne!(body("", &run(">", "Mm")), body("", &run(r#"sz="1200">"#, "Mm")));
    let long = body("", &run(r#"sz="2000">"#, &"word ".repeat(60)));
    assert!(painted(&long, (100, 100, 200, 60)) > 1000);
    assert_eq!(painted(&long, (0, 162, 700, 300)), 0);
}

#[test]
fn objects_lie_on_each_other_as_in_the_file() {
    let place = (100, 100, 200, 100);
    let picture = placed(place, &picture(place, "", ""));
    let shape = placed(place, &plain("rect", place, "008000"));
    let group = placed(place, &group(place, place, "", &plain("rect", place, "000000")));
    let top = |objects: [&str; 3]| seen(&draw(&objects.concat()), [(120, 150)]);
    assert_eq!(top([&shape, &group, &picture]), [RED]);
    assert_eq!(top([&picture, &group, &shape]), [GREEN]);
    assert_eq!(top([&shape, &picture, &group]), [BLACK]);
}

#[test]
fn what_reaches_out_of_its_box_is_in_every_tile() {
    let tail = r#"<a:prstGeom prst="wedgeRectCallout"><a:avLst><a:gd name="adj1" fmla="val 150000"/><a:gd name="adj2" fmla="val 200000"/></a:avLst></a:prstGeom>"#;
    let far = (350, 350, 100, 100);
    let callout = shape(far, "", &format!("{tail}{}{NO_LINE}", fill("FF0000")), "");
    let shadow = format!(
        r#"{}{}{NO_LINE}<a:effectLst><a:outerShdw blurRad="95250" dist="952500" dir="0"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#,
        preset("rect"),
        fill("0000FF")
    );
    let shaded = (420, 100, 80, 80);
    let arrow = (100, 508, 300, 0);
    let heads = line(12, r#"<a:tailEnd type="oval" w="lg" len="lg"/>"#);
    let turned = (450, 540, 160, 30);
    let objects = [
        placed(far, &callout),
        placed(shaded, &shape(shaded, "", &shadow, "")),
        placed(arrow, &connector("line", arrow, "", &heads)),
        placed(
            turned,
            &group(
                turned,
                turned,
                r#"rot="2400000""#,
                &picture(turned, r#"rot="600000""#, ""),
            ),
        ),
    ];
    let view = view(&objects.concat());
    let whole = whole(&view);
    let points = [(545, 595), (560, 140), (400, 530), (490, 510)];
    assert!(seen(&whole, points).iter().all(|pixel| *pixel != WHITE));
    let side = 100;
    for (left, top) in (0..7).flat_map(|row| (0..7).map(move |column| (column * side, row * side))) {
        let tile = view.paint(0, 1.0, &Area::new(left.into(), top.into(), 100.0, 100.0));
        let far = (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let (here, there) = (
                    tile.pixel(*x, *y).unwrap(),
                    whole.pixel(left + x, top + y).unwrap(),
                );
                here.iter().zip(there).any(|(a, b)| a.abs_diff(b) > 40)
            });
        assert_eq!(far.count(), 0, "{left} {top}");
    }
}

#[test]
fn what_is_only_drawn_never_reaches_a_saved_file() {
    let place = (100, 100, 200, 100);
    let star = placed(place, &plain("star5", place, "FF0000"));
    let group = placed(place, &group(place, place, "", &plain("rect", place, "0000FF")));
    let without = resave("a.xlsx", &file(&star)).unwrap();
    let with = resave("a.xlsx", &file(&(star + &group))).unwrap();
    assert!(with == without);
    let mut book = read(&group);
    assert_eq!(book.sheet(0).unwrap().drawn.objects.len(), 1);
    let kept = save_bytes(&book, "a.xlsx").unwrap();
    book.sheet_mut(0).unwrap().drawn = gridcraft_engine::model::DrawnObjects::default();
    assert!(save_bytes(&book, "a.xlsx").unwrap() == kept);
    open_bytes("a.xlsx", &kept).unwrap();
}

#[test]
fn a_drawing_made_to_hurt_leaves_the_rest_standing() {
    let place = (100, 100, 200, 100);
    let good = (400, 400, 100, 100);
    let deep = (0..100).fold(plain("rect", place, "0000FF"), |inner, _| {
        group(place, place, "", &inner)
    });
    let flat = group(place, (0, 0, 0, 0), "", &plain("rect", place, "0000FF"));
    let huge = group(
        place,
        place,
        "",
        &plain("star5", (i64::MIN / EMU, 0, i64::MAX / EMU, 1), "0000FF"),
    );
    let lost = picture(place, r#"rot="600000""#, "").replace("rId1", "rId2");
    let odd = picture(place, r#"rot="NaN""#, r#"<a:srcRect l="NaN" r="999999999"/>"#);
    for bad in [deep, flat, huge, lost, odd] {
        let objects = placed(place, &bad) + &placed(good, &plain("heart", good, "FF0000"));
        assert_eq!(seen(&draw(&objects), [(450, 450), (405, 405)]), [RED, WHITE]);
    }
}
