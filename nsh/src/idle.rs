use nsh_core::prelude::*;

use crate::palette::BACKGROUND;
use crate::palette::FOREGROUND;
use crate::palette::FRAME;
use crate::palette::MONO;
use crate::palette::MUTED;

// ── Constants ────────────────────────────────────────────────────────────────
const COPY_WIDTH: f32 = 459.0;
const STATUS_DOT: AdaptiveColor = AdaptiveColor::rgb(0x85744d, 0xc2a86c);

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn status_line() -> impl IntoElement {
    view()
        .gap(px(12.0))
        .child(view().h(px(1.0)).bg(FRAME))
        .child(
            view()
                .self_start()
                .flex_row()
                .items_center()
                .gap(px(7.0))
                .bg(BACKGROUND)
                .child(view().size(px(8.0)).rounded_full().bg(STATUS_DOT))
                .child(
                    text("search unavailable")
                        .font_family(MONO.family)
                        .text_size(px(10.0))
                        .text_color(MUTED),
                ),
        )
}

pub(crate) fn welcome() -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(27.0))
        .child(
            text("Local semantic search for images and video.")
                .max_w(px(COPY_WIDTH))
                .bg(BACKGROUND)
                .font_family(MONO.family)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(17.5))
                .text_color(FOREGROUND)
                .text_center(),
        )
        .child(
            text("Describe what you remember. Add an image in advanced search to find similar frames.")
                .max_w(px(COPY_WIDTH))
                .bg(BACKGROUND)
                .font_family(MONO.family)
                .text_size(px(11.0))
                .text_color(MUTED)
                .text_center(),
        )
}
