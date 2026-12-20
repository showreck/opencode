//! Multiplayer chat: another human's prompt (left-aligned, tinted, `[avatar] Name` above it),
//! `@person` mention pills and synced emoji reactions under prompts.
//!
//! Hosts opt in through [`TimelineHost::message_author`], [`TimelineHost::message_reactions`],
//! [`TimelineHost::mention_tint`], [`TimelineHost::can_react`] and [`TimelineHost::react`]. Every
//! default is `None`/empty/`false`, so a single-player host renders exactly as before. Hosts fold
//! their author and reaction state into [`TimelineHost::user_status_version`].

use std::ops::Range;

use rune::{Color, El, Icon, PillStyle, TextStyle, Tx, el, row, text};

use crate::TimelineHost;
use crate::palette::Pal;
use crate::style::INSTANT;

/// The quick-react set, in picker order.
pub const EMOJI: [&str; 5] = ["👍", "🚀", "❤️", "👀", "🔥"];
const NAME: TextStyle = TextStyle::new(12.0, 600.0).lh(16.0);
const CHIP: TextStyle = TextStyle::new(12.0, 520.0).lh(16.0);
const AVATAR_INK: u32 = 0x0b1114;

/// Another human who wrote a prompt: the name above the bubble and the [`tint`] it wears.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Author {
    pub name: String,
    pub tint: u8,
}

/// One emoji under a prompt: how many people chose it and whether the viewer is one of them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reaction {
    pub emoji: String,
    pub count: usize,
    pub mine: bool,
}

static DOT: Icon = Icon {
    name: "person-dot",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="4.5" fill="currentColor"/>"#,
};

/// A person's colours `[avatar disc, bubble fill, bubble ink, mention ink]`: `0` gold, `1` deep
/// ocean teal, anything else warm amber.
pub fn tint(dark: bool, tint: u8) -> [Color; 4] {
    let hex = match (tint.min(2), dark) {
        (0, true) => [0xd4a72c, 0x3a3112, 0xf8efcf, 0xf0cf6a],
        (0, false) => [0xc39320, 0xf5ebc8, 0x3a2c06, 0x8a6510],
        (1, true) => [0x3ba0c4, 0x134357, 0xeaf6fc, 0x86cfe8],
        (1, false) => [0x2a86a8, 0xdceff7, 0x0c3547, 0x1d6b88],
        (_, true) => [0xc07a3e, 0x4a2c18, 0xfbeadc, 0xe8ab78],
        (_, false) => [0xb86a2c, 0xf6e2d0, 0x48250c, 0x8f4c1a],
    };
    hex.map(Color::srgb)
}

/// A round initial avatar `d` points wide, ringed 1 pt in `ring` so overlapping discs stay crisp.
pub fn avatar(dark: bool, name: &str, tint_: u8, d: f32, ring: Color) -> El {
    let initial: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
    let font = TextStyle::new((d * 0.5).round(), 700.0).lh(d);
    el().size(d, d)
        .radius(d / 2.0)
        .center()
        .fill(tint(dark, tint_)[0])
        .border(1.0, ring)
        .a11y_hidden()
        .child(text(initial).font(font).color(Color::srgb(AVATAR_INK)))
}

/// Overlapping avatars (each tucked 30% under the previous one), e.g. a shared thread's people.
pub fn stack(dark: bool, people: &[(String, u8)], d: f32, ring: Color) -> El {
    let lap = |i: usize| if i == 0 { 0.0 } else { -(d * 0.3).round() };
    let discs = people.iter().enumerate().map(|(i, (n, t))| avatar(dark, n, *t, d, ring).ml(lap(i)));
    row().center_y().children(discs)
}

/// `[avatar] Name` over another human's bubble.
pub(crate) fn header(p: &Pal, a: &Author) -> El {
    row().key("author")
        .gap(6.0)
        .center_y()
        .mb(4.0)
        .child(avatar(p.dark, &a.name, a.tint, 18.0, p.bg_base))
        .child(text(a.name.clone()).font(NAME).color(p.muted))
}

/// A `@person` mention pill: the person's tint at low alpha behind their ink, led by a dot.
pub fn mention_style(p: &Pal, tint_: u8) -> PillStyle {
    let [disc, _, _, ink] = tint(p.dark, tint_);
    PillStyle::new().bg(disc.alpha(0.2)).fg(ink).icon(&DOT).radius(5.0).pad_x(4.0).margin_x(0.0)
}

/// `@Name` ranges in `text` the host knows as people, outside `taken` (other badges).
pub(crate) fn people(
    mention_tint: &dyn Fn(&str) -> Option<u8>,
    p: &Pal,
    text: &str,
    taken: &[Range<usize>],
) -> Vec<(Range<usize>, PillStyle)> {
    let word = |c: char| c.is_alphanumeric();
    let mut out = Vec::new();
    for (i, _) in text.match_indices('@') {
        let rest = &text[i + 1..];
        let end = i + 1 + rest.find(|c: char| !word(c)).unwrap_or(rest.len());
        let free = !taken.iter().any(|r| r.start < end && i < r.end);
        let lead = text[..i].chars().next_back().is_none_or(|c| !word(c));
        if end > i + 1 && free && lead && let Some(t) = mention_tint(&text[i + 1..end]) {
            out.push((i..end, mention_style(p, t)));
        }
    }
    out
}

fn open_key(id: &str) -> String {
    format!("react:{id}")
}

/// Whether prompt `id`'s quick-react bar is open (it then stays shown without hover).
pub(crate) fn is_open<S: TimelineHost>(s: &S, id: &str) -> bool {
    s.can_react(id) && s.expanded().contains(&open_key(id))
}

/// The prompt's actions are pinned open (host menu or quick-react bar): its row skips the memos.
pub(crate) fn menu_open<S: TimelineHost>(s: &S, id: &str) -> bool {
    s.user_menu_open_on(id) || is_open(s, id)
}

fn chip<S: TimelineHost>(p: &Pal, at: (&str, &str), emoji: &str, count: Option<(usize, bool)>, live: bool) -> El {
    let mine = count.is_some_and(|(_, m)| m);
    let label = match count {
        Some((n, _)) => format!("{emoji} {n}"),
        None => emoji.to_owned(),
    };
    let mut c = row()
        .key(format!("react-{emoji}"))
        .h(20.0)
        .px(if count.is_some() { 7.0 } else { 4.0 })
        .center_y()
        .radius(10.0)
        .child(text(label).font(CHIP).color(if mine { p.text } else { p.muted }));
    if count.is_some() {
        c = c.fill(if mine { p.accent.alpha(0.18) } else { p.text.alpha(0.06) });
        if mine {
            c = c.border(1.0, p.accent.alpha(0.45));
        }
    }
    if !live {
        return c;
    }
    let ((session, id), emoji) = ((at.0.to_owned(), at.1.to_owned()), emoji.to_owned());
    c.role("button")
        .label(format!("React {emoji}"))
        .hover(p.hover)
        .press(p.pressed)
        .hover_motion(INSTANT, INSTANT)
        .on_press(move |s: &mut S, tx: &mut Tx| {
            s.expanded_mut().remove_for(Some(&session), &open_key(&id));
            s.react(&id, &emoji, tx);
        })
}

/// The prompt's reaction pills (`🚀 2`), each toggling the viewer's own reaction; `None` without.
pub(crate) fn pills<S: TimelineHost>(s: &S, p: &Pal, at: (&str, &str), left: bool) -> Option<El> {
    let id = at.1;
    let list = s.message_reactions(id);
    if list.is_empty() {
        return None;
    }
    let live = s.can_react(id);
    let chips = list.iter().map(|r| chip::<S>(p, at, &r.emoji, Some((r.count, r.mine)), live));
    let r = row().key("reactions").gap(4.0).mt(4.0).children(chips);
    Some(if left { r.self_start() } else { r.self_end() })
}

/// The prompt's footer actions plus a smiley toggling the five-emoji quick bar (session-scoped,
/// so hosts that memoize on `Disclosures::session_stamp` see it open).
pub(crate) fn with_picker<S: TimelineHost>(s: &S, p: &Pal, at: (&str, &str), menu: Option<El>) -> Option<El> {
    let (session, id) = (at.0.to_owned(), at.1);
    if !s.can_react(id) {
        return menu;
    }
    let (open, key) = (is_open(s, id), open_key(id));
    let toggle = crate::timeline::user_action_button(p, format!("react-open-{id}"), "Add reaction");
    let toggle = if open { toggle.fill(p.pressed) } else { toggle };
    let toggle = toggle
        .child(text("☺").font(CHIP).color(p.icon_muted))
        .on_press(move |s: &mut S, _tx: &mut Tx| {
            if !s.expanded_mut().remove_for(Some(&session), &key) {
                s.expanded_mut().insert_for(Some(&session), key.clone());
            }
        });
    let quick = open.then(|| row().key("react-quick").gap(2.0).children(EMOJI.map(|e| chip::<S>(p, at, e, None, true))));
    Some(row().gap(2.0).center_y().children(menu).child(toggle).children(quick))
}
