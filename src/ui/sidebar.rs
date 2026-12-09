use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ObjectFit, SharedString, div, img, prelude::*,
    px, rgb,
};

use crate::domain::PhotoFilter;

use super::{PrimeFrame, components::action_button};

impl PrimeFrame {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        let counts = match &self.library {
            Some(library) => library.counts(),
            None => Default::default(),
        };

        div()
            .id("sidebar")
            .debug_selector(|| "sidebar".into())
            .w(px(226.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .bg(rgb(colors.sidebar))
            .text_color(rgb(colors.text))
            .p_5()
            .child(
                div()
                    .h(px(52.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        img(self.logos.image(colors.logo))
                            .size_12()
                            .flex_none()
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("PrimeFrame"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(colors.muted))
                                    .child("筛选精彩相片"),
                            ),
                    ),
            )
            .child(
                div()
                    .mt_8()
                    .mb_3()
                    .text_xs()
                    .text_color(rgb(colors.muted))
                    .child("照片库"),
            )
            .children([
                self.sidebar_item(PhotoFilter::All, "全部照片", counts.total, cx),
                self.sidebar_item(PhotoFilter::Keep, "已保留", counts.kept, cx),
                self.sidebar_item(PhotoFilter::Reject, "已淘汰", counts.rejected, cx),
                self.sidebar_item(PhotoFilter::Unrated, "待选择", counts.unrated, cx),
                self.sidebar_item(
                    PhotoFilter::Similarity,
                    "相似图片",
                    counts.similarity_kept,
                    cx,
                ),
            ])
            .child(
                action_button(
                    if matches!(
                        self.update_status,
                        crate::infrastructure::updater::UpdateStatus::Available { .. }
                    ) {
                        "设置 · 有新版本"
                    } else {
                        "设置"
                    },
                    false,
                    colors,
                )
                .id("open-settings")
                .debug_selector(|| "open-settings".into())
                .mt_auto()
                .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
    }

    fn sidebar_item(
        &self,
        filter: PhotoFilter,
        label: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.filter == filter;
        let colors = self.theme.colors();
        div()
            .id(SharedString::from(format!("filter-{filter:?}")))
            .debug_selector(move || format!("filter-{filter:?}"))
            .h(px(42.))
            .px_3()
            .mb_1()
            .rounded_md()
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .when(active, |item| item.bg(rgb(colors.primary_soft)))
            .child(div().text_sm().child(label))
            .child(
                div()
                    .min_w(px(28.))
                    .px_2()
                    .py_0p5()
                    .rounded_full()
                    .text_xs()
                    .text_center()
                    .bg(rgb(if active {
                        colors.primary
                    } else {
                        colors.surface
                    }))
                    .text_color(rgb(if active {
                        colors.on_primary
                    } else {
                        colors.muted
                    }))
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter = filter;
                this.reset_gallery_scroll();
                this.select_photo(this.visible_photos().first().map(|photo| photo.id));
                cx.notify();
            }))
            .into_any_element()
    }
}
