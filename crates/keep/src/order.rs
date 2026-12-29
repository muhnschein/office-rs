// SPDX-License-Identifier: LGPL-2.1-or-later
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::xml::{hash_of, Id, Tree};

pub const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDES: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

const FILL: &str = "noFill|solidFill|gradFill|blipFill|pattFill|grpFill";
const EFFECT: &str = "effectLst|effectDag";

const ANY: &[(&str, &str)] = &[
    (
        "spPr",
        "xfrm custGeom|prstGeom FILL ln EFFECT scene3d sp3d extLst",
    ),
    ("grpSpPr", "xfrm FILL EFFECT scene3d extLst"),
    ("cNvPr", "hlinkClick hlinkHover extLst"),
    ("docPr", "hlinkClick hlinkHover extLst"),
];

const WORD_ORDER: &[(&str, &str)] = &[
    ("p", "pPr"),
    ("r", "rPr"),
    ("tbl", "tblPr tblGrid"),
    ("tr", "tblPrEx trPr"),
    ("tc", "tcPr"),
    ("document", "background body"),
    (
        "pPr",
        "pStyle keepNext keepLines pageBreakBefore framePr widowControl numPr suppressLineNumbers pBdr shd tabs suppressAutoHyphens \
         kinsoku wordWrap overflowPunct topLinePunct autoSpaceDE autoSpaceDN bidi adjustRightInd snapToGrid spacing ind \
         contextualSpacing mirrorIndents suppressOverlap jc textDirection textAlignment textboxTightWrap outlineLvl divId cnfStyle \
         rPr sectPr pPrChange",
    ),
    (
        "rPr",
        "ins del moveFrom moveTo rStyle rFonts b bCs i iCs caps smallCaps strike dstrike outline shadow emboss imprint noProof \
         snapToGrid vanish webHidden color spacing w kern position sz szCs highlight u effect bdr shd fitText vertAlign rtl cs em \
         lang eastAsianLayout specVanish oMath rPrChange",
    ),
    (
        "tblPr",
        "tblStyle tblpPr tblOverlap bidiVisual tblStyleRowBandSize tblStyleColBandSize tblW jc tblCellSpacing tblInd tblBorders shd \
         tblLayout tblCellMar tblLook tblCaption tblDescription tblPrChange",
    ),
    (
        "trPr",
        "cnfStyle divId gridBefore gridAfter wBefore wAfter cantSplit trHeight tblHeader tblCellSpacing jc hidden ins del trPrChange",
    ),
    (
        "tcPr",
        "cnfStyle tcW gridSpan hMerge vMerge tcBorders shd noWrap tcMar textDirection tcFitText vAlign hideMark headers cellIns \
         cellDel cellMerge tcPrChange",
    ),
    (
        "sectPr",
        "headerReference*|footerReference* footnotePr endnotePr type pgSz pgMar paperSrc pgBorders lnNumType pgNumType cols formProt \
         vAlign noEndnote titlePg textDirection bidi rtlGutter docGrid printerSettings sectPrChange",
    ),
    (
        "style",
        "name aliases basedOn next link autoRedefine hidden uiPriority semiHidden unhideWhenUsed qFormat locked personal \
         personalCompose personalReply rsid pPr rPr tblPr trPr tcPr tblStylePr*",
    ),
    ("lvl", "start numFmt lvlRestart pStyle isLgl suff lvlText lvlPicBulletId legacy lvlJc pPr rPr"),
    ("numbering", "numPicBullet* abstractNum* num* numIdMacAtCleanup"),
    (
        "settings",
        "writeProtection view zoom removePersonalInformation removeDateAndTime doNotDisplayPageBoundaries displayBackgroundShape \
         printPostScriptOverText printFractionalCharacterWidth printFormsData embedTrueTypeFonts embedSystemFonts saveSubsetFonts \
         saveFormsData mirrorMargins alignBordersAndEdges bordersDoNotSurroundHeader bordersDoNotSurroundFooter gutterAtTop \
         hideSpellingErrors hideGrammaticalErrors activeWritingStyle* proofState formsDesign attachedTemplate linkStyles \
         stylePaneFormatFilter stylePaneSortMethod documentType mailMerge revisionView trackRevisions doNotTrackMoves \
         doNotTrackFormatting documentProtection autoFormatOverride styleLockTheme styleLockQFSet defaultTabStop autoHyphenation \
         consecutiveHyphenLimit hyphenationZone doNotHyphenateCaps showEnvelope summaryLength clickAndTypeStyle defaultTableStyle \
         evenAndOddHeaders bookFoldRevPrinting bookFoldPrinting bookFoldPrintingSheets drawingGridHorizontalSpacing \
         drawingGridVerticalSpacing displayHorizontalDrawingGridEvery displayVerticalDrawingGridEvery \
         doNotUseMarginsForDrawingGridOrigin drawingGridHorizontalOrigin drawingGridVerticalOrigin doNotShadeFormData \
         noPunctuationKerning characterSpacingControl printTwoOnOne strictFirstAndLastChars noLineBreaksAfter noLineBreaksBefore \
         savePreviewPicture doNotValidateAgainstSchema saveInvalidXml ignoreMixedContent alwaysShowPlaceholderText \
         doNotDemarcateInvalidXml saveXmlDataOnly useXSLTWhenSaving saveThroughXslt showXMLTags alwaysMergeEmptyNamespace \
         updateFields hdrShapeDefaults footnotePr endnotePr compat docVars rsids mathPr attachedSchema* themeFontLang \
         clrSchemeMapping doNotIncludeSubdocsInStats doNotAutoCompressPictures forceUpgrade captions readModeInkLockDown \
         smartTagType* schemaLibrary shapeDefaults doNotEmbedSmartTags decimalSymbol listSeparator",
    ),
];

const SHEET_ORDER: &[(&str, &str)] = &[
    (
        "worksheet",
        "sheetPr dimension sheetViews sheetFormatPr cols sheetData sheetCalcPr sheetProtection protectedRanges scenarios autoFilter \
         sortState dataConsolidate customSheetViews mergeCells phoneticPr conditionalFormatting* dataValidations hyperlinks \
         printOptions pageMargins pageSetup headerFooter rowBreaks colBreaks customProperties cellWatches ignoredErrors smartTags \
         drawing legacyDrawing legacyDrawingHF drawingHF picture oleObjects controls webPublishItems tableParts extLst",
    ),
    (
        "workbook",
        "fileVersion fileSharing workbookPr workbookProtection bookViews sheets functionGroups externalReferences definedNames calcPr \
         oleSize customWorkbookViews pivotCaches smartTagPr smartTagTypes webPublishing fileRecoveryPr webPublishObjects extLst",
    ),
    ("styleSheet", "numFmts fonts fills borders cellStyleXfs cellXfs cellStyles dxfs tableStyles colors extLst"),
    ("sheetPr", "tabColor outlinePr pageSetUpPr"),
    ("sheetView", "pane selection* pivotSelection* extLst"),
    ("c", "f v is extLst"),
    ("table", "autoFilter sortState tableColumns tableStyleInfo extLst"),
    ("tableColumn", "calculatedColumnFormula totalsRowFormula xmlColumnPr extLst"),
];

const TEXT_LEVEL: &str = "lnSpc spcBef spcAft buClrTx|buClr buSzTx|buSzPct|buSzPts buFontTx|buFont buNone|buAutoNum|buChar|buBlip \
                          tabLst defRPr extLst";
const TEXT_RUN: &str =
    "ln FILL EFFECT highlight uLnTx|uLn uFillTx|uFill latin ea cs sym hlinkClick hlinkMouseOver rtl extLst";

const DRAWING_ORDER: &[(&str, &str)] = &[
    ("rPr", TEXT_RUN),
    ("defRPr", TEXT_RUN),
    ("endParaRPr", TEXT_RUN),
    ("pPr", TEXT_LEVEL),
    ("lvl1pPr", TEXT_LEVEL),
    ("lvl2pPr", TEXT_LEVEL),
    ("lvl3pPr", TEXT_LEVEL),
    ("lvl4pPr", TEXT_LEVEL),
    ("lvl5pPr", TEXT_LEVEL),
    ("p", "pPr"),
    ("r", "rPr t"),
    (
        "ln",
        "FILL prstDash|custDash round|bevel|miter headEnd tailEnd extLst",
    ),
    (
        "tcPr",
        "lnL lnR lnT lnB lnTlToBr lnBlToTr cell3D FILL headers extLst",
    ),
    ("tblPr", "FILL EFFECT tableStyle|tableStyleId extLst"),
    (
        "bodyPr",
        "prstTxWarp noAutofit|normAutofit|spAutoFit scene3d sp3d|flatTx extLst",
    ),
    ("xfrm", "off ext chOff chExt"),
];

const SLIDES_ORDER: &[(&str, &str)] = &[
    (
        "presentation",
        "sldMasterIdLst notesMasterIdLst handoutMasterIdLst sldIdLst sldSz notesSz smartTags embeddedFontLst custShowLst photoAlbum \
         custDataLst kinsoku defaultTextStyle modifyVerifier extLst",
    ),
    ("sld", "cSld clrMapOvr transition timing extLst"),
    ("notes", "cSld clrMapOvr extLst"),
    ("sldLayout", "cSld clrMapOvr transition timing hf extLst"),
    ("sldMaster", "cSld clrMap sldLayoutIdLst transition timing hf txStyles extLst"),
    ("cSld", "bg spTree custDataLst controls extLst"),
    ("spTree", "nvGrpSpPr grpSpPr"),
    ("grpSp", "nvGrpSpPr grpSpPr"),
    ("nvPr", "ph audioCd|wavAudioFile|audioFile|videoFile|quickTimeFile custDataLst extLst"),
    ("sp", "nvSpPr spPr style txBody extLst"),
    ("pic", "nvPicPr blipFill spPr style extLst"),
    ("txBody", "bodyPr lstStyle"),
    ("timing", "tnLst bldLst extLst"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub rank: usize,
    pub repeats: bool,
}

type Places = HashMap<String, Place>;

fn places(list: &str) -> Places {
    let mut out = Places::new();
    for (rank, slot) in list.split_whitespace().enumerate() {
        for name in slot.replace("FILL", FILL).replace("EFFECT", EFFECT).split('|') {
            let single = name.trim_end_matches('*');
            out.insert(
                single.to_string(),
                Place {
                    rank,
                    repeats: single != name,
                },
            );
        }
    }
    out
}

fn table() -> &'static HashMap<(u64, &'static str), Places> {
    static TABLE: OnceLock<HashMap<(u64, &'static str), Places>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let known = [
            (WORD, WORD_ORDER),
            (SHEET, SHEET_ORDER),
            (DRAWING, DRAWING_ORDER),
            (SLIDES, SLIDES_ORDER),
        ];
        let mut out: HashMap<_, _> = ANY
            .iter()
            .map(|(parent, list)| ((0, *parent), places(list)))
            .collect();
        for (uri, orders) in known {
            out.extend(
                orders
                    .iter()
                    .map(|(parent, list)| ((hash_of(uri), *parent), places(list))),
            );
        }
        out
    })
}

pub fn place(tree: &Tree, parent: Id, kid: Id) -> Option<Place> {
    let word = hash_of(WORD);
    if tree.ns(parent) == word && tree.ns(kid) != word {
        return None;
    }
    let table: &HashMap<(u64, &str), Places> = table();
    let own = tree.local(parent);
    let places = table
        .get(&(tree.ns(parent), own))
        .or_else(|| table.get(&(0, own)))?;
    places.get(tree.local(kid)).copied()
}

fn column(cell: &str) -> usize {
    cell.bytes()
        .take_while(u8::is_ascii_alphabetic)
        .fold(0, |n: usize, b| {
            n.saturating_mul(26).saturating_add(usize::from(b & 0x1f))
        })
}

pub fn corner(cell: &str) -> Option<(usize, usize)> {
    let cell = if cell.contains('$') {
        Cow::Owned(cell.replace('$', ""))
    } else {
        Cow::Borrowed(cell)
    };
    let digits = cell.find(|c: char| c.is_ascii_digit())?;
    let column = Some(column(&cell)).filter(|c| *c > 0)?;
    Some((cell[digits..].parse().ok()?, column))
}

pub fn position(tree: &Tree, id: Id) -> Option<usize> {
    if tree.ns(id) != hash_of(SHEET) {
        return None;
    }
    let local = tree.local(id);
    let at = tree.get(id, if local == "col" { "min" } else { "r" })?;
    match local {
        "col" | "row" => at.parse().ok(),
        "c" => Some(column(&at)),
        _ => None,
    }
}

const NAMED_BY: &[(&str, &[&str])] = &[
    ("abstractNum", &["abstractNumId"]),
    ("brk", &["id"]),
    ("col", &["min", "max"]),
    ("comment", &["id", "ref"]),
    ("conditionalFormatting", &["sqref", "pivot"]),
    ("definedName", &["name", "localSheetId"]),
    ("ext", &["uri"]),
    ("footerReference", &["type"]),
    ("headerReference", &["type"]),
    ("hyperlink", &["ref"]),
    ("lvl", &["ilvl"]),
    ("mergeCell", &["ref"]),
    ("num", &["numId"]),
    ("property", &["name"]),
    ("sheet", &["sheetId"]),
    ("tblStylePr", &["type"]),
];

pub fn identity(tree: &Tree, id: Id) -> Option<String> {
    let local = tree.local(id);
    if let Some(at) = position(tree, id).filter(|_| local != "col") {
        return Some(at.to_string());
    }
    if local == "style" {
        let name = tree.get(tree.kid(id, "name")?, "val")?.to_lowercase();
        let own = if tree.get(id, "customStyle").is_some() {
            "custom "
        } else {
            ""
        };
        return Some(format!("{own}{name}"));
    }
    if local == "shape" {
        let data = tree.kid(id, "ClientData")?;
        let at = |name: &str| Some(tree.leaf_text(tree.kid(data, name)?));
        return Some(format!("{} {}", at("Row")?, at("Column")?));
    }
    let (_, attrs) = NAMED_BY.iter().find(|(name, _)| *name == local)?;
    let values: Vec<_> = attrs.iter().filter_map(|a| tree.get(id, a)).collect();
    Some(values.join("\n")).filter(|v| !v.is_empty())
}

pub const WHOLE: &[&str] = &["cols", "tblGrid"];

#[cfg(test)]
mod tests {
    use super::*;

    fn asked<T>(uri: &str, element: &str, ask: impl Fn(&Tree) -> T) -> T {
        let source = format!("<x:r xmlns:x=\"{uri}\" xmlns:y=\"y\">{element}</x:r>");
        ask(&Tree::parse(source.into_bytes()).unwrap_or_else(|_| unreachable!("{element}")))
    }

    #[test]
    fn cell_names_are_places() {
        for (name, wanted) in [
            ("A1", Some((1, 1))),
            ("z9", Some((9, 26))),
            ("$AB$12", Some((12, 28))),
            ("XFD1048576", Some((1_048_576, 16_384))),
            ("12", None),
            ("A", None),
            ("", None),
        ] {
            assert_eq!(corner(name), wanted, "{name}");
        }
    }

    #[test]
    fn rows_columns_and_cells_have_positions() {
        for (element, wanted) in [
            ("<x:row r=\"7\"/>", Some(7)),
            ("<x:col min=\"3\" r=\"9\"/>", Some(3)),
            ("<x:c r=\"C2\"/>", Some(3)),
            ("<x:d r=\"2\"/>", None),
            ("<x:row/>", None),
            ("<y:row r=\"7\"/>", None),
        ] {
            assert_eq!(asked(SHEET, element, |t| position(t, 1)), wanted, "{element}");
        }
    }

    #[test]
    fn things_are_known_by_what_names_them() {
        for (element, wanted) in [
            ("<x:style><x:name x:val=\"Big\"/></x:style>", Some("big")),
            (
                "<x:style x:customStyle=\"1\"><x:name x:val=\"Big\"/></x:style>",
                Some("custom big"),
            ),
            ("<x:style/>", None),
            ("<x:other><x:name x:val=\"Big\"/></x:other>", None),
            (
                "<x:shape><x:ClientData><x:Row>1</x:Row><x:Column>2</x:Column></x:ClientData></x:shape>",
                Some("1 2"),
            ),
            (
                "<x:shape><x:ClientData><x:Row>1</x:Row></x:ClientData></x:shape>",
                None,
            ),
            ("<x:col min=\"1\" max=\"2\"/>", Some("1\n2")),
            ("<x:c r=\"B1\"/>", Some("2")),
            ("<x:mergeCell ref=\"A1:B2\"/>", Some("A1:B2")),
            ("<x:mergeCell/>", None),
            ("<x:definedName name=\"a\"/>", Some("a")),
            ("<x:unknown name=\"a\"/>", None),
        ] {
            let got = asked(SHEET, element, |t| identity(t, 1));
            assert_eq!(got.as_deref(), wanted, "{element}");
        }
    }

    #[test]
    fn a_place_comes_from_the_schema_of_its_own_language() {
        let rank = |uri: &str, element: &str| asked(uri, element, |t| place(t, 1, 2).map(|p| p.rank));
        assert_eq!(rank(WORD, "<x:rPr><x:b/></x:rPr>"), Some(6));
        assert_eq!(rank(WORD, "<x:rPr><y:b/></x:rPr>"), None);
        assert_eq!(rank(DRAWING, "<x:rPr><y:latin/></x:rPr>"), Some(6));
        assert_eq!(rank(DRAWING, "<x:rPr><x:b/></x:rPr>"), None);
        assert_eq!(rank(SLIDES, "<x:spPr><x:xfrm/></x:spPr>"), Some(0));
        assert_eq!(rank(SLIDES, "<x:unknown><x:xfrm/></x:unknown>"), None);
        let repeats = |element: &str| asked(SHEET, element, |t| place(t, 1, 2).map(|p| p.repeats));
        assert_eq!(repeats("<x:sheetView><x:selection/></x:sheetView>"), Some(true));
        assert_eq!(repeats("<x:sheetView><x:pane/></x:sheetView>"), Some(false));
    }
}
