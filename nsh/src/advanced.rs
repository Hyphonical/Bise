mod attachments;
mod controls;

use nsh_base::SliderValue;
use nsh_base::button;
use nsh_base::dialog;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use self::controls::ACCENT;
use self::controls::action;
use self::controls::bracket_action;
use self::controls::field;
use self::controls::label;
use self::controls::limit_input;
use self::controls::media_select;
use self::controls::weight;
use self::controls::weight_slider;
use self::controls::weight_value;

use crate::palette::BACKGROUND;
use crate::palette::CONTROL;
use crate::palette::FOREGROUND;
use crate::palette::FRAME;
use crate::palette::MUTED;

// ── Constants ────────────────────────────────────────────────────────────────
const TITLE: &str = "ADVANCED SEARCH";
const DEFAULT_WEIGHT: SliderValue = SliderValue::Single(0.5);
const DEFAULT_LIMIT: f64 = 10.0;
const CLOSE: &str = include_str!("../assets/close.svg");
const PANEL_INSET: f32 = 20.25;
const PANEL_WIDTH: f32 = 720.0;
const STACK_LABELS_BELOW: f32 = 480.0;
const LABEL_WIDTH: f32 = 94.5;
const ROW_GAP: f32 = 10.8;
const FORM_INSET: f32 = 13.5;
const SECTION_INSET: f32 = 10.8;
const FRAME_BORDER: f32 = 1.0;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Clone, Copy)]
struct Draft {
    query: Signal<String>,
    balance: Signal<SliderValue>,
    negative: Signal<String>,
    negative_weight: Signal<SliderValue>,
    media: Signal<Option<SharedString>>,
    limit: Signal<Option<f64>>,
    images: attachments::Attachments,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Draft {
    fn new(query: String) -> Self {
        Self {
            query: signal(query),
            balance: signal(DEFAULT_WEIGHT),
            negative: signal(String::new()),
            negative_weight: signal(DEFAULT_WEIGHT),
            media: signal(Some("all".into())),
            limit: signal(Some(DEFAULT_LIMIT)),
            images: attachments::Attachments::new(),
        }
    }

    fn reset(self) {
        self.query.set(String::new());
        self.balance.set(DEFAULT_WEIGHT);
        self.negative.set(String::new());
        self.negative_weight.set(DEFAULT_WEIGHT);
        self.media.set(Some("all".into()));
        self.limit.set(Some(DEFAULT_LIMIT));
        self.images.clear();
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn window(open: Signal<bool>, initial_query: String) -> impl IntoElement {
    let draft = Draft::new(initial_query);
    let close = move || open.set(false);
    let viewport = signal(Size::new(px(0.0), px(0.0)));

    dialog()
        .label(TITLE)
        .animation(ModalAnimation::Fade)
        .on_cancel(close)
        .flex_1()
        .child(
            view()
                .flex_1()
                .p(px(PANEL_INSET))
                .on_layout(move |frame: &Bounds<Points>| viewport.set(frame.size))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000099))
                        .accessibility_elements_hidden(true)
                        .on_press(close),
                )
                .child(panel(draft, viewport, close)),
        )
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn panel(
    draft: Draft,
    viewport: Signal<Size<Points>>,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let content_height = signal(px(0.0));
    let narrow = move || viewport.with(|size| size.width < px(STACK_LABELS_BELOW));

    scroll()
        .m(auto())
        .w_full()
        .max_w(px(PANEL_WIDTH))
        .h(move || {
            let available = (viewport.get().height.0 - 2.0 * PANEL_INSET).max(0.0);
            let natural = content_height.get().0 + 2.0 * FRAME_BORDER;
            px(natural.min(available))
        })
        .border_1()
        .border_color(FRAME)
        .outline(px(3.0))
        .outline_color(BACKGROUND)
        .bg(BACKGROUND)
        .child(
            view()
                .on_layout(move |frame: &Bounds<Points>| content_height.set(frame.size.height))
                .child(title_bar(close))
                .child(
                    view()
                        .px(px(FORM_INSET))
                        .py(px(12.0))
                        .child(find_fields(draft, narrow))
                        .child(steer_fields(draft, narrow))
                        .child(result_fields(draft, narrow))
                        .child(form_actions(draft, close)),
                ),
        )
}

fn title_bar(close: impl Fn() + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(8.0))
        .py(px(6.75))
        .border_b_1()
        .border_color(FRAME)
        .child(
            label(TITLE)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            button()
                .size(px(22.0))
                .items_center()
                .justify_center()
                .border_1()
                .border_color(FRAME)
                .bg(CONTROL)
                .accessibility_label("Close")
                .on_press(close)
                .child(
                    image(ImageSrc::svg_markup(CLOSE))
                        .size(px(10.0))
                        .tint_color(MUTED)
                        .accessibility_elements_hidden(true),
                ),
        )
}

fn form_actions(draft: Draft, close: impl Fn() + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .pt(px(SECTION_INSET))
        .child(
            bracket_action("[ reset ]", MUTED)
                .disabled(move || draft.images.picking())
                .on_press(move || draft.reset()),
        )
        .child(view().flex_1())
        .child(action("CANCEL", FOREGROUND).on_press(close))
        .child(
            action("SEARCH", ACCENT)
                .border_color(ACCENT)
                .disabled(true)
                .opacity(0.45),
        )
}

fn find_fields(draft: Draft, narrow: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    section("Find")
        .child(row("text", narrow, field("Find text", draft.query)))
        .child(row("images", narrow, draft.images.fields()))
        .child(when(
            move || draft.images.has_images() && draft.query.with(|query| !query.trim().is_empty()),
            move || {
                row(
                    "balance",
                    narrow,
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(label("images").text_color(MUTED))
                        .child(weight_slider("Image and text balance", draft.balance))
                        .child(label("text").text_color(MUTED))
                        .child(weight_value(draft.balance)),
                )
            },
        ))
}

fn steer_fields(draft: Draft, narrow: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    section("Steer away")
        .pt(px(SECTION_INSET))
        .child(row(
            "text",
            narrow,
            field("Text to steer away from", draft.negative),
        ))
        .child(row(
            "weight",
            narrow,
            weight("Negative weight", draft.negative_weight),
        ))
}

fn result_fields(draft: Draft, narrow: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    section("Results")
        .pt(px(SECTION_INSET))
        .child(row("media", narrow, media_select(draft.media)))
        .child(row("limit", narrow, limit_input(draft.limit)))
}

fn section(title: &'static str) -> View {
    view()
        .gap(px(8.75))
        .pb(px(SECTION_INSET))
        .border_b_1()
        .border_dotted()
        .border_color(FRAME)
        .child(
            label(title)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
}

fn row(
    name: &'static str,
    narrow: impl Fn() -> bool + Copy + 'static,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(ROW_GAP))
        .style_when(narrow, |style| style.flex_col().items_stretch().gap_1())
        .child(
            label(name)
                .w(px(LABEL_WIDTH))
                .style_when(narrow, |style| style.w_full())
                .text_color(MUTED),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .style_when(narrow, |style| style.flex_grow(0.0).basis(auto()))
                .child(control),
        )
}

#[cfg(test)]
mod tests;
