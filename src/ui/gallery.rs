use std::{path::Path, sync::Arc};

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ObjectFit, SharedString, Window, div, img,
    prelude::*, px, rgb, uniform_list,
};

use crate::domain::{Decision, PhotoAsset, PhotoFilter, PhotoSort};

use super::{
    PrimeFrame,
    scrollbar::{SCROLLBAR_WIDTH, ScrollTarget},
};

impl PrimeFrame {
    pub(super) fn photo_grid(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = self.theme.colors();
        let photos = self.visible_photos();
        let ids: Vec<_> = photos.iter().map(|photo| photo.id).collect();
        let width =
            f32::from(window.viewport_size().width) - 226. - 310. - 40. - SCROLLBAR_WIDTH - 8.;
        let columns = ((width + 16.) / (226. + 16.)).floor().max(1.) as usize;
        let rows = ids.len().div_ceil(columns);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .id("photo-grid-scroll")
            .overflow_hidden()
            .p_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_4()
                    .flex_none()
                    .child(div().text_sm().text_color(rgb(colors.muted)).child(
                        if self.filter == PhotoFilter::Similarity {
                            format!("检测后保留 {} 张", photos.len())
                        } else {
                            format!("{} 个结果", photos.len())
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(self.sort_button(PhotoSort::Score, "按评分", cx))
                            .child(self.sort_button(PhotoSort::Name, "按文件名", cx)),
                    ),
            )
            .child(if self.filter == PhotoFilter::Similarity {
                self.similarity_controls(cx).into_any_element()
            } else {
                self.pick_rule_controls(cx).into_any_element()
            })
            .when(
                self.filter == PhotoFilter::Similarity && photos.is_empty(),
                |grid| {
                    grid.child(
                        div()
                            .debug_selector(|| "similarity-empty".into())
                            .mb_4()
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child("暂无检测后保留的照片。完成评分后，点击“检测相似照片”。"),
                    )
                },
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_2()
                    .child(
                        uniform_list(
                            "photo-grid-rows",
                            rows,
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|row| {
                                        let start = row * columns;
                                        let end = (start + columns).min(ids.len());
                                        div().h(px(264.)).w_full().flex().gap_4().children(
                                            ids[start..end]
                                                .iter()
                                                .filter_map(|id| {
                                                    let photo =
                                                        this.library.as_ref()?.photo(*id)?;
                                                    Some(this.photo_card(photo, cx))
                                                })
                                                .collect::<Vec<_>>(),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .track_scroll(self.gallery_scroll.clone())
                        .debug_selector(|| "virtual-photo-list".into())
                        .flex_1()
                        .min_h_0()
                        .min_w_0(),
                    )
                    .child(self.vertical_scrollbar(
                        ScrollTarget::Gallery,
                        self.gallery_scroll.0.borrow().base_handle.clone(),
                        cx,
                    )),
            )
    }

    fn sort_button(
        &self,
        mode: PhotoSort,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.sort_mode == mode;
        let colors = self.theme.colors();
        div()
            .id(SharedString::from(format!("sort-{mode:?}")))
            .debug_selector(move || format!("sort-{mode:?}"))
            .px_3()
            .py_1()
            .rounded_md()
            .text_xs()
            .cursor_pointer()
            .bg(rgb(if active {
                colors.primary_soft
            } else {
                colors.surface
            }))
            .text_color(rgb(if active { colors.primary } else { colors.muted }))
            .border_1()
            .border_color(rgb(if active {
                colors.primary
            } else {
                colors.border
            }))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sort_mode = mode;
                this.reset_gallery_scroll();
                cx.notify();
            }))
            .into_any_element()
    }

    fn photo_card(&self, photo: &PhotoAsset, cx: &mut Context<Self>) -> AnyElement {
        let id = photo.id;
        let colors = self.theme.colors();
        let selected = self.selected_id == Some(id);
        let decision_color = match photo.decision {
            Decision::Keep => colors.primary,
            Decision::Reject => colors.danger,
            Decision::Unrated => colors.border,
        };
        let raw_label = if photo.has_raw() {
            format!("JPG + {} RAW", photo.raw_files.len())
        } else {
            "JPG".to_owned()
        };
        let score_label = match photo.score {
            Some(score) => score.percent().to_string(),
            None => "—".to_owned(),
        };

        div()
            .id(SharedString::from(format!("photo-{id}")))
            .w(px(226.))
            .h(px(248.))
            .max_w_full()
            .min_w_0()
            .flex_none()
            .rounded_lg()
            .overflow_hidden()
            .bg(rgb(colors.surface))
            .border_2()
            .border_color(rgb(if selected {
                colors.primary
            } else {
                decision_color
            }))
            .shadow_sm()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_photo(Some(id));
                cx.notify();
            }))
            .child(
                div()
                    .id(SharedString::from(format!("photo-preview-{id}")))
                    .debug_selector(move || format!("photo-preview-{id}"))
                    .relative()
                    .h(px(150.))
                    .w_full()
                    .overflow_hidden()
                    .bg(rgb(colors.preview_background))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_preview(id, window, cx);
                    }))
                    .child(
                        img(Arc::<Path>::from(photo.jpeg.clone()))
                            .image_cache(&self.thumbnails)
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_2()
                            .right_2()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(colors.score_background))
                            .text_color(rgb(colors.score_text))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(score_label),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(photo.stem.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .ml_2()
                                    .text_xs()
                                    .text_color(rgb(if photo.has_raw() {
                                        colors.primary
                                    } else {
                                        colors.muted
                                    }))
                                    .child(raw_label),
                            ),
                    )
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .gap_2()
                            .child(self.decision_button(
                                id,
                                Decision::Keep,
                                "保留",
                                photo.decision,
                                cx,
                            ))
                            .child(self.decision_button(
                                id,
                                Decision::Reject,
                                "淘汰",
                                photo.decision,
                                cx,
                            )),
                    ),
            )
            .into_any_element()
    }
}
