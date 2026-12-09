use gpui::{
    Bounds, Context, DispatchPhase, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, canvas, div, fill, point, prelude::*, px, rgb, size,
};

use crate::infrastructure::similarity::{DEFAULT_DISTANCE, MAX_DISTANCE};

use super::PrimeFrame;

// Choose the closest slider step to the detector's original default.
pub(super) const DEFAULT_THRESHOLD: u8 =
    ((DEFAULT_DISTANCE * 9 + MAX_DISTANCE / 2) / MAX_DISTANCE + 1) as u8;

pub(super) fn distance_for_threshold(threshold: u8) -> u32 {
    (u32::from(threshold.clamp(1, 10) - 1) * MAX_DISTANCE + 4) / 9
}

fn threshold_at(bounds: Bounds<Pixels>, x: Pixels) -> i16 {
    let travel = bounds.size.width - px(16.);
    if travel <= px(0.) {
        return 1;
    }
    let progress = ((x - bounds.left() - px(8.)) / travel).clamp(0., 1.);
    (progress * 9.).round() as i16 + 1
}

impl PrimeFrame {
    pub(super) fn similarity_distance(&self) -> u32 {
        distance_for_threshold(self.similarity_threshold)
    }

    pub(super) fn set_similarity_threshold(&mut self, threshold: i16, cx: &mut Context<Self>) {
        if self.is_busy || self.preview_id.is_some() || self.settings_open {
            return;
        }
        let threshold = threshold.clamp(1, 10) as u8;
        if self.similarity_threshold != threshold {
            self.similarity_threshold = threshold;
            cx.notify();
        }
    }

    pub(super) fn cancel_similarity_interaction(&mut self) {
        self.similarity_dragging = false;
        self.similarity_help_visible = false;
    }

    pub(super) fn similarity_slider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        let threshold = self.similarity_threshold;
        let view = cx.entity().downgrade();
        let disabled = self.is_busy;
        div()
            .flex_1()
            .min_w(px(140.))
            .max_w(px(220.))
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(rgb(colors.muted))
            .child("1")
            .child(
                div()
                    .id("similarity-slider")
                    .debug_selector(|| "similarity-slider".into())
                    .track_focus(&self.similarity_focus)
                    .flex_1()
                    .h(px(32.))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(colors.surface))
                    .focus(|style| style.border_color(rgb(colors.primary)))
                    .cursor_pointer()
                    .when(disabled, |slider| slider.opacity(0.5))
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                        let threshold = i16::from(this.similarity_threshold);
                        let next = match event.keystroke.key.as_str() {
                            "left" | "down" => threshold - 1,
                            "right" | "up" => threshold + 1,
                            "home" => 1,
                            "end" => 10,
                            _ => return,
                        };
                        this.set_similarity_threshold(next, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        canvas(
                            |bounds, window, _| {
                                (bounds, window.insert_hitbox(bounds, HitboxBehavior::Normal))
                            },
                            move |_, (bounds, hitbox), window, _| {
                                let start = bounds.left() + px(8.);
                                let travel = (bounds.size.width - px(16.)).max(px(0.));
                                let progress = f32::from(threshold - 1) / 9.;
                                let center = point(start + travel * progress, bounds.center().y);
                                let track = Bounds::new(
                                    point(start, center.y - px(2.)),
                                    size(travel, px(4.)),
                                );
                                window.paint_quad(
                                    fill(track, rgb(colors.border)).corner_radii(px(2.)),
                                );
                                window.paint_quad(
                                    fill(
                                        Bounds::new(track.origin, size(travel * progress, px(4.))),
                                        rgb(colors.primary),
                                    )
                                    .corner_radii(px(2.)),
                                );
                                window.paint_quad(
                                    fill(
                                        Bounds::new(
                                            center - point(px(8.), px(8.)),
                                            size(px(16.), px(16.)),
                                        ),
                                        rgb(colors.primary),
                                    )
                                    .corner_radii(px(8.)),
                                );
                                let down_view = view.clone();
                                window.on_mouse_event(
                                    move |event: &MouseDownEvent, phase, window, cx| {
                                        if phase != DispatchPhase::Bubble
                                            || event.button != MouseButton::Left
                                            || !hitbox.is_hovered(window)
                                            || !bounds.contains(&event.position)
                                        {
                                            return;
                                        }
                                        down_view
                                            .update(cx, |this, cx| {
                                                if this.is_busy
                                                    || this.preview_id.is_some()
                                                    || this.settings_open
                                                {
                                                    return;
                                                }
                                                window.focus(&this.similarity_focus);
                                                this.similarity_dragging = true;
                                                this.similarity_help_visible = false;
                                                this.set_similarity_threshold(
                                                    threshold_at(bounds, event.position.x),
                                                    cx,
                                                );
                                                cx.stop_propagation();
                                                cx.notify();
                                            })
                                            .ok();
                                    },
                                );
                                let move_view = view.clone();
                                window.on_mouse_event(
                                    move |event: &MouseMoveEvent, phase, _, cx| {
                                        if phase != DispatchPhase::Capture {
                                            return;
                                        }
                                        move_view
                                            .update(cx, |this, cx| {
                                                if !this.similarity_dragging {
                                                    return;
                                                }
                                                if !event.dragging()
                                                    || this.is_busy
                                                    || this.preview_id.is_some()
                                                    || this.settings_open
                                                {
                                                    this.similarity_dragging = false;
                                                    cx.notify();
                                                } else {
                                                    this.set_similarity_threshold(
                                                        threshold_at(bounds, event.position.x),
                                                        cx,
                                                    );
                                                    cx.stop_propagation();
                                                }
                                            })
                                            .ok();
                                    },
                                );
                                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                                    if phase != DispatchPhase::Capture
                                        || event.button != MouseButton::Left
                                    {
                                        return;
                                    }
                                    view.update(cx, |this, cx| {
                                        if this.similarity_dragging {
                                            this.similarity_dragging = false;
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    })
                                    .ok();
                                });
                            },
                        )
                        .size_full(),
                    ),
            )
            .child("10")
    }
}
