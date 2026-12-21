//! Wikkey's own lettering for keycaps and icons.
//!
//! Real keycaps carry lettering of their own, cut with a single round tool: every stroke
//! has the same width and round ends, and curves are arcs of circles. The letters here are
//! made the same way, after the lettering of technical drawings. Each glyph is a short list
//! of strokes on a grid where capitals are 10 units tall and lower-case letters 7.
//!
//! Stroke grammar: strokes are separated by `|`. A stroke is a list of points `x,y` and
//! arcs `a cx,cy,r,from,to` (degrees, anticlockwise from east, `e` for an ellipse with two
//! radii) joined by straight lines. A stroke of one point is a dot.

use crate::canvas::{distance_to_polyline, pt, Color, Mask, Pixmap, Point, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Default stroke width, as a fraction of the capital height.
pub const REGULAR: f32 = 0.105;
/// Space between glyphs, in grid units.
const GAP: f32 = 2.5;

struct Glyph {
    width: f32,
    strokes: Vec<Vec<(f32, f32)>>,
}

const O: &str = "0,3 a3,3,3,180,360 6,7 a3,7,3,0,180 0,3";
const FRAME: &str = "0.5,1.5 9.5,1.5 9.5,8.5 0.5,8.5 0.5,1.5";

#[rustfmt::skip]
const GLYPHS: &[(char, f32, &str)] = &[
    (' ', 3.0, ""),
    ('A', 6.4, "0,0 3.2,10 6.4,0 | 1.15,3.4 5.25,3.4"),
    ('B', 5.9, "0,0 0,10 3.3,10 a3.3,7.6,2.4,90,-90 0,5.2 | 3.3,5.2 a3.3,2.6,2.6,90,-90 0,0"),
    ('C', 6.0, "a3,7,3,25,180 0,3 a3,3,3,180,335"),
    ('D', 6.0, "0,0 0,10 3,10 a3,7,3,90,0 6,3 a3,3,3,0,-90 0,0"),
    ('E', 5.4, "5.4,10 0,10 0,0 5.4,0 | 0,5.2 4.4,5.2"),
    ('F', 5.4, "5.4,10 0,10 0,0 | 0,5.2 4.4,5.2"),
    ('G', 6.0, "a3,7,3,25,180 0,3 a3,3,3,180,360 6,4.8 3.4,4.8"),
    ('H', 6.0, "0,0 0,10 | 6,0 6,10 | 0,5.2 6,5.2"),
    ('I', 0.0, "0,0 0,10"),
    ('J', 4.6, "4.6,10 4.6,2.3 a2.3,2.3,2.3,0,-170"),
    ('K', 5.8, "0,0 0,10 | 5.6,10 0,4.2 | 1.9,6.1 5.8,0"),
    ('L', 5.0, "0,10 0,0 5,0"),
    ('M', 7.6, "0,0 0,10 3.8,3.6 7.6,10 7.6,0"),
    ('N', 6.0, "0,0 0,10 6,0 6,10"),
    ('O', 6.0, O),
    ('P', 5.9, "0,0 0,10 3.2,10 a3.2,7.3,2.7,90,-90 0,4.6"),
    ('Q', 6.0, "0,3 a3,3,3,180,360 6,7 a3,7,3,0,180 0,3 | 3.6,2.4 6.4,-0.8"),
    ('R', 5.9, "0,0 0,10 3.2,10 a3.2,7.3,2.7,90,-90 0,4.6 | 3.2,4.6 5.9,0"),
    ('S', 5.0, "a2.5,7.5,2.5,35,270 a2.5,2.5,2.5,90,-145"),
    ('T', 6.0, "0,10 6,10 | 3,10 3,0"),
    ('U', 6.0, "0,10 0,3 a3,3,3,180,360 6,10"),
    ('V', 6.2, "0,10 3.1,0 6.2,10"),
    ('W', 8.8, "0,10 2.2,0 4.4,7.4 6.6,0 8.8,10"),
    ('X', 6.0, "0,0 6,10 | 0,10 6,0"),
    ('Y', 6.0, "0,10 3,4.8 6,10 | 3,4.8 3,0"),
    ('Z', 5.8, "0,10 5.8,10 0,0 5.8,0"),
    ('a', 5.0, "5,7 5,0 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('b', 5.0, "0,10 0,0 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('c', 4.8, "a2.5,4.5,2.5,30,180 0,2.5 a2.5,2.5,2.5,180,330"),
    ('d', 5.0, "5,10 5,0 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('e', 5.0, "0,3.6 5,3.6 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,325"),
    ('f', 3.4, "1.3,0 1.3,8.1 a3.2,8.1,1.9,180,95 | 0,7 3,7"),
    ('g', 5.0, "5,7 5,-0.6 a2.5,-0.6,2.5,0,-150 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('h', 5.0, "0,10 0,0 | 0,4.5 a2.5,4.5,2.5,180,0 5,0"),
    ('i', 0.0, "0,0 0,7 | 0,9.6"),
    ('j', 2.2, "2.2,7 2.2,-0.9 a0.2,-0.9,2,0,-100 | 2.2,9.6"),
    ('k', 4.8, "0,10 0,0 | 4.5,7 0,2.9 | 1.6,4.4 4.8,0"),
    ('l', 1.5, "0,10 0,1.5 a1.5,1.5,1.5,180,270"),
    ('m', 8.4, "0,7 0,0 | 0,4.9 a2.1,4.9,2.1,180,0 4.2,0 | 4.2,4.9 a6.3,4.9,2.1,180,0 8.4,0"),
    ('n', 5.0, "0,7 0,0 | 0,4.5 a2.5,4.5,2.5,180,0 5,0"),
    ('o', 5.0, "0,2.5 a2.5,2.5,2.5,180,360 5,4.5 a2.5,4.5,2.5,0,180 0,2.5"),
    ('p', 5.0, "0,7 0,-3 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('q', 5.0, "5,7 5,-3 | 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 a2.5,2.5,2.5,180,360 5,4.5"),
    ('r', 3.4, "0,7 0,0 | 0,4.5 a2.5,4.5,2.5,180,62"),
    ('s', 4.0, "a2,5.2,1.8,35,270 a2,1.8,1.8,90,-145"),
    ('t', 3.4, "1.3,10 1.3,1.9 a3.2,1.9,1.9,180,265 | 0,7 3,7"),
    ('u', 5.0, "0,7 0,2.5 a2.5,2.5,2.5,180,360 5,7 | 5,2.5 5,0"),
    ('v', 5.0, "0,7 2.5,0 5,7"),
    ('w', 7.2, "0,7 1.8,0 3.6,5.4 5.4,0 7.2,7"),
    ('x', 4.8, "0,0 4.8,7 | 0,7 4.8,0"),
    ('y', 5.0, "0,7 2.6,0.3 | 5,7 1.5,-3"),
    ('z', 4.6, "0,7 4.6,7 0,0 4.6,0"),
    ('0', 5.4, "0,2.7 a2.7,2.7,2.7,180,360 5.4,7.3 a2.7,7.3,2.7,0,180 0,2.7"),
    ('1', 2.8, "0.3,7.9 2.8,10 2.8,0"),
    ('2', 5.4, "a2.7,7.3,2.7,165,-42 0,0 5.4,0"),
    ('3', 5.2, "a2.6,7.55,2.45,150,-90 a2.6,2.55,2.55,90,-150"),
    ('4', 5.8, "4.3,0 4.3,10 0,3 5.8,3"),
    ('5', 5.4, "5,10 0.7,10 0.4,5.4 a2.6,3,3,128,-150"),
    ('6', 5.6, "a2.8,7.2,2.8,30,180 0,2.8 a2.8,2.8,2.8,180,-180"),
    ('7', 5.4, "0,10 5.4,10 1.8,0"),
    ('8', 5.4, "a2.7,7.65,2.35,-90,270 | a2.7,2.65,2.65,90,450"),
    ('9', 5.6, "a2.8,2.8,2.8,210,360 5.6,7.2 a2.8,7.2,2.8,0,360"),
    ('.', 0.0, "0,0"),
    (',', 0.8, "0.8,0 0,-2"),
    (':', 0.0, "0,0 | 0,4.8"),
    (';', 0.8, "0.8,0 0,-2 | 0.8,4.8"),
    ('!', 0.0, "0,10 0,3 | 0,0"),
    ('?', 5.0, "a2.5,7.5,2.5,160,-60 2.5,3.9 2.5,3 | 2.5,0"),
    ('\u{A1}', 0.0, "0,7 | 0,4 0,-3"),
    ('\u{BF}', 5.0, "a2.5,-0.5,2.5,340,120 2.5,3.1 2.5,4 | 2.5,7"),
    ('-', 3.6, "0,4.4 3.6,4.4"),
    ('\u{2013}', 5.0, "0,4.4 5,4.4"),
    ('_', 6.0, "0,-1.6 6,-1.6"),
    ('=', 5.0, "0,6 5,6 | 0,3 5,3"),
    ('+', 5.0, "0,4.5 5,4.5 | 2.5,7 2.5,2"),
    ('/', 4.0, "0,-1 4,11"),
    ('\\', 4.0, "0,11 4,-1"),
    ('|', 0.0, "0,11 0,-2"),
    ('(', 3.0, "a8.5,4.5,8.5,130,230"),
    (')', 3.0, "a-5.5,4.5,8.5,50,-50"),
    ('[', 2.0, "2,11 0,11 0,-2 2,-2"),
    (']', 2.0, "0,11 2,11 2,-2 0,-2"),
    ('{', 2.8, "2.8,11 a2.8,9.6,1.4,90,180 1.4,5.9 0,4.5 1.4,3.1 1.4,-0.6 a2.8,-0.6,1.4,180,270"),
    ('}', 2.8, "0,11 a0,9.6,1.4,90,0 1.4,5.9 2.8,4.5 1.4,3.1 1.4,-0.6 a0,-0.6,1.4,0,-90"),
    ('<', 4.6, "4.6,8 0,4.5 4.6,1"),
    ('>', 4.6, "0,8 4.6,4.5 0,1"),
    ('\'', 0.0, "0,10 0,7.6"),
    ('"', 2.0, "0,10 0,7.6 | 2,10 2,7.6"),
    ('`', 1.6, "0,10 1.6,8"),
    ('\u{B4}', 1.6, "1.6,10 0,8"),
    ('~', 5.6, "a1.4,3.7,1.6,150,30 a4.17,5.3,1.6,210,330"),
    ('^', 5.0, "0,6 2.5,10 5,6"),
    ('*', 4.0, "2,9.6 2,5 | 0,8.4 4,6.2 | 4,8.4 0,6.2"),
    ('#', 6.4, "1.4,0 2.4,10 | 4,0 5,10 | 0,3.2 6.2,3.2 | 0.2,6.8 6.4,6.8"),
    ('$', 5.0, "a2.5,7.5,2.5,35,270 a2.5,2.5,2.5,90,-145 | 2.5,-1.2 2.5,11.2"),
    ('%', 6.6, "0.2,0 6.4,10 | a1.5,8.4,1.5,0,360 | a5.1,1.6,1.5,0,360"),
    ('&', 6.4, "6.3,0 1.59,6.59 a3,8,2,225,-45 0.54,3.7 a2.9,2.6,2.6,155,400 6.3,5.4"),
    ('@', 7.8, "a3.6,4,1.7,0,360 | 5.3,5.7 5.3,3.3 a6.5,3.3,1.2,180,360 a3.9,4,3.9,-10,290"),
    ('\u{B0}', 2.4, "a1.2,8.7,1.2,0,360"),
    ('\u{B7}', 0.0, "0,4.5"),
    ('\u{2022}', 0.4, "0.2,4.5 0.3,4.5"),
    ('\u{2026}', 6.0, "0,0 | 3,0 | 6,0"),
    ('\u{D7}', 5.0, "0.2,2 4.8,7 | 0.2,7 4.8,2"),
    ('\u{20AC}', 6.0, "a3.4,7,3,25,180 0.4,3 a3.4,3,3,180,335 | -1,6 3.8,6 | -1,4 3.8,4"),
    ('\u{A5}', 6.0, "0,10 3,5.2 6,10 | 3,5.2 3,0 | 0.6,4.4 5.4,4.4 | 0.6,2.4 5.4,2.4"),
    ('\u{DF}', 5.4, "0,0 0,7.6 a2.3,7.6,2.3,180,0 a2.6,5.6,2.0,90,180 a3.0,2.6,2.6,90,-110"),
    ('\u{131}', 0.0, "0,0 0,7"),
    ('\u{D8}', 6.0, "0,3 a3,3,3,180,360 6,7 a3,7,3,0,180 0,3 | -0.4,-0.8 6.4,10.8"),
    ('\u{F8}', 5.0, "0,2.5 a2.5,2.5,2.5,180,360 5,4.5 a2.5,4.5,2.5,0,180 0,2.5 | -0.3,-0.6 5.3,7.6"),
    ('\u{141}', 5.4, "0.6,10 0.6,0 5.4,0 | -0.6,3.6 2.4,6"),
    ('\u{142}', 2.4, "1.2,10 1.2,0 | 0,4 2.4,6"),
    // Key symbols.
    ('\u{2318}', 8.0, "2.6,2.3 2.6,7.7 a1.3,7.7,1.3,0,270 6.7,6.4 a6.7,7.7,1.3,270,540 5.4,2.3 a6.7,2.3,1.3,180,450 1.3,3.6 a1.3,2.3,1.3,90,360"),
    ('\u{2325}', 8.0, "0,8.5 2.8,8.5 5.6,1.5 8,1.5 | 5.4,8.5 8,8.5"),
    ('\u{21E7}', 8.0, "4,9.6 0,5.4 2.3,5.4 2.3,1 5.7,1 5.7,5.4 8,5.4 4,9.6"),
    ('\u{2303}', 8.0, "0.8,5.6 4,8.8 7.2,5.6"),
    ('\u{21A9}', 8.0, "7.6,8.4 7.6,4.2 0.8,4.2 | 3.2,6.6 0.8,4.2 3.2,1.8"),
    ('\u{232B}', 10.0, "3.2,8.4 10,8.4 10,1.6 3.2,1.6 0,5 3.2,8.4 | 5,6.6 8.2,3.4 | 8.2,6.6 5,3.4"),
    ('\u{2326}', 10.0, "6.8,8.4 0,8.4 0,1.6 6.8,1.6 10,5 6.8,8.4 | 1.8,6.6 5,3.4 | 5,6.6 1.8,3.4"),
    ('\u{21E5}', 8.6, "0,5 7,5 | 4.6,7.4 7,5 4.6,2.6 | 8.6,8 8.6,2"),
    ('\u{21EA}', 8.0, "4,9.6 0,5.8 2.3,5.8 2.3,3.4 5.7,3.4 5.7,5.8 8,5.8 4,9.6 | 2.3,1 5.7,1"),
    ('\u{2423}', 8.0, "0,3.4 0,1 8,1 8,3.4"),
    ('\u{2190}', 8.0, "0,5 8,5 | 3,8 0,5 3,2"),
    ('\u{2192}', 8.0, "0,5 8,5 | 5,8 8,5 5,2"),
    ('\u{2191}', 8.0, "4,1 4,9 | 1,6 4,9 7,6"),
    ('\u{2193}', 8.0, "4,9 4,1 | 1,4 4,1 7,4"),
    ('\u{2196}', 8.0, "7,2 1.4,7.6 | 1.4,4 1.4,7.6 5,7.6"),
    ('\u{2198}', 8.0, "1,8 6.6,2.4 | 6.6,6 6.6,2.4 3,2.4"),
    ('\u{21DE}', 8.0, "4,1 4,9 | 1,6 4,9 7,6 | 1.8,3 6.2,3"),
    ('\u{21DF}', 8.0, "4,9 4,1 | 1,4 4,1 7,4 | 1.8,7 6.2,7"),
    ('\u{2324}', 8.0, "1,7.6 4,4.8 7,7.6 | 0.6,2.4 7.4,2.4"),
    ('\u{2630}', 8.0, "0,7.6 8,7.6 | 0,5 8,5 | 0,2.4 8,2.4"),
    ('\u{23EE}', 8.0, "0.6,8 0.6,2 | 8,8 2.6,5 8,2 8,8"),
    ('\u{23ED}', 8.0, "7.4,8 7.4,2 | 0,8 5.4,5 0,2 0,8"),
    ('\u{23EF}', 8.4, "0,8 0,2 4.6,5 0,8 | 6.2,8 6.2,2 | 8.4,8 8.4,2"),
    ('\u{23CF}', 8.0, "0,4.4 4,8.8 8,4.4 0,4.4 | 0,1.8 8,1.8"),
    ('\u{1F310}', 8.0, "a4,5,4,0,360 | 0,5 8,5 | e4,5,1.7,4,0,360"),
    ('\u{1F507}', 9.0, "0,3.6 0,6.4 2,6.4 4.6,8.6 4.6,1.4 2,3.6 0,3.6 | 6.2,6.4 9,3.6 | 9,6.4 6.2,3.6"),
    ('\u{1F509}', 7.0, "0,3.6 0,6.4 2,6.4 4.6,8.6 4.6,1.4 2,3.6 0,3.6 | a4.4,5,2.3,-42,42"),
    ('\u{1F50A}', 8.6, "0,3.6 0,6.4 2,6.4 4.6,8.6 4.6,1.4 2,3.6 0,3.6 | a4.4,5,2.3,-42,42 | a4.4,5,4.1,-42,42"),
    ('\u{229E}', 8.0, "0,1 0,9 8,9 8,1 0,1 | 4,1 4,9 | 0,5 8,5"),
];

/// Interface icons, drawn with the same pen as the lettering on a 10 by 10 grid.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Plus,
    Minus,
    Close,
    Check,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    ChevronLeft,
    Sidebar,
    Inspector,
    BottomPanel,
    Import,
    Export,
    Trash,
    Duplicate,
    Search,
    Keyboard,
    Pause,
    Play,
    Lock,
    Sliders,
    Layers,
    Warning,
    Record,
    Arrow,
    Shortcut,
    Combo,
    Pencil,
    Brightness,
    Dim,
    /// A window with a band along its top: the profile strip.
    Strip,
    /// Lines of text: the notes.
    Notes,
    /// One keycap seen from above: the Keys area.
    Key,
}

impl Icon {
    fn strokes(self) -> String {
        let s = match self {
            Icon::Plus => "1.5,5 8.5,5 | 5,1.5 5,8.5",
            Icon::Minus => "1.5,5 8.5,5",
            Icon::Close => "2,2 8,8 | 2,8 8,2",
            Icon::Check => "1.5,5 4,2.4 8.5,8",
            Icon::ChevronDown => "2,6.6 5,3.4 8,6.6",
            Icon::ChevronUp => "2,3.4 5,6.6 8,3.4",
            Icon::ChevronRight => "3.4,2 6.6,5 3.4,8",
            Icon::ChevronLeft => "6.6,2 3.4,5 6.6,8",
            Icon::Sidebar => return format!("{FRAME} | 3.6,1.5 3.6,8.5"),
            Icon::Inspector => return format!("{FRAME} | 6.4,1.5 6.4,8.5"),
            Icon::BottomPanel => return format!("{FRAME} | 0.5,4 9.5,4"),
            Icon::Import => "5,9 5,3.4 | 2.6,5.8 5,3.4 7.4,5.8 | 1,3 1,1 9,1 9,3",
            Icon::Export => "5,3.4 5,9 | 2.6,6.6 5,9 7.4,6.6 | 1,3 1,1 9,1 9,3",
            Icon::Trash => "1,7.8 9,7.8 | 3.6,7.8 3.6,9 6.4,9 6.4,7.8 | 2,7.8 2.6,0.8 7.4,0.8 8,7.8 | 4,6 4.2,2.6 | 6,6 5.8,2.6",
            Icon::Duplicate => "0.8,0.8 6.4,0.8 6.4,6.4 0.8,6.4 0.8,0.8 | 3.6,6.4 3.6,9.2 9.2,9.2 9.2,3.6 6.4,3.6",
            Icon::Search => "a4.2,5.8,3.2,0,360 | 6.5,3.5 9.2,0.8",
            Icon::Keyboard => "0.3,2 9.7,2 9.7,8 0.3,8 0.3,2 | 2.3,6.2 | 4.2,6.2 | 6,6.2 | 7.8,6.2 | 2.8,3.8 7.2,3.8",
            Icon::Pause => "3.4,2 3.4,8 | 6.6,2 6.6,8",
            Icon::Play => "3,1.8 3,8.2 8.2,5 3,1.8",
            Icon::Lock => "2,1 8,1 8,5.4 2,5.4 2,1 | 3.3,5.4 3.3,7 a5,7,1.7,180,0 6.7,5.4",
            Icon::Sliders => "0.8,7.4 2.3,7.4 | 4.5,7.4 9.2,7.4 | 0.8,2.6 5.5,2.6 | 7.7,2.6 9.2,2.6 | a3.4,7.4,1.1,0,360 | a6.6,2.6,1.1,0,360",
            Icon::Layers => "5,9.2 0.6,6.6 5,4 9.4,6.6 5,9.2 | 0.6,4.2 5,1.6 9.4,4.2",
            Icon::Warning => "5,9 0.6,1.2 9.4,1.2 5,9 | 5,6.4 5,4 | 5,2.6",
            Icon::Record => "a5,5,3.6,0,360",
            Icon::Arrow => "1,5 9,5 | 6,8 9,5 6,2",
            Icon::Shortcut => "3.3,3 3.3,7 a2.2,7,1.1,0,270 6.7,5.9 a7.8,7,1.1,270,540 6.7,3 a7.8,3,1.1,180,450 2.2,4.1 a2.2,3,1.1,90,360",
            Icon::Combo => "0.6,2.4 4.4,2.4 4.4,6.2 0.6,6.2 0.6,2.4 | 5.6,3.8 9.4,3.8 9.4,7.6 5.6,7.6 5.6,3.8",
            Icon::Pencil => "1,1 1.6,3.6 7.4,9.4 9,7.8 3.2,2 1,1 | 6.2,8.2 7.8,6.6",
            Icon::Brightness => return sun(1.9, 3.1, 4.3),
            Icon::Dim => return sun(1.5, 2.8, 3.5),
            Icon::Strip => return format!("{FRAME} | 0.5,6 9.5,6"),
            Icon::Notes => "1.2,7.6 8.8,7.6 | 1.2,5 8.8,5 | 1.2,2.4 5.6,2.4",
            Icon::Key => "0.8,0.8 9.2,0.8 9.2,9.2 0.8,9.2 0.8,0.8 | 2.6,2.8 7.4,2.8 7.4,7.6 2.6,7.6 2.6,2.8",
        };
        s.to_string()
    }
}

fn sun(disc: f32, from: f32, to: f32) -> String {
    let mut s = format!("a5,5,{disc},0,360");
    for i in 0..8 {
        let a = (i as f32 * 45.0).to_radians();
        s += &format!(" | {:.2},{:.2} {:.2},{:.2}", 5.0 + a.cos() * from, 5.0 + a.sin() * from, 5.0 + a.cos() * to, 5.0 + a.sin() * to);
    }
    s
}

/// Accented letters are a base letter plus a mark. Each entry: the letter, its base, a mark code.
const COMPOSED: &str = "ÀA` ÁA' ÂA^ ÃA~ ÄA: ÅAo ÇC, ÈE` ÉE' ÊE^ ËE: ÌI` ÍI' ÎI^ ÏI: ÑN~ ÒO` ÓO' ÔO^ ÕO~ ÖO: ÙU` ÚU' ÛU^ ÜU: ÝY' \
àa` áa' âa^ ãa~ äa: åao çc, èe` ée' êe^ ëe: ìı` íı' îı^ ïı: ñn~ òo` óo' ôo^ õo~ öo: ùu` úu' ûu^ üu: ýy' ÿy: \
ĀA- āa- ĂAu ăau ĄA; ąa; ĆC' ćc' ČCv čcv ĎDv ĒE- ēe- ĖE. ėe. ĘE; ęe; ĚEv ěev ĞGu ğgu ĢG, ĪI- īı- İI. ĶK, ĻL, ŃN' ńn' ŇNv ňnv \
ŌO- ōo- ŐO\" őo\" ŔR' ŕr' ŘRv řrv ŚS' śs' ŞS, şs, ȘS, șs, ŠSv šsv ŢT, ţt, ȚT, țt, ŤTv ŪU- ūu- ŮUo ůuo ŰU\" űu\" ŲU; ųu; ŹZ' źz' ŻZ. żz. ŽZv žzv";

fn mark(code: char) -> Option<(&'static str, bool)> {
    // Strokes relative to the middle of the letter; `true` hangs the mark below the baseline.
    Some(match code {
        '\'' => ("-0.8,0 0.9,1.9", false),
        '`' => ("0.8,0 -0.9,1.9", false),
        '^' => ("-1.6,0 0,1.7 1.6,0", false),
        'v' => ("-1.6,1.7 0,0 1.6,1.7", false),
        ':' => ("-1.4,0.9 | 1.4,0.9", false),
        '.' => ("0,0.9", false),
        'o' => ("a0,1.2,1.1,0,360", false),
        '~' => ("a-1.0,0.4,1.1,150,30 a0.9,1.5,1.1,210,330", false),
        'u' => ("a0,2.1,1.7,205,335", false),
        '-' => ("-1.7,0.9 1.7,0.9", false),
        '"' => ("-1.5,0 -0.2,1.9 | 0.5,0 1.8,1.9", false),
        ',' => ("0,0 0,-0.9 a-0.2,-1.8,0.9,80,-150", true),
        ';' => ("0.9,0 a0.9,-1.2,1.2,90,270", true),
        _ => return None,
    })
}

fn parse(strokes: &str, dx: f32, dy: f32, out: &mut Vec<Vec<(f32, f32)>>) {
    for stroke in strokes.split('|') {
        let mut points: Vec<(f32, f32)> = Vec::new();
        for token in stroke.split_whitespace() {
            let (kind, body) = match token.chars().next() {
                Some('a') => ('a', &token[1..]),
                Some('e') => ('e', &token[1..]),
                _ => ('p', token),
            };
            let n: Vec<f32> = body.split(',').filter_map(|v| v.parse().ok()).collect();
            match (kind, n.as_slice()) {
                ('p', [x, y]) => points.push((x + dx, y + dy)),
                ('a', [cx, cy, r, a0, a1]) => arc(&mut points, cx + dx, cy + dy, *r, *r, *a0, *a1),
                ('e', [cx, cy, rx, ry, a0, a1]) => arc(&mut points, cx + dx, cy + dy, *rx, *ry, *a0, *a1),
                _ => debug_assert!(false, "bad stroke token {token}"),
            }
        }
        if !points.is_empty() {
            out.push(points);
        }
    }
}

fn arc(points: &mut Vec<(f32, f32)>, cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32) {
    let steps = ((a1 - a0).abs() / 9.0).ceil().max(2.0) as usize;
    for i in 0..=steps {
        let a = (a0 + (a1 - a0) * i as f32 / steps as f32).to_radians();
        points.push((cx + rx * a.cos(), cy + ry * a.sin()));
    }
}

fn base_glyph(c: char) -> Option<Glyph> {
    let (_, width, strokes) = GLYPHS.iter().find(|g| g.0 == c)?;
    let mut parsed = Vec::new();
    parse(strokes, 0.0, 0.0, &mut parsed);
    Some(Glyph { width: *width, strokes: parsed })
}

fn build_glyph(c: char) -> Option<Glyph> {
    if let Some(g) = base_glyph(c) {
        return Some(g);
    }
    let entry = COMPOSED.split_whitespace().find(|e| e.starts_with(c))?;
    let mut chars = entry.chars().skip(1);
    let (base, code) = (chars.next()?, chars.next()?);
    let mut g = base_glyph(base)?;
    let (strokes, below) = mark(code)?;
    if g.width < 3.2 {
        // Give a narrow letter room for its mark.
        let shift = (3.2 - g.width) / 2.0;
        g.strokes.iter_mut().flatten().for_each(|p| p.0 += shift);
        g.width = 3.2;
    }
    let top = if base.is_uppercase() { 11.3 } else { 8.4 };
    parse(strokes, g.width / 2.0, if below { 0.0 } else { top }, &mut g.strokes);
    Some(g)
}

thread_local! {
    static GLYPH_CACHE: RefCell<HashMap<u32, Option<Rc<Glyph>>>> = RefCell::new(HashMap::new());
    static MASK_CACHE: RefCell<HashMap<(u32, u32, u32), Rc<Mask>>> = RefCell::new(HashMap::new());
}

const ICON_BASE: u32 = 0x20_0000;

fn glyph(id: u32) -> Option<Rc<Glyph>> {
    GLYPH_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                if id >= ICON_BASE {
                    None
                } else {
                    char::from_u32(id).and_then(build_glyph).map(Rc::new)
                }
            })
            .clone()
    })
}

/// True when every character of the text has a glyph here; otherwise the caller should
/// draw the whole text with the system's font, so one legend never mixes two faces.
pub fn covers(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| glyph(c as u32).is_some())
}

/// Width of the text when its capitals are `size` pixels tall.
pub fn width(text: &str, size: f32) -> f32 {
    let unit = size / 10.0;
    let mut w = 0.0;
    let mut n = 0;
    for c in text.chars() {
        if let Some(g) = glyph(c as u32) {
            w += g.width;
            n += 1;
        }
    }
    (w + GAP * (n as f32 - 1.0).max(0.0)) * unit
}

// The mask of a glyph reaches this far beyond its box, in grid units.
const LEFT: f32 = 2.0;
const ABOVE: f32 = 14.2;
const BELOW: f32 = 4.0;

fn rasterise(strokes: &[Vec<(f32, f32)>], glyph_w: f32, unit: f32, stroke: f32) -> Mask {
    let pad = 2.0;
    let w = ((glyph_w + 2.0 * LEFT) * unit + 2.0 * pad).ceil() as usize;
    let h = ((ABOVE + BELOW) * unit + 2.0 * pad).ceil() as usize;
    let lines: Vec<Vec<Point>> = strokes
        .iter()
        .map(|s| s.iter().map(|(x, y)| pt((x + LEFT) * unit + pad, (ABOVE - y) * unit + pad)).collect())
        .collect();
    let half = stroke / 2.0;
    let mut data = vec![0u8; w * h];
    for line in &lines {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in line {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let reach = half + 1.0;
        let (ix0, iy0) = (((x0 - reach).floor().max(0.0)) as usize, ((y0 - reach).floor().max(0.0)) as usize);
        let (ix1, iy1) = (((x1 + reach).ceil() as usize).min(w), ((y1 + reach).ceil() as usize).min(h));
        for y in iy0..iy1 {
            for x in ix0..ix1 {
                let d = distance_to_polyline(line, x as f32 + 0.5, y as f32 + 0.5);
                let v = ((0.5 + half - d).clamp(0.0, 1.0) * 255.0) as u8;
                let cell = &mut data[y * w + x];
                *cell = (*cell).max(v);
            }
        }
    }
    Mask { w, h, data }
}

fn mask_for(id: u32, glyph_w: f32, unit: f32, stroke: f32, strokes: impl FnOnce() -> Vec<Vec<(f32, f32)>>) -> Rc<Mask> {
    let key = (id, (unit * 64.0) as u32, (stroke * 16.0) as u32);
    MASK_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 4000 {
            cache.clear();
        }
        cache.entry(key).or_insert_with(|| Rc::new(rasterise(&strokes(), glyph_w, unit, stroke))).clone()
    })
}

/// Draws text with its left edge at `x` and its baseline at `baseline`, capitals `size`
/// pixels tall. `weight` is the stroke width as a fraction of the size.
pub fn draw(p: &mut Pixmap, text: &str, x: f32, baseline: f32, size: f32, weight: f32, color: Color, clip: Rect) {
    let unit = size / 10.0;
    let stroke = (size * weight).max(1.0);
    let mut pen = x;
    for c in text.chars() {
        let Some(g) = glyph(c as u32) else { continue };
        if !g.strokes.is_empty() {
            let m = mask_for(c as u32, g.width, unit, stroke, || g.strokes.clone());
            let left = (pen - LEFT * unit - 2.0).round() as i32;
            let top = (baseline - ABOVE * unit - 2.0).round() as i32;
            p.mask(left, top, &m, color, clip);
        }
        pen += (g.width + GAP) * unit;
    }
}

/// Draws an icon centred in a square of `size` pixels at (x, y).
pub fn draw_icon(p: &mut Pixmap, icon: Icon, x: f32, y: f32, size: f32, weight: f32, color: Color, clip: Rect) {
    let unit = size / 10.0;
    let stroke = (size * weight).max(1.0);
    let id = ICON_BASE + icon as u32;
    let m = mask_for(id, 10.0, unit, stroke, || {
        let mut parsed = Vec::new();
        parse(&icon.strokes(), 0.0, 0.0, &mut parsed);
        parsed
    });
    // The icon grid runs 0..10 upward from the bottom of the square.
    let left = (x - LEFT * unit - 2.0).round() as i32;
    let top = (y + size - ABOVE * unit - 2.0).round() as i32;
    p.mask(left, top, &m, color, clip);
}

/// Every character with a glyph, for the specimen sheet.
pub fn repertoire() -> String {
    let mut s: String = GLYPHS.iter().map(|g| g.0).filter(|c| *c != ' ').collect();
    for entry in COMPOSED.split_whitespace() {
        s.extend(entry.chars().next());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_parses() {
        for (c, _, strokes) in GLYPHS {
            let mut out = Vec::new();
            parse(strokes, 0.0, 0.0, &mut out);
            assert!(*c == ' ' || !out.is_empty(), "{c} has no strokes");
            for s in &out {
                for (x, y) in s {
                    assert!(*x > -LEFT && *y > -BELOW && *y < ABOVE, "{c} leaves its box at {x},{y}");
                }
            }
        }
        for entry in COMPOSED.split_whitespace() {
            let c = entry.chars().next().unwrap();
            assert!(build_glyph(c).is_some(), "{c} does not compose");
        }
        assert!(covers("Caps Lock"));
        assert!(covers("Ğ"));
        assert!(!covers("語"));
        assert!(width("AB", 10.0) > width("A", 10.0));
    }
}
