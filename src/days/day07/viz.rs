//! Day 7 visualization: pinning names to the plane one line at a time.
//!
//! The lines tie names into two separate groups, one holding SHOVEL (part 1)
//! and one holding X (part 2), far apart on the plane. Each group gets its own
//! panel, zoomed to fit. Every name the full system pins down has a faint
//! ghost dot at its final spot.
//!
//! The lines are fed to the solver's elimination step in input order. After
//! each one, any name whose row is down to a single unknown lights up: green
//! if its own `at` line pinned it, blue if elimination did, white for the
//! frame it was pinned in. Once every name in a line is pinned, the line is
//! drawn: `between` as the segment joining its two ends, an offset as the
//! segment from its base name.
//!
//! The right column logs the latest lines with how many names each pinned.
//! The bar under the panels splits every name into pinned by `at`, pinned by
//! elimination, linked (mentioned but still free) and not seen yet. The run
//! pauses when SHOVEL or X is pinned, and ends by marking both with the line
//! that places them.

use std::collections::HashMap;
use std::fs::File;
use std::ops::Range;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};
use crate::utils;

use super::{Frac, Row, eliminate, read_constraints};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const SOLVED: u8 = 4;
const ACCENT: u8 = 5;
const ANCHOR: u8 = 6;
const BAD: u8 = 7;
const LINK: u8 = 8;
const GHOST: u8 = 9;
const LINK_HI: u8 = 10;
const LINKED: u8 = 11;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 15;
const PALETTE_LEN: usize = 16;

const W: usize = 728;
const H: usize = 416;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;
/// Top of the drawing area under the header.
const TOP: usize = 48;

// Left: one square panel per group, then the name counts.
const PANEL: usize = 184;
const PANEL_GAP: usize = 16;
const PANEL_Y: usize = TOP + 18;
const PANEL_PAD: f64 = 10.0;
const LEFT_W: usize = 2 * PANEL + PANEL_GAP;
const BAR_Y: usize = PANEL_Y + PANEL + 24;
const LEGEND_Y: usize = BAR_Y + 20;
const LEGEND_ROW: usize = 18;

// Right: the line log.
const RX: usize = MARGIN + LEFT_W + 24;
const RW: usize = W - MARGIN - RX;
const LOG_Y: usize = TOP + 22;
const LOG_ROW: usize = 14;
const LOG: usize = (H - FOOTER - 8 - LOG_Y) / LOG_ROW;

/// Lines shown one per frame before the run speeds up.
const SLOW_LINES: usize = 8;
/// Lines per frame after that.
const FAST_BATCH: usize = 10;

/// Names whose positions parts 1 and 2 ask for.
const TARGETS: [&str; 2] = ["SHOVEL", "X"];

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    validate(input)?;
    let story = Story::new(input);
    let panels = Panels::new(&story);
    let mut enc = Writer::new(out)?;
    run(&story, &panels, &mut enc)
}

/// Check every line has one of the three forms so the solver's parser cannot panic.
fn validate(input: &str) -> Result<(), String> {
    let lines = utils::lines(input);
    if lines.iter().all(|l| l.trim().is_empty()) {
        return Err("empty input".into());
    }
    for line in lines {
        let bad = || format!("bad line {line:?}: expected 'N is at x,y', 'N is between A and B' or 'N is dx,dy from A'");
        let (name, rest) = line.split_once(" is ").ok_or_else(bad)?;
        let point = |s: &str| -> Result<(), String> {
            let (x, y) = s.split_once(',').ok_or_else(bad)?;
            x.parse::<i64>().map_err(|_| bad())?;
            y.parse::<i64>().map_err(|_| bad())?;
            Ok(())
        };
        let mut names = vec![name];
        if let Some(coords) = rest.strip_prefix("at ") {
            point(coords)?;
        } else if let Some(ends) = rest.strip_prefix("between ") {
            let (a, b) = ends.split_once(" and ").ok_or_else(bad)?;
            names.extend([a, b]);
        } else {
            let (delta, from) = rest.split_once(" from ").ok_or_else(bad)?;
            point(delta)?;
            names.push(from);
        }
        if names.iter().any(|n| n.is_empty() || n.contains(' ')) {
            return Err(bad());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    At,
    Between,
    From,
}

/// One input line: its text, form and the names it mentions, subject first.
struct Line {
    text: String,
    kind: Kind,
    names: Vec<usize>,
}

/// Everything the frames need, worked out up front by running the solver's
/// elimination one line at a time.
struct Story {
    lines: Vec<Line>,
    names: Vec<String>,
    /// Line after which each name is pinned.
    pinned_at: Vec<Option<usize>>,
    /// Line that first mentions each name.
    seen_at: Vec<usize>,
    /// Pinned by its own `at` line rather than by elimination.
    anchor: Vec<bool>,
    /// Pinned position, for drawing.
    pos: Vec<Option<(f64, f64)>>,
    /// Exact pinned position, for the answers.
    exact: Vec<Option<[Frac; 2]>>,
    /// Names each line pinned.
    gained: Vec<Vec<usize>>,
    /// First line that contradicts the ones before it.
    broken: Option<usize>,
}

impl Story {
    fn new(input: &str) -> Self {
        let (ids, rows) = read_constraints(input);
        let mut names = vec![String::new(); ids.len()];
        for (name, &id) in &ids {
            names[id] = name.clone();
        }
        let lines: Vec<Line> = utils::lines(input).iter().map(|l| Line::parse(l, &ids)).collect();

        let n = names.len();
        let mut seen_at = vec![usize::MAX; n];
        for (i, line) in lines.iter().enumerate() {
            for &k in &line.names {
                seen_at[k] = seen_at[k].min(i);
            }
        }

        let mut st = Story {
            gained: vec![Vec::new(); lines.len()],
            lines,
            names,
            pinned_at: vec![None; n],
            seen_at,
            anchor: vec![false; n],
            pos: vec![None; n],
            exact: vec![None; n],
            broken: None,
        };
        let mut pivots: HashMap<usize, Row> = HashMap::new();
        for (i, row) in rows.into_iter().enumerate() {
            if !eliminate(&mut pivots, row) {
                st.broken = Some(i);
                break;
            }
            // A pinned row has one unknown left, so nothing later can un-pin it.
            let mut fresh: Vec<usize> = pivots
                .iter()
                .filter(|&(&k, r)| r.coef.len() == 1 && st.pinned_at[k].is_none())
                .map(|(&k, _)| k)
                .collect();
            fresh.sort_unstable();
            for &k in &fresh {
                let rhs = pivots[&k].rhs;
                st.pinned_at[k] = Some(i);
                st.exact[k] = Some(rhs);
                st.pos[k] = Some((to_f64(rhs[0]), to_f64(rhs[1])));
                let line = &st.lines[i];
                st.anchor[k] = line.kind == Kind::At && line.names[0] == k;
            }
            st.gained[i] = fresh;
        }
        st
    }

    fn id(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    fn pinned(&self, k: usize, upto: usize) -> bool {
        self.pinned_at[k].is_some_and(|i| i < upto)
    }

    /// Position of a name as the solver's answer formats it, if it is a whole point.
    fn answer(&self, k: usize) -> Option<String> {
        let [x, y] = self.exact[k]?;
        (x.d == 1 && y.d == 1).then(|| format!("{},{}", x.n, y.n))
    }

    /// Groups of names tied together by some line, as a group index per name.
    fn groups(&self) -> Vec<usize> {
        let mut parent: Vec<usize> = (0..self.names.len()).collect();
        fn root(parent: &mut [usize], mut k: usize) -> usize {
            while parent[k] != k {
                parent[k] = parent[parent[k]];
                k = parent[k];
            }
            k
        }
        for line in &self.lines {
            for &k in &line.names[1..] {
                let (a, b) = (root(&mut parent, line.names[0]), root(&mut parent, k));
                parent[a] = b;
            }
        }
        (0..self.names.len()).map(|k| root(&mut parent, k)).collect()
    }
}

impl Line {
    fn parse(line: &str, ids: &HashMap<String, usize>) -> Self {
        let (name, rest) = line.split_once(" is ").expect("validated");
        let id = |s: &str| ids[s];
        let (kind, names) = if rest.starts_with("at ") {
            (Kind::At, vec![id(name)])
        } else if let Some(ends) = rest.strip_prefix("between ") {
            let (a, b) = ends.split_once(" and ").expect("validated");
            (Kind::Between, vec![id(name), id(a), id(b)])
        } else {
            let (_, from) = rest.split_once(" from ").expect("validated");
            (Kind::From, vec![id(name), id(from)])
        };
        Line { text: line.to_uppercase(), kind, names }
    }

    /// The segment drawn once every name is pinned: between the two ends of a
    /// `between`, or from the base to the subject of an offset.
    fn segment(&self) -> Option<(usize, usize)> {
        match self.kind {
            Kind::At => None,
            Kind::Between => Some((self.names[1], self.names[2])),
            Kind::From => Some((self.names[1], self.names[0])),
        }
    }
}

fn to_f64(f: Frac) -> f64 {
    f.n as f64 / f.d as f64
}

/// One square panel showing one group: puzzle coordinates to pixels, x across,
/// y down, same scale on both axes.
struct Panel {
    x: usize,
    title: String,
    min: (f64, f64),
    scale: f64,
    origin: (f64, f64),
}

impl Panel {
    fn new(x: usize, title: String, points: impl Iterator<Item = (f64, f64)>) -> Self {
        let (mut min, mut max) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (px, py) in points {
            min = (min.0.min(px), min.1.min(py));
            max = (max.0.max(px), max.1.max(py));
        }
        if min.0 > max.0 {
            (min, max) = ((0.0, 0.0), (1.0, 1.0));
        }
        let span = ((max.0 - min.0).max(1.0), (max.1 - min.1).max(1.0));
        let room = PANEL as f64 - 2.0 * PANEL_PAD;
        let scale = (room / span.0).min(room / span.1);
        let origin = (
            x as f64 + (PANEL as f64 - span.0 * scale) / 2.0,
            PANEL_Y as f64 + (PANEL as f64 - span.1 * scale) / 2.0,
        );
        Panel { x, title, min, scale, origin }
    }

    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.origin.0 + (x - self.min.0) * self.scale,
            self.origin.1 + (y - self.min.1) * self.scale,
        )
    }
}

/// Two panels: the groups holding SHOVEL and X, or the largest groups left
/// over when a target is missing or both share one group.
struct Panels {
    list: Vec<Panel>,
    /// Panel each name is drawn in, if any.
    of: Vec<Option<usize>>,
}

impl Panels {
    fn new(story: &Story) -> Self {
        let group = story.groups();
        let mut size: HashMap<usize, usize> = HashMap::new();
        for &g in &group {
            *size.entry(g).or_default() += 1;
        }
        let mut by_size: Vec<usize> = size.keys().copied().collect();
        by_size.sort_by_key(|g| (std::cmp::Reverse(size[g]), *g));

        let mut picked: Vec<(usize, Option<&str>)> = Vec::new();
        for name in TARGETS {
            if let Some(k) = story.id(name)
                && picked.iter().all(|&(g, _)| g != group[k])
            {
                picked.push((group[k], Some(name)));
            }
        }
        for g in by_size {
            if picked.len() < 2 && picked.iter().all(|&(p, _)| p != g) {
                picked.push((g, None));
            }
        }

        let mut of = vec![None; story.names.len()];
        let mut list = Vec::new();
        for (i, &(g, name)) in picked.iter().enumerate() {
            let x = MARGIN + i * (PANEL + PANEL_GAP);
            let title = match name {
                Some(name) => format!("{name} GROUP, {} NAMES", size[&g]),
                None => format!("GROUP OF {} NAMES", size[&g]),
            };
            let members = (0..group.len()).filter(|&k| group[k] == g);
            list.push(Panel::new(x, title, members.clone().filter_map(|k| story.pos[k])));
            for k in members {
                of[k] = Some(i);
            }
        }
        Panels { list, of }
    }

    /// Pixel position of a pinned name, if it is in a panel.
    fn at(&self, story: &Story, k: usize) -> Option<(f64, f64)> {
        Some(self.list[self.of[k]?].at(story.pos[k]?))
    }
}

/// What one frame shows.
struct State<'a> {
    /// Lines `..upto` have been read.
    upto: usize,
    /// Lines read in this frame.
    fresh: Range<usize>,
    caption: &'a str,
    /// Targets to highlight with the line that places them.
    spotlight: &'a [usize],
}

fn run(story: &Story, panels: &Panels, enc: &mut Writer) -> Result<(), String> {
    let total = story.broken.map_or(story.lines.len(), |i| i + 1);
    let targets: Vec<Option<usize>> = TARGETS.iter().map(|name| story.id(name)).collect();
    let frame = |st: &State| draw(story, panels, &targets, st);
    let idle = |upto, caption| State { upto, fresh: upto..upto, caption, spotlight: &[] };

    let intro = format!("{} NAMES, {} LINES", story.names.len(), story.lines.len());
    enc.write(frame(&idle(0, &intro)), 150)?;

    let mut i = 0;
    while i < total {
        let (batch, delay) = if i < SLOW_LINES { (1, 22) } else { (FAST_BATCH, 5) };
        let mut end = (i + batch).min(total);
        // End the batch on the line that pins a target, so the pause lines up.
        if let Some(j) = (i..end).find(|&j| targets.iter().flatten().any(|t| story.gained[j].contains(t))) {
            end = j + 1;
        }
        let st = State { upto: end, fresh: i..end, caption: "ELIMINATE, ONE LINE AT A TIME", spotlight: &[] };
        enc.write(frame(&st), delay)?;

        for (t, name) in targets.iter().zip(TARGETS) {
            if let Some(t) = *t
                && story.pinned_at[t] == Some(end - 1)
            {
                let at = story.answer(t).unwrap_or_else(|| "A FRACTION".into());
                let caption = format!("{name} PINNED AT {at}");
                let st = State { upto: end, fresh: i..end, caption: &caption, spotlight: &[t] };
                enc.write(frame(&st), 150)?;
            }
        }
        i = end;
    }

    if let Some(b) = story.broken {
        let caption = format!("LINE {} CONTRADICTS THE ONES BEFORE", b + 1);
        return enc.write(frame(&idle(total, &caption)), 400);
    }
    enc.write(frame(&idle(total, "ALL LINES READ")), 100)?;

    let mut shown = Vec::new();
    for (t, name) in targets.iter().zip(TARGETS) {
        let Some(t) = *t else { continue };
        let caption = match story.answer(t) {
            Some(at) => format!("{name} AT {at}"),
            None => format!("{name} IS NOT PINNED"),
        };
        if story.pos[t].is_some() {
            shown.push(t);
        }
        let st = State { upto: total, fresh: total..total, caption: &caption, spotlight: &shown };
        enc.write(frame(&st), 200)?;
    }
    let st = State { upto: total, fresh: total..total, caption: "SHOVEL AND X", spotlight: &shown };
    enc.write(frame(&st), 300)
}

fn draw(story: &Story, panels: &Panels, targets: &[Option<usize>], st: &State) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    let upto = st.upto;
    let n = story.names.len();
    let fresh_name = |k: usize| story.pinned_at[k].is_some_and(|i| st.fresh.contains(&i));

    for p in &panels.list {
        outline(&mut px, p.x, PANEL_Y, PANEL, PANEL, FRAME);
        text(&mut px, p.x, PANEL_Y - 14, &p.title, MUTED, SMALL);
    }

    // Ghosts: where every name the full system pins will end up.
    for k in (0..n).filter(|&k| !story.pinned(k, upto)) {
        if let Some(p) = panels.at(story, k) {
            dot(&mut px, p, 1, GHOST);
        }
    }

    // Lines whose names are all pinned.
    for (j, line) in story.lines[..upto].iter().enumerate() {
        let Some((a, b)) = line.segment() else { continue };
        if !line.names.iter().all(|&k| story.pinned(k, upto)) {
            continue;
        }
        let hot = st.fresh.contains(&j) || line.names.iter().any(|&k| fresh_name(k));
        if let (Some(p), Some(q)) = (panels.at(story, a), panels.at(story, b)) {
            line_px(&mut px, p.0, p.1, q.0, q.1, if hot { LINK_HI } else { LINK });
        }
    }

    for k in (0..n).filter(|&k| story.pinned(k, upto)) {
        let Some(p) = panels.at(story, k) else { continue };
        if fresh_name(k) {
            continue;
        }
        dot(&mut px, p, 1, if story.anchor[k] { ANCHOR } else { SOLVED });
    }
    for k in (0..n).filter(|&k| story.pinned(k, upto) && fresh_name(k)) {
        if let Some(p) = panels.at(story, k) {
            dot(&mut px, p, 2, TEXT);
        }
    }

    // Spotlit targets: the line that places them, a ring and the name.
    for &t in st.spotlight {
        let (Some(i), Some((cx, cy))) = (panels.of[t], panels.at(story, t)) else { continue };
        for line in story.lines.iter().filter(|l| l.names[0] == t) {
            if let Some((a, b)) = line.segment()
                && let (Some(p), Some(q)) = (panels.at(story, a), panels.at(story, b))
            {
                line_px(&mut px, p.0, p.1, q.0, q.1, ACCENT);
                dot(&mut px, p, 1, ACCENT);
                dot(&mut px, q, 1, ACCENT);
            }
        }
        ring(&mut px, cx, cy, 6.0, 8.0, ACCENT);
        dot(&mut px, (cx, cy), 1, ACCENT);
        let label = &story.names[t];
        let tw = text_w(label, SMALL);
        let x0 = panels.list[i].x;
        let right = cx as usize + 12;
        let lx = if right + tw < x0 + PANEL { right } else { (cx as usize).saturating_sub(12 + tw).max(x0 + 2) };
        let ly = (cy as usize).saturating_sub(5);
        rect(&mut px, lx.saturating_sub(2), ly.saturating_sub(2), tw + 4, 5 * SMALL + 4, BG);
        text(&mut px, lx, ly, label, ACCENT, SMALL);
    }

    draw_log(&mut px, story, st);
    draw_counts(&mut px, story, upto);

    let tw = text_w(st.caption, SMALL);
    text(&mut px, (W - tw) / 2, (HEADER - 5 * SMALL) / 2, st.caption, MUTED, SMALL);

    let known = |t: &Option<usize>| -> Option<(String, u8)> {
        let t = (*t)?;
        story.pinned(t, upto).then(|| (story.answer(t).unwrap_or_else(|| "?".into()), ACCENT))
    };
    header(&mut px, known(&targets[0]), known(&targets[1]));
    let total = story.broken.map_or(story.lines.len(), |i| i + 1);
    progress(&mut px, upto, total);
    px
}

/// The latest lines read, each with how many names it pinned.
fn draw_log(px: &mut [u8], story: &Story, st: &State) {
    let title = format!("LINE {}/{}", st.upto, story.lines.len());
    text(px, RX, TOP, &title, TEXT, SMALL);
    let hint = "+N PINNED";
    text(px, RX + RW - text_w(hint, SMALL), TOP, hint, MUTED, SMALL);

    let start = st.upto.saturating_sub(LOG);
    for (row, j) in (start..st.upto).enumerate() {
        let y = LOG_Y + row * LOG_ROW;
        let line = &story.lines[j];
        let gained = story.gained[j].len();
        let tag = if gained > 0 { format!("+{gained}") } else { String::new() };
        let room = (RW - text_w(&tag, SMALL) - 4 * SMALL) / (4 * SMALL);
        let body: String = if line.text.chars().count() > room {
            line.text.chars().take(room.saturating_sub(1)).chain(['-']).collect()
        } else {
            line.text.clone()
        };
        let fresh = st.fresh.contains(&j);
        let color = if story.broken == Some(j) {
            BAD
        } else if fresh {
            TEXT
        } else {
            MUTED
        };
        text(px, RX, y, &body, color, SMALL);
        if !tag.is_empty() {
            text(px, RX + RW - text_w(&tag, SMALL), y, &tag, if fresh { TEXT } else { SOLVED }, SMALL);
        }
    }
}

/// Stacked bar and legend: how every name stands after `upto` lines.
fn draw_counts(px: &mut [u8], story: &Story, upto: usize) {
    let n = story.names.len();
    let (mut anchors, mut solved, mut linked) = (0, 0, 0);
    for k in 0..n {
        if story.pinned(k, upto) {
            if story.anchor[k] { anchors += 1 } else { solved += 1 }
        } else if story.seen_at[k] < upto {
            linked += 1;
        }
    }
    let unseen = n - anchors - solved - linked;
    let groups = [
        ("PINNED BY AT LINE", anchors, ANCHOR),
        ("PINNED BY ELIMINATION", solved, SOLVED),
        ("LINKED, STILL FREE", linked, LINKED),
        ("NOT SEEN YET", unseen, FRAME),
    ];

    let mut x = MARGIN;
    let mut acc = 0;
    for &(_, count, color) in &groups {
        acc += count;
        let end = MARGIN + LEFT_W * acc / n.max(1);
        rect(px, x, BAR_Y, end - x, 10, color);
        x = end;
    }
    for (row, &(label, count, color)) in groups.iter().enumerate() {
        let y = LEGEND_Y + row * LEGEND_ROW;
        rect(px, MARGIN, y, 10, 10, color);
        text(px, MARGIN + 18, y, label, MUTED, SMALL);
        let c = count.to_string();
        text(px, MARGIN + LEFT_W - text_w(&c, SMALL), y, &c, TEXT, SMALL);
    }
}

/// One-pixel rectangle border.
fn outline(px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
    rect(px, x, y, w, 1, color);
    rect(px, x, y + h - 1, w, 1, color);
    rect(px, x, y, 1, h, color);
    rect(px, x + w - 1, y, 1, h, color);
}

/// Square of side `2 * r + 1` centred on a point.
fn dot(px: &mut [u8], (x, y): (f64, f64), r: usize, color: u8) {
    let (x, y) = (x.round() as usize, y.round() as usize);
    rect(px, x.saturating_sub(r), y.saturating_sub(r), 2 * r + 1, 2 * r + 1, color);
}

/// "P1 x,y" on the left, "P2 x,y" on the right. Muted labels until known.
fn header(px: &mut [u8], p1: Option<(String, u8)>, p2: Option<(String, u8)>) {
    let y = (HEADER - 5 * BIG) / 2;
    let s1 = p1.as_ref().map_or("P1".to_string(), |(v, _)| format!("P1 {v}"));
    text(px, MARGIN, y, &s1, p1.map_or(MUTED, |p| p.1), BIG);
    let s2 = p2.as_ref().map_or("P2".to_string(), |(v, _)| format!("P2 {v}"));
    text(px, W - MARGIN - text_w(&s2, BIG), y, &s2, p2.map_or(MUTED, |p| p.1), BIG);
}

fn progress(px: &mut [u8], done: usize, total: usize) {
    let y = H - FOOTER + 8;
    let w = W - 2 * MARGIN;
    rect(px, MARGIN, y, w, 4, FRAME);
    if let Some(fill) = (w * done.min(total)).checked_div(total) {
        rect(px, MARGIN, y, fill, 4, SOLVED);
    }
}

fn palette() -> Vec<u8> {
    #[rustfmt::skip]
    let base: [[u8; 3]; 12] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x5b, 0x6b, 0x7d], // MUTED
        [0x60, 0xa5, 0xfa], // SOLVED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x4a, 0xde, 0x80], // ANCHOR
        [0xef, 0x44, 0x44], // BAD
        [0x2e, 0x37, 0x42], // LINK
        [0x24, 0x2b, 0x34], // GHOST
        [0x8b, 0x9b, 0xad], // LINK_HI
        [0xa7, 0x8b, 0xfa], // LINKED
    ];
    let mut pal = [[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    pal.concat()
}

fn rect(px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
    for row in y..(y + h).min(H) {
        let start = row * W + x.min(W);
        let end = row * W + (x + w).min(W);
        px[start..end].fill(color);
    }
}

/// Pixels whose centres lie between radius `r0` and `r1` of (`cx`, `cy`).
fn ring(px: &mut [u8], cx: f64, cy: f64, r0: f64, r1: f64, color: u8) {
    let x0 = (cx - r1).floor().max(0.0) as usize;
    let y0 = (cy - r1).floor().max(0.0) as usize;
    let x1 = ((cx + r1).ceil() as usize).min(W - 1);
    let y1 = ((cy + r1).ceil() as usize).min(H - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= r1 * r1 && d2 >= r0 * r0 {
                px[y * W + x] = color;
            }
        }
    }
}

/// Bresenham line between two points, rounded to pixel centres.
fn line_px(px: &mut [u8], x0: f64, y0: f64, x1: f64, y1: f64, color: u8) {
    let (mut x, mut y) = (x0.round() as i64, y0.round() as i64);
    let (xe, ye) = (x1.round() as i64, y1.round() as i64);
    let (dx, dy) = ((xe - x).abs(), -(ye - y).abs());
    let (sx, sy) = (if x < xe { 1 } else { -1 }, if y < ye { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        if (0..W as i64).contains(&x) && (0..H as i64).contains(&y) {
            px[y as usize * W + x as usize] = color;
        }
        if x == xe && y == ye {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Pixel width of `s` in the 3x5 font at `scale`.
fn text_w(s: &str, scale: usize) -> usize {
    (s.chars().count() * 4 * scale).saturating_sub(scale)
}

/// Draw `s` with the 3x5 font at `scale`, top-left at (`x`, `y`).
fn text(px: &mut [u8], x: usize, y: usize, s: &str, color: u8, scale: usize) {
    let char_w = 4 * scale;
    for (n, ch) in s.chars().enumerate() {
        for (r, bits) in glyph(ch).iter().enumerate() {
            for c in 0..3 {
                if bits & (0b100 >> c) != 0 {
                    rect(px, x + n * char_w + c * scale, y + r * scale, scale, scale, color);
                }
            }
        }
    }
}

/// GIF writer that stores each frame as a delta: only the box of pixels that
/// changed since the previous frame, with unchanged pixels left transparent.
struct Writer {
    enc: Encoder<File>,
    /// What the viewer currently shows. `None` before the first frame.
    prev: Option<Vec<u8>>,
}

impl Writer {
    fn new(out: &Path) -> Result<Self, String> {
        let file = File::create(out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
        let mut enc = Encoder::new(file, W as u16, H as u16, &palette()).map_err(|e| e.to_string())?;
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Writer { enc, prev: None })
    }

    fn write(&mut self, px: Vec<u8>, delay: u16) -> Result<(), String> {
        let mut frame = match &self.prev {
            None => Frame::from_indexed_pixels(W as u16, H as u16, px.clone(), None),
            Some(prev) => Self::delta(prev, &px),
        };
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        self.enc.write_frame(&frame).map_err(|e| e.to_string())?;
        self.prev = Some(px);
        Ok(())
    }

    fn delta(prev: &[u8], px: &[u8]) -> Frame<'static> {
        let changed = |i: usize| prev[i] != px[i];
        let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0, 0);
        for y in 0..H {
            for x in 0..W {
                if changed(y * W + x) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        if x0 > x1 {
            // Nothing changed: a 1x1 transparent frame still carries the delay.
            (x0, y0, x1, y1) = (0, 0, 0, 0);
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut sub = Vec::with_capacity(bw * bh);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = y * W + x;
                sub.push(if changed(i) { px[i] } else { CLEAR });
            }
        }
        let mut frame = Frame::from_indexed_pixels(bw as u16, bh as u16, sub, Some(CLEAR));
        frame.left = x0 as u16;
        frame.top = y0 as u16;
        frame
    }
}

/// 3x5 bitmap glyphs, one row per entry, high bit on the left.
fn glyph(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b110, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '?' => [0b111, 0b001, 0b010, 0b000, 0b010],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    #[test]
    fn renders_example() {
        let out = std::env::temp_dir().join("aoc2026-day07-viz-test.gif");
        render(&example(), &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn answer_matches_part1() {
        let input = example();
        let story = Story::new(&input);
        let shovel = story.id("SHOVEL").unwrap();
        assert_eq!(story.answer(shovel).unwrap(), super::super::part1(&input).to_string());
    }

    #[test]
    fn pinning_matches_full_solve() {
        // G and H are only tied to each other, so they never get pinned.
        let story = Story::new(&example());
        for name in ["A", "B", "C", "D", "E", "F", "SHOVEL"] {
            assert!(story.pos[story.id(name).unwrap()].is_some(), "{name}");
        }
        for name in ["G", "H"] {
            assert!(story.pos[story.id(name).unwrap()].is_none(), "{name}");
        }
    }

    #[test]
    fn flags_contradiction() {
        let story = Story::new("A is at 1,1\nA is at 2,2");
        assert_eq!(story.broken, Some(1));
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day07-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("A is near B", &out).is_err());
        assert!(render("A is at 1", &out).is_err());
        assert!(render("A is +1,+2 from", &out).is_err());
        assert!(render("A is between B", &out).is_err());
    }
}
