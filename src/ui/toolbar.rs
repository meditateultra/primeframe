use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, deferred, div, prelude::*, px, rgb,
};

use crate::domain::PhotoFilter;

use super::{
    PrimeFrame,
    components::{SimilarityHelp, action_button, similarity_help_body, stepper_button},
    primeframe::PickRule,
};

impl PrimeFrame {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        let primeframe = cx.entity();
        let source = match &self.library {
            Some(library) => library.root.to_string_lossy().into_owned(),
            None => "尚未选择目录".to_owned(),
        };
        let has_library = self.library.is_some();
        let choose_label = if self.is_busy {
            "处理中…"
        } else {
            "选择目录"
        };

        div()
            .h(px(86.))
            .flex_none()
            .px_6()
            .border_b_1()
            .border_color(rgb(colors.border))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("照片筛选台"),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .max_w(px(520.))
                            .truncate()
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child(source),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(
                        action_button(choose_label, false, colors)
                            .id("choose-directory")
                            .on_click(cx.listener(Self::choose_workspace)),
                    )
                    .when(has_library, |row| {
                        row.child(
                            action_button("运行评分", false, colors)
                                .id("score-all")
                                .debug_selector(|| "score-all".into())
                                .on_click(cx.listener(Self::score_all)),
                        )
                        .child(
                            action_button(
                                if self.is_busy {
                                    "处理中…"
                                } else {
                                    "过滤相似照片"
                                },
                                false,
                                colors,
                            )
                            .id("filter-similar")
                            .debug_selector(|| "filter-similar".into())
                            .gap_2()
                            .when(self.is_busy, |button| button.opacity(0.5))
                            .on_click(cx.listener(Self::filter_similar_photos))
                            .child(
                                div()
                                    .id("similarity-help")
                                    .debug_selector(|| "similarity-help".into())
                                    .size(px(20.))
                                    .flex_none()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(colors.warning))
                                    .text_color(rgb(colors.warning))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child("!")
                                    .on_click(|_, _, cx| cx.stop_propagation())
                                    .tooltip(move |_, cx| {
                                        cx.new(|cx| SimilarityHelp::new(primeframe.clone(), cx))
                                            .into()
                                    }),
                            ),
                        )
                        .child(
                            action_button(
                                if self.filter == PhotoFilter::Similarity {
                                    "导出检测结果"
                                } else {
                                    "导出保留项"
                                },
                                true,
                                colors,
                            )
                            .id("export-kept")
                            .on_click(cx.listener(Self::export_kept)),
                        )
                    }),
            )
    }

    pub(super) fn similarity_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        div()
            .debug_selector(|| "similarity-controls".into())
            .mb_4()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child("相似度阈值")
                            .child(
                                div()
                                    .id("similarity-threshold-help")
                                    .debug_selector(|| "similarity-threshold-help".into())
                                    .relative()
                                    .size(px(18.))
                                    .flex_none()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(colors.warning))
                                    .text_color(rgb(colors.warning))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child("!")
                                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                        this.similarity_help_visible = *hovered;
                                        cx.notify();
                                    }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.similarity_help_visible = true;
                                        cx.stop_propagation();
                                        cx.notify();
                                    }))
                                    .when(
                                        self.similarity_help_visible
                                            && self.preview_id.is_none()
                                            && !self.settings_open,
                                        |help| {
                                            help.child(deferred(
                                                div()
                                                    .id("similarity-threshold-tooltip")
                                                    .debug_selector(|| {
                                                        "similarity-threshold-tooltip".into()
                                                    })
                                                    .absolute()
                                                    .top(px(28.))
                                                    .left_0()
                                                    .occlude()
                                                    .on_click(|_, _, cx| cx.stop_propagation())
                                                    .child(similarity_help_body(colors)),
                                            ))
                                        },
                                    ),
                            ),
                    )
                    .child(self.similarity_slider(cx))
                    .child(
                        div()
                            .w(px(32.))
                            .flex_none()
                            .text_sm()
                            .text_center()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.similarity_threshold.to_string()),
                    )
                    .child(
                        action_button(
                            if self.is_busy {
                                "处理中…"
                            } else {
                                "检测相似照片"
                            },
                            true,
                            colors,
                        )
                        .id("run-similarity")
                        .debug_selector(|| "run-similarity".into())
                        .ml_auto()
                        .when(self.is_busy, |button| button.opacity(0.5))
                        .on_click(cx.listener(Self::filter_similar_photos)),
                    ),
            )
            .child(div().text_xs().text_color(rgb(colors.muted)).child(
                "只显示成功检测后保留的照片；调整阈值后点击检测，上次自动淘汰的照片会重新参与。",
            ))
    }

    pub(super) fn pick_rule_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        let value = match self.pick_rule {
            PickRule::MinimumScore => format!("{} 分", self.minimum_score),
            PickRule::TopPercent => format!("{}%", self.top_percent),
        };

        div()
            .debug_selector(|| "pick-rule-controls".into())
            .min_h(px(58.))
            .mb_4()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("保留规则"),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .child(self.pick_rule_button(PickRule::MinimumScore, "最低评分", cx))
                    .child(self.pick_rule_button(PickRule::TopPercent, "前百分比", cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(
                        stepper_button("-", colors)
                            .id("pick-value-down")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_pick_value(-1, cx);
                            })),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .text_sm()
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    )
                    .child(
                        stepper_button("+", colors)
                            .id("pick-value-up")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_pick_value(1, cx);
                            })),
                    ),
            )
            .child(
                action_button("应用规则", true, colors)
                    .id("apply-pick-rule")
                    .ml_auto()
                    .on_click(cx.listener(Self::apply_pick_rule)),
            )
    }

    fn pick_rule_button(
        &self,
        rule: PickRule,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.pick_rule == rule;
        let colors = self.theme.colors();
        div()
            .id(SharedString::from(format!("pick-rule-{rule:?}")))
            .h(px(30.))
            .flex_none()
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(if active {
                colors.primary
            } else {
                colors.border
            }))
            .bg(rgb(if active {
                colors.primary_soft
            } else {
                colors.surface
            }))
            .text_color(rgb(if active { colors.primary } else { colors.muted }))
            .text_xs()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pick_rule = rule;
                cx.notify();
            }))
            .into_any_element()
    }
}
