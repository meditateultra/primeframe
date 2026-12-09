use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px, rgb,
};

use crate::domain::Decision;

use super::{PrimeFrame, theme::ThemeColors};

impl PrimeFrame {
    pub(super) fn decision_button(
        &self,
        id: usize,
        decision: Decision,
        label: &'static str,
        current: Decision,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = current == decision;
        let colors = self.theme.colors();
        let (color, soft) = match decision {
            Decision::Keep => (colors.primary, colors.primary_soft),
            Decision::Reject => (colors.danger, colors.danger_soft),
            Decision::Unrated => (colors.muted, colors.background),
        };
        div()
            .id(SharedString::from(format!("decision-{id}-{decision:?}")))
            .flex_1()
            .h(px(30.))
            .rounded_md()
            .border_1()
            .border_color(rgb(if active { color } else { colors.border }))
            .bg(rgb(if active { soft } else { colors.surface }))
            .text_color(rgb(if active { color } else { colors.muted }))
            .text_xs()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                let next = if current == decision {
                    Decision::Unrated
                } else {
                    decision
                };
                this.set_decision(id, next, cx);
            }))
            .into_any_element()
    }
}

pub(super) struct SimilarityHelp {
    primeframe: Entity<PrimeFrame>,
    _subscription: Subscription,
}

impl SimilarityHelp {
    pub fn new(primeframe: Entity<PrimeFrame>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&primeframe, |_, _, cx| cx.notify());
        Self {
            primeframe,
            _subscription: subscription,
        }
    }
}

impl Render for SimilarityHelp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.primeframe.read(cx);
        let colors = state.theme.colors();
        similarity_help_body(colors)
    }
}

pub(super) fn similarity_help_body(colors: &ThemeColors) -> gpui::Div {
    div()
        .w(px(320.))
        .p_3()
        .rounded_md()
        .shadow_md()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.surface))
        .text_color(rgb(colors.text))
        .text_sm()
        .child("越大越容易判为相似，也更容易误判。")
}

pub(super) fn action_button(label: &'static str, primary: bool, colors: &ThemeColors) -> gpui::Div {
    div()
        .h(px(38.))
        .flex_none()
        .px_4()
        .rounded_md()
        .border_1()
        .border_color(rgb(if primary {
            colors.primary
        } else {
            colors.border
        }))
        .bg(rgb(if primary {
            colors.primary
        } else {
            colors.surface
        }))
        .text_color(rgb(if primary {
            colors.on_primary
        } else {
            colors.text
        }))
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(label)
}

pub(super) fn stepper_button(label: &'static str, colors: &ThemeColors) -> gpui::Div {
    div()
        .size(px(30.))
        .flex_none()
        .rounded_md()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.background))
        .text_color(rgb(colors.text))
        .text_sm()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(label)
}

pub(super) fn metadata_row(label: &'static str, value: String, colors: &ThemeColors) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_4()
        .child(div().text_sm().text_color(rgb(colors.muted)).child(label))
        .child(div().text_sm().text_right().child(value))
}
