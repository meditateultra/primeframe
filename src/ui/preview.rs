use std::{path::Path, sync::Arc};

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ObjectFit, Window, div, img, prelude::*, px, rgb,
    rgba,
};

use super::{PrimeFrame, components::action_button};

impl PrimeFrame {
    pub(super) fn open_preview(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(library) = &self.library else {
            return;
        };
        if library.photo(id).is_none() {
            return;
        }
        if self.preview_id.is_none() {
            self.previous_focus = window.focused(cx);
        }
        self.select_photo(Some(id));
        self.cancel_similarity_interaction();
        self.preview_id = Some(id);
        window.focus(&self.preview_focus);
        cx.notify();
    }

    pub(super) fn close_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_id = None;
        if let Some(focus) = self.previous_focus.take() {
            window.focus(&focus);
        } else {
            window.blur();
        }
        cx.notify();
    }

    pub(super) fn preview_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.preview_id?;
        let photo = self.library.as_ref()?.photo(id)?;
        let colors = self.theme.colors();

        Some(
            div()
                .id("photo-preview-overlay")
                .debug_selector(|| "photo-preview-overlay".into())
                .absolute()
                .inset_0()
                .occlude()
                .track_focus(&self.preview_focus)
                .p_6()
                .bg(rgba(colors.preview_scrim))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.close_preview(window, cx);
                }))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_preview(window, cx);
                    }
                }))
                .child(
                    div()
                        .id("photo-preview-panel")
                        .debug_selector(|| "photo-preview-panel".into())
                        .size_full()
                        .max_w(px(1280.))
                        .min_w_0()
                        .min_h_0()
                        .rounded_lg()
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.surface))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex_none()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(rgb(colors.border))
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(
                                            photo.jpeg.file_name()?.to_string_lossy().into_owned(),
                                        ),
                                )
                                .child(
                                    action_button("关闭", false, colors)
                                        .id("close-photo-preview")
                                        .debug_selector(|| "close-photo-preview".into())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.close_preview(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .debug_selector(|| "photo-preview-image".into())
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .overflow_hidden()
                                .bg(rgb(colors.preview_background))
                                .child(
                                    img(Arc::<Path>::from(photo.jpeg.clone()))
                                        .image_cache(&self.previews)
                                        .size_full()
                                        .object_fit(ObjectFit::Contain),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .px_4()
                                .py_2()
                                .text_xs()
                                .text_color(rgb(colors.muted))
                                .child("按 Esc 或点击浮窗外关闭"),
                        ),
                )
                .into_any_element(),
        )
    }
}
