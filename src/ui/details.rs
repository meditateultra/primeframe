use std::{path::Path, sync::Arc};

use gpui::{Context, FontWeight, IntoElement, ObjectFit, div, img, prelude::*, px, rgb};

use crate::domain::{Decision, PhotoAsset};

use super::{PrimeFrame, components::metadata_row, scrollbar::ScrollTarget};

impl PrimeFrame {
    pub(super) fn detail_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        let Some(photo) = self.selected_photo() else {
            return div()
                .w(px(310.))
                .h_full()
                .flex_none()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .border_l_1()
                .border_color(rgb(colors.border))
                .bg(rgb(colors.surface))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(colors.muted))
                .child("选择一张照片查看详情");
        };
        let id = photo.id;
        let dimensions = match photo.dimensions {
            Some((width, height)) => format!("{width} × {height}"),
            None => "未知尺寸".to_owned(),
        };
        let (score_value, consistency) = match photo.score {
            Some(score) => (
                score.percent().to_string(),
                format!("± {:.2}", score.deviation),
            ),
            None => ("—".to_owned(), "等待评分".to_owned()),
        };

        div()
            .debug_selector(|| "detail-panel".into())
            .w(px(310.))
            .h_full()
            .flex_none()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .border_l_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("detail-photo-preview")
                    .debug_selector(|| "detail-photo-preview".into())
                    .h(px(240.))
                    .w_full()
                    .flex_none()
                    .overflow_hidden()
                    .bg(rgb(colors.preview_background))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_preview(id, window, cx);
                    }))
                    .child(
                        img(Arc::<Path>::from(photo.jpeg.clone()))
                            .image_cache(&self.thumbnails)
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .pr_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .p_5()
                            .id("detail-panel-scroll")
                            .overflow_y_scroll()
                            .track_scroll(&self.detail_scroll)
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(photo.stem.clone()),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "detail-photo-path".into())
                                    .w_full()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(rgb(colors.muted))
                                    .child(photo.jpeg.to_string_lossy().into_owned()),
                            )
                            .child(
                                div()
                                    .mt_5()
                                    .pb_5()
                                    .border_b_1()
                                    .border_color(rgb(colors.border))
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .child(
                                        div()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(colors.muted))
                                                    .child("NIMA 审美评分"),
                                            )
                                            .child(
                                                div()
                                                    .mt_1()
                                                    .text_size(px(40.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(colors.primary))
                                                    .child(score_value),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(colors.muted))
                                            .child(consistency),
                                    ),
                            )
                            .child(
                                div()
                                    .py_4()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(metadata_row("尺寸", dimensions, colors))
                                    .child(metadata_row(
                                        "配套文件",
                                        format!("{} 个", photo.file_count()),
                                        colors,
                                    ))
                                    .child(metadata_row("RAW", raw_extensions(photo), colors)),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "detail-decision-controls".into())
                                    .mt_2()
                                    .flex()
                                    .gap_2()
                                    .child(self.decision_button(
                                        id,
                                        Decision::Keep,
                                        "保留整组",
                                        photo.decision,
                                        cx,
                                    ))
                                    .child(self.decision_button(
                                        id,
                                        Decision::Reject,
                                        "淘汰整组",
                                        photo.decision,
                                        cx,
                                    )),
                            ),
                    )
                    .child(self.vertical_scrollbar(
                        ScrollTarget::Details,
                        self.detail_scroll.clone(),
                        cx,
                    )),
            )
    }
}

fn raw_extensions(photo: &PhotoAsset) -> String {
    if !photo.has_raw() {
        return "无".to_owned();
    }
    let mut extensions = Vec::new();
    for path in &photo.raw_files {
        if let Some(extension) = path.extension() {
            extensions.push(extension.to_string_lossy().to_uppercase());
        }
    }
    extensions.join(", ")
}
