use nsh_base::SliderValue;
use nsh_core::geometry::DevicePixels;
use nsh_core::picker::PickRequest;
use nsh_core::picker::PickedFile;
use nsh_core::platform::clipboard::data_uri;
use nsh_core::prelude::*;

use super::controls::ACCENT;
use super::controls::bracket_action;
use super::controls::label;
use super::controls::weight;
use crate::palette::FRAME;
use crate::palette::MUTED;

// ── Constants ────────────────────────────────────────────────────────────────
const PREVIEW_SIZE: DevicePixels = DevicePixels(512);

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Clone, PartialEq)]
struct Attachment {
    id: usize,
    name: String,
    preview: SharedString,
}

#[derive(Clone, Copy)]
pub(super) struct Attachments {
    items: Signal<Vec<Attachment>>,
    next_id: Signal<usize>,
    picking: Signal<bool>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Attachment {
    fn new(id: usize, file: PickedFile) -> Self {
        Self {
            id,
            name: file.name,
            preview: data_uri(&file.mime, &file.data).into(),
        }
    }
}

impl Attachments {
    pub(super) fn new() -> Self {
        Self {
            items: signal(Vec::new()),
            next_id: signal(0),
            picking: signal(false),
        }
    }

    pub(super) fn clear(self) {
        self.items.set(Vec::new());
    }

    pub(super) fn has_images(self) -> bool {
        self.items.with(|items| !items.is_empty())
    }

    pub(super) fn picking(self) -> bool {
        self.picking.get()
    }

    pub(super) fn fields(self) -> impl IntoElement {
        view()
            .gap_2()
            .child(each(
                self.items,
                |item| item.id,
                move |item, _| self.image_row(item.get_untracked()),
            ))
            .child(
                bracket_action("[ + add images ]", ACCENT)
                    .accessibility_label("Add images")
                    .disabled(self.picking)
                    .on_press(move || self.pick()),
            )
    }

    fn pick(self) {
        if self.picking() {
            return;
        }

        let mut request = PickRequest::new(true, 0);
        request.max_dimension = Some(PREVIEW_SIZE);
        self.picking.set(true);
        let picked = pick_images(request);

        spawn(async move {
            let files = picked.await;
            if !self.picking.try_set(false) || files.is_empty() {
                return;
            }

            let start = self.next_id.get_untracked();
            self.next_id.set(start + files.len());
            self.items.update(move |items| {
                items.extend(
                    (start..)
                        .zip(files)
                        .map(|(id, file)| Attachment::new(id, file)),
                );
            });
        });
    }

    fn image_row(self, item: Attachment) -> impl IntoElement {
        let value = signal(SliderValue::Single(1.0));
        let remove_label = format!("Remove {}", item.name);
        let weight_label = format!("Weight for {}", item.name);

        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .p_1()
            .border_1()
            .border_color(FRAME)
            .child(
                image(item.preview)
                    .object_fit(ResizeMode::Cover)
                    .size(px(32.0))
                    .accessibility_elements_hidden(true),
            )
            .child(label(item.name).flex_1().min_w(px(50.0)).number_of_lines(1))
            .child(label("weight").text_color(MUTED))
            .child(
                view()
                    .min_w(px(80.0))
                    .w(px(135.0))
                    .flex_shrink(1.0)
                    .child(weight(weight_label, value)),
            )
            .child(
                bracket_action("×", MUTED)
                    .self_center()
                    .py_0()
                    .px_1()
                    .accessibility_label(remove_label)
                    .on_press(move || {
                        self.items
                            .update(|items| items.retain(|entry| entry.id != item.id));
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_named_picks_have_separate_ids_and_keep_their_preview_bytes() {
        let mut attachments = [b"first".as_slice(), b"second".as_slice()]
            .into_iter()
            .enumerate()
            .map(|(id, bytes)| {
                Attachment::new(
                    id,
                    PickedFile::new("photo.png", "image/png", bytes.to_vec().into()),
                )
            });

        let first = attachments.next().unwrap();
        let second = attachments.next().unwrap();
        assert_eq!(first.name, second.name);
        assert_ne!(first.id, second.id);
        assert_eq!(first.preview.as_str(), "data:image/png;base64,Zmlyc3Q=");
        assert_eq!(second.preview.as_str(), "data:image/png;base64,c2Vjb25k");
    }
}
