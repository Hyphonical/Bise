use nsh_core::ApproxTextEngine;
use nsh_core::Core;
use nsh_core::MountItem;
use nsh_core::ViewKind;
use nsh_core::element::JsEvent;
use nsh_core::element::Root;

use super::*;

#[component]
fn AdvancedFixture() -> impl IntoElement {
    window(signal(true), String::new())
}

#[test]
fn dialog_centers_on_wide_and_narrow_viewports() {
    for (width, height) in [(1180.0, 780.0), (400.0, 680.0)] {
        let frame = layout_panel(width, height);
        assert_centered(frame, width, height);
        assert!(frame.size.height.0 > 250.0, "{frame:?}");
        assert!(
            frame.size.height.0 < height - 2.0 * PANEL_INSET,
            "{frame:?}"
        );
    }
}

#[test]
fn dialog_caps_scroll_view_in_a_short_window() {
    let frame = layout_panel(400.0, 260.0);
    assert_centered(frame, 400.0, 260.0);
    assert!(
        (frame.size.height.0 - (260.0 - 2.0 * PANEL_INSET)).abs() <= 1.0,
        "{frame:?}"
    );
}

fn layout_panel(width: f32, height: f32) -> Bounds<Points> {
    let mut core = Core::new(ApproxTextEngine, Size::new(px(width), px(height)));
    core.mount_root(&Root::of::<AdvancedFixture>());

    let mut scroll_id = None;
    let mut frame = None;
    let mut events = Vec::new();
    for _ in 0..12 {
        if let Some(batch) = core.commit() {
            for item in batch.items {
                match item {
                    MountItem::Create {
                        id,
                        kind: ViewKind::Scroll,
                    } => scroll_id = Some(id),
                    MountItem::Frame { id, frame: next } if Some(id) == scroll_id => {
                        frame = Some(next)
                    }
                    _ => {}
                }
            }
        }
        core.take_events(&mut events);
        for event in events.drain(..) {
            if let JsEvent::Event(id, event, payload) = event {
                core.component_event(id, event, &payload);
            }
        }
    }
    frame.expect("dialog scroll viewport was laid out")
}

fn assert_centered(frame: Bounds<Points>, width: f32, height: f32) {
    let expected_width = (width - 2.0 * PANEL_INSET).min(PANEL_WIDTH);
    assert!(
        (frame.size.width.0 - expected_width).abs() <= 1.0,
        "{frame:?}"
    );
    assert!(
        (frame.origin.x.0 * 2.0 + frame.size.width.0 - width).abs() <= 1.0,
        "{frame:?}"
    );
    assert!(
        (frame.origin.y.0 * 2.0 + frame.size.height.0 - height).abs() <= 1.0,
        "{frame:?}"
    );
}
