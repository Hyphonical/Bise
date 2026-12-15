use nsh_base::button;
use nsh_base::input;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::palette::BACKGROUND;
use crate::palette::CONTROL;
use crate::palette::FOREGROUND;
use crate::palette::FRAME;
use crate::palette::MONO;
use crate::palette::MUTED;

// ── Constants ────────────────────────────────────────────────────────────────
const ADVANCED: &str = include_str!("../assets/advanced.svg");
const SEARCH: &str = include_str!("../assets/search.svg");
const INDEX: &str = include_str!("../assets/index.svg");
const CLUSTER: &str = include_str!("../assets/cluster.svg");
const THEME: &str = include_str!("../assets/theme.svg");

const WIDE_CONTENT: f32 = 720.0;
const TOOLBAR_WING: f32 = 216.0;
const SEARCH_WIDTH: f32 = 560.0;
const CONTROL_HEIGHT: f32 = 22.0;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Advanced,
    Search,
    Index,
    Cluster,
    Theme,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Control {
    fn icon(self) -> &'static str {
        match self {
            Self::Advanced => ADVANCED,
            Self::Search => SEARCH,
            Self::Index => INDEX,
            Self::Cluster => CLUSTER,
            Self::Theme => THEME,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Advanced => "Advanced search",
            Self::Search => "SEARCH",
            Self::Index => "INDEX",
            Self::Cluster => "CLUSTER",
            Self::Theme if dark() => "LIGHT",
            Self::Theme => "DARK",
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn header(query: Signal<String>, advanced_open: Signal<bool>) -> impl IntoElement {
    let wide = signal(false);

    view()
        .flex_row()
        .style_when(move || !wide.get(), |style| style.flex_wrap())
        .items_center()
        .gap(px(13.5))
        .on_layout(move |frame: &Bounds<Points>| {
            wide.set(frame.size.width >= px(WIDE_CONTENT));
        })
        .child(brand(move || wide.get()))
        .child(
            view()
                .flex_1()
                .min_w(px(112.0))
                .max_w(px(SEARCH_WIDTH))
                .style_when(move || wide.get(), |style| style.basis(px(SEARCH_WIDTH)))
                .child(search_bar(query, advanced_open)),
        )
        .child(
            view()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .style_when(
                    move || wide.get(),
                    |style| style.flex_1().min_w(px(TOOLBAR_WING)),
                )
                .child(toolbar_button(Control::Index, advanced_open))
                .child(toolbar_button(Control::Cluster, advanced_open))
                .child(toolbar_button(Control::Theme, advanced_open)),
        )
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn brand(wide: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_baseline()
        .gap(px(4.0))
        .style_when(wide, |style| style.flex_1().min_w(px(TOOLBAR_WING)))
        .child(
            text("BISE")
                .px(px(3.0))
                .bg(BACKGROUND)
                .font_family(MONO.family)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(13.0))
                .text_color(FOREGROUND),
        )
        .child(
            text("local semantic search")
                .px(px(3.0))
                .bg(BACKGROUND)
                .font_family(MONO.family)
                .text_size(px(10.0))
                .text_color(MUTED)
                .number_of_lines(1)
                .style_when(move || !wide(), |style| style.hidden()),
        )
}

fn search_bar(query: Signal<String>, advanced_open: Signal<bool>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(7.0))
        .px(px(5.0))
        .py(px(3.5))
        .border_1()
        .border_color(FRAME)
        .bg(BACKGROUND)
        .child(
            input()
                .flex_1()
                .min_w(px(0.0))
                .value(query)
                .on_change(move |next: &str| query.set(next.to_owned()))
                .px(px(5.0))
                .placeholder("sunset beach")
                .label("Search query")
                .font_family(MONO.family)
                .text_size(px(11.0))
                .text_color(FOREGROUND)
                .placeholder_color(|| {
                    Hsla::from(if dark() { rgb(0x778385) } else { rgb(0x687274) })
                }),
        )
        .child(toolbar_button(Control::Advanced, advanced_open))
        .child(toolbar_button(Control::Search, advanced_open))
}

fn toolbar_button(control: Control, advanced_open: Signal<bool>) -> impl IntoElement {
    let icon_only = control == Control::Advanced;
    let color = if control == Control::Search {
        FOREGROUND
    } else {
        MUTED
    };

    button()
        .disabled(!icon_only)
        .on_press(move || {
            if icon_only {
                advanced_open.set(true);
            }
        })
        .accessibility_label(match control {
            Control::Advanced => "Advanced search",
            Control::Search => "Search",
            Control::Index => "Index",
            Control::Cluster => "Cluster",
            Control::Theme => "Switch theme",
        })
        .h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .px(px(7.0))
        .border_1()
        .border_color(FRAME)
        .bg(CONTROL)
        .style_when(
            move || icon_only,
            |style| style.w(px(CONTROL_HEIGHT)).px_0(),
        )
        .style_when(
            move || control == Control::Search,
            |style| style.opacity(0.45),
        )
        .child(
            image(ImageSrc::svg_markup(control.icon()))
                .size(px(10.0))
                .tint_color(color)
                .accessibility_elements_hidden(true),
        )
        .child((!icon_only).then(|| {
            text(move || control.label())
                .font_family(MONO.family)
                .text_size(px(10.0))
                .text_color(color)
        }))
}
