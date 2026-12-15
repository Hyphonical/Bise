use nsh_base::ButtonElement;
use nsh_base::SelectEntry;
use nsh_base::SelectItem;
use nsh_base::SliderValue;
use nsh_base::button;
use nsh_base::input;
use nsh_base::number_input;
use nsh_base::select;
use nsh_base::slider;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::palette::BACKGROUND;
use crate::palette::CONTROL;
use crate::palette::FOREGROUND;
use crate::palette::FRAME;
use crate::palette::MONO;
use crate::palette::MUTED;

// ── Constants ────────────────────────────────────────────────────────────────
pub(super) const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x797f56, 0xafb97a);
const MEDIA_OPTIONS: [(&str, &str); 3] = [
    ("all", "All media"),
    ("image", "Images"),
    ("video", "Videos"),
];
const CHEVRON_DOWN: &str = include_str!("../../assets/chevron-down.svg");
const CHEVRON_UP: &str = include_str!("../../assets/chevron-up.svg");
const FIELD_HEIGHT: f32 = 31.0;

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn media_select(media: Signal<Option<SharedString>>) -> impl IntoElement {
    let title = move || {
        let chosen = media.get();
        MEDIA_OPTIONS
            .iter()
            .find(|(value, _)| Some(*value) == chosen.as_deref())
            .map_or("All media", |(_, title)| *title)
    };

    select()
        .items(
            MEDIA_OPTIONS
                .map(|(value, title)| SelectItem::new(value, title))
                .to_vec(),
        )
        .value(move || media.get())
        .on_change(move |next: &Option<SharedString>| media.set(next.clone()))
        .accessibility_label("Media type")
        .w(px(190.0))
        .max_w(relative(1.0))
        .popup_style(|style| style.border_1().border_color(FRAME).bg(BACKGROUND))
        .item_class("focus:bg-white dark:focus:bg-[#262626]")
        .render_item(move |item: &SelectEntry| media_option(item, media))
        .trigger(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .h(px(FIELD_HEIGHT))
                .px_2()
                .border_1()
                .border_color(FRAME)
                .bg(CONTROL)
                .child(label(title))
                .child(chevron(CHEVRON_DOWN, FOREGROUND)),
        )
}

pub(super) fn limit_input(limit: Signal<Option<f64>>) -> impl IntoElement {
    number_input()
        .value(limit)
        .on_change(move |next: &Option<f64>| limit.set(*next))
        .min(1.0)
        .max(100.0)
        .accessibility_label("Result limit")
        .w(px(94.5))
        .max_w(relative(1.0))
        .h(px(FIELD_HEIGHT))
        .flex_row()
        .border_1()
        .border_color(FRAME)
        .input_style(|style| {
            style
                .flex_1()
                .min_w(px(0.0))
                .px_2()
                .text_left()
                .font_family(MONO.family)
                .text_size(px(13.5))
                .text_color(FOREGROUND)
        })
        .controls_right(true)
        .controls_style(|style| {
            style
                .w(px(19.0))
                .border_l_1()
                .border_color(FRAME)
                .bg(CONTROL)
        })
        .increment_button_style(|style| {
            style
                .flex_1()
                .items_center()
                .justify_center()
                .border_b_1()
                .border_color(FRAME)
        })
        .decrement_button_style(|style| style.flex_1().items_center().justify_center())
        .increment_button(chevron(CHEVRON_UP, MUTED))
        .decrement_button(chevron(CHEVRON_DOWN, MUTED))
}

pub(super) fn field(name: &'static str, value: Signal<String>) -> impl IntoElement {
    input()
        .label(name)
        .value(value)
        .on_change(move |next: &str| value.set(next.to_owned()))
        .h(px(FIELD_HEIGHT))
        .px_2()
        .border_1()
        .border_color(FRAME)
        .focus(|style| style.border_color(ACCENT))
        .font_family(MONO.family)
        .text_size(px(13.5))
        .text_color(FOREGROUND)
}

pub(super) fn action(caption: &'static str, color: AdaptiveColor) -> ButtonElement {
    button()
        .px(px(9.5))
        .py(px(4.5))
        .border_1()
        .border_color(FRAME)
        .bg(CONTROL)
        .child(label(caption).text_color(color))
}

pub(super) fn bracket_action(caption: &'static str, color: AdaptiveColor) -> ButtonElement {
    button()
        .self_start()
        .py(px(6.0))
        .child(label(caption).text_color(color))
}

pub(super) fn label(content: impl IntoReactive<SharedString>) -> Text {
    text(content)
        .font_family(MONO.family)
        .text_size(px(13.5))
        .text_color(FOREGROUND)
}

pub(super) fn weight(
    name: impl Into<SharedString>,
    value: Signal<SliderValue>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(weight_slider(name, value))
        .child(weight_value(value))
}

pub(super) fn weight_slider(
    name: impl Into<SharedString>,
    value: Signal<SliderValue>,
) -> impl IntoElement {
    slider()
        .value(move || value.get())
        .accessibility_label(name.into())
        .min(0.0)
        .max(1.0)
        .step(0.1)
        .on_change(move |next: &SliderValue| value.set(*next))
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .h(px(20.0))
        .track_style(|style| style.h(px(3.0)).flex_1().px(px(5.0)).bg(FRAME))
        .indicator_style(|style| style.h_full())
        .thumb_style(|style| style.size(px(10.0)).bg(ACCENT))
}

pub(super) fn weight_value(value: Signal<SliderValue>) -> Text {
    label(move || format!("{:.1}", value.get().end())).min_w(px(27.0))
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn media_option(item: &SelectEntry, media: Signal<Option<SharedString>>) -> View {
    let value = item.value.clone();

    view()
        .flex_row()
        .gap_1()
        .p_2()
        .child(
            label(move || {
                if media.get().as_ref() == Some(&value) {
                    "■"
                } else {
                    " "
                }
            })
            .w_3(),
        )
        .child(label(item.title.clone()))
}

fn chevron(markup: &'static str, color: AdaptiveColor) -> impl IntoElement {
    image(ImageSrc::svg_markup(markup))
        .w(px(10.0))
        .h(px(6.0))
        .tint_color(color)
        .accessibility_elements_hidden(true)
}
