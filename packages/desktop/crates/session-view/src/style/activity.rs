//! Activity geometry shared by the projection, virtual height estimates and mounted rows.

use rune::{Color, El, Icon, icon};
use rune_theme_opencode::icons;

use crate::TimelineHost;
use crate::palette::Pal;
use crate::timeline::rhythm::{L, M, S};

const S_COMPACT: f32 = 4.0;
const M_COMPACT: f32 = 14.0;
const L_COMPACT: f32 = 22.0;
const ICON: f32 = 13.0;

static WRENCH: Icon = Icon::svg(
    "activity-wrench",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"><path d="M14 4.5a4 4 0 0 1-5 5l-4.6 4.6a1.77 1.77 0 0 1-2.5-2.5L6.5 7a4 4 0 0 1 5-5L9 4.5 11.5 7Z"/></svg>"#,
);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Rows {
    pub tiles: bool,
    pub compact: bool,
}

thread_local! {
    static CURRENT: std::cell::Cell<Rows> = const { std::cell::Cell::new(Rows { tiles: false, compact: false }) };
}

impl Rows {
    /// The host's rows; also remembered for host-erased (`&dyn …Ops`) paths ([`Rows::current`]).
    pub fn of(s: &impl TimelineHost) -> Self {
        // A 22 pt tile cannot fit a 21 pt compact trigger.
        let compact = s.compact_activity_rows();
        let rows = Self { tiles: !compact && s.timeline_tiles(), compact };
        CURRENT.set(rows);
        rows
    }

    /// The rows of the host last seen by [`Rows::of`] (every timeline build syncs it first).
    pub fn current() -> Self { CURRENT.get() }

    pub fn height(self) -> f32 { if self.compact { 21.0 } else { 28.0 } }
    pub fn inset(self) -> f32 { (self.height() - 16.0) * 0.5 }
    pub fn medium(self) -> f32 { if self.compact { M_COMPACT } else { M } }
    pub fn large(self) -> f32 { if self.compact { L_COMPACT } else { L } }
    pub fn lead(self) -> f32 { self.large() - self.medium() }

    // Compact spacing is between trigger boxes: subtracting two 2.5 pt insets
    // from a 4 pt gap would overlap them. Standard spacing is text-to-text.
    pub fn step_gap(self, foot: f32, head: f32) -> f32 {
        if self.compact { S_COMPACT } else { (S - foot - head).max(0.0) }
    }

    pub fn stride(self) -> f32 { self.height() + self.step_gap(self.inset(), self.inset()) }
    pub fn header_pad(self) -> f32 { self.step_gap(self.inset(), 0.0) }
    pub fn sticky_trim(self) -> f32 { self.header_pad() - self.step_gap(self.inset(), self.inset()) }
    pub fn icon_width(self) -> f32 { if self.compact { ICON + 6.0 } else { 0.0 } }

    pub fn ink(self, p: &Pal, failed: bool) -> Color {
        if !self.compact { p.text } else if failed { p.danger } else { p.muted }
    }

    pub fn icon(self, p: &Pal, name: &str, failed: bool) -> Option<El> {
        if !self.compact { return None; }
        let glyph = match name {
            _ if failed => &icons::WARNING,
            "reasoning" => &icons::BRAIN,
            "read" => &icons::EYE,
            "edit" | "write" | "patch" | "apply_patch" | "multiedit" => &icons::PENCIL_LINE,
            "bash" | "shell" | "execute" => &icons::TERMINAL,
            "grep" | "glob" | "search" | "websearch" | "web-search" => &icons::MAGNIFYING_GLASS,
            "subagent" | "task" | "agent" => &icons::BRANCH,
            _ => &WRENCH,
        };
        Some(icon(glyph, ICON).key("activity-icon").color(self.ink(p, failed)))
    }
}
