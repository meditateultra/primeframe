use gpui::{
    Bounds, Context, DispatchPhase, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle, canvas, div, fill, point, prelude::*, px,
    rgb, size,
};

use super::PrimeFrame;

pub(super) const SCROLLBAR_WIDTH: f32 = 12.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ScrollTarget {
    Gallery,
    Details,
}

pub(super) struct ScrollDrag {
    target: ScrollTarget,
    grab_offset: Pixels,
}

#[derive(Clone, Copy)]
pub(super) struct ScrollbarGeometry {
    pub track: Bounds<Pixels>,
    pub thumb: Bounds<Pixels>,
    max_offset: Pixels,
}

impl ScrollbarGeometry {
    pub fn new(track: Bounds<Pixels>, handle: &ScrollHandle) -> Option<Self> {
        let viewport = handle.bounds().size.height;
        let max_offset = handle.max_offset().height;
        if max_offset <= px(0.) || viewport <= px(0.) || track.size.height <= px(0.) {
            return None;
        }
        let length = (track.size.height * (viewport / (viewport + max_offset)))
            .max(px(24.))
            .min(track.size.height);
        let travel = track.size.height - length;
        let progress = (-handle.offset().y / max_offset).clamp(0., 1.);
        Some(Self {
            track,
            thumb: Bounds::new(
                point(track.left() + px(2.), track.top() + travel * progress),
                size((track.size.width - px(4.)).max(px(0.)), length),
            ),
            max_offset,
        })
    }

    fn scroll_to(&self, position: Pixels, grab_offset: Pixels, handle: &ScrollHandle) {
        let travel = self.track.size.height - self.thumb.size.height;
        if travel > px(0.) {
            let progress = ((position - self.track.top() - grab_offset) / travel).clamp(0., 1.);
            handle.set_offset(point(handle.offset().x, -self.max_offset * progress));
        }
    }
}

impl PrimeFrame {
    pub(super) fn reset_gallery_scroll(&mut self) {
        self.gallery_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(0.)));
        self.scrollbar_drag = None;
        self.cancel_similarity_interaction();
    }

    pub(super) fn select_photo(&mut self, id: Option<usize>) {
        if self.selected_id != id {
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
            self.scrollbar_drag = None;
        }
        self.selected_id = id;
    }

    pub(super) fn vertical_scrollbar(
        &self,
        target: ScrollTarget,
        handle: ScrollHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = self.theme.colors();
        let active = self
            .scrollbar_drag
            .as_ref()
            .is_some_and(|drag| drag.target == target);
        let view = cx.entity().downgrade();
        let layout_handle = handle.clone();
        div()
            .debug_selector(move || match target {
                ScrollTarget::Gallery => "gallery-scrollbar".into(),
                ScrollTarget::Details => "detail-scrollbar".into(),
            })
            .w(px(SCROLLBAR_WIDTH))
            .h_full()
            .flex_none()
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, window, _| {
                        (
                            ScrollbarGeometry::new(bounds, &layout_handle),
                            window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        )
                    },
                    move |_, (geometry, hitbox), window, _| {
                        if let Some(geometry) = geometry {
                            window.paint_quad(
                                fill(geometry.track, rgb(colors.border)).corner_radii(px(6.)),
                            );
                            window.paint_quad(
                                fill(
                                    geometry.thumb,
                                    rgb(if active { colors.primary } else { colors.muted }),
                                )
                                .corner_radii(px(4.)),
                            );
                        }
                        let down_view = view.clone();
                        let down_handle = handle.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            let Some(geometry) = geometry else { return };
                            if phase != DispatchPhase::Bubble
                                || event.button != MouseButton::Left
                                || !hitbox.is_hovered(window)
                                || !geometry.track.contains(&event.position)
                            {
                                return;
                            }
                            down_view
                                .update(cx, |this, cx| {
                                    if this.preview_id.is_some() || this.settings_open {
                                        return;
                                    }
                                    let grab_offset = if geometry.thumb.contains(&event.position) {
                                        event.position.y - geometry.thumb.top()
                                    } else {
                                        geometry.thumb.size.height / 2.
                                    };
                                    geometry.scroll_to(event.position.y, grab_offset, &down_handle);
                                    this.scrollbar_drag = Some(ScrollDrag {
                                        target,
                                        grab_offset,
                                    });
                                    cx.stop_propagation();
                                    cx.notify();
                                })
                                .ok();
                        });
                        let move_view = view.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            move_view
                                .update(cx, |this, cx| {
                                    let Some(drag) = &this.scrollbar_drag else {
                                        return;
                                    };
                                    if drag.target != target {
                                        return;
                                    }
                                    if !event.dragging()
                                        || this.preview_id.is_some()
                                        || this.settings_open
                                        || geometry.is_none()
                                    {
                                        this.scrollbar_drag = None;
                                    } else if let Some(geometry) = geometry {
                                        geometry.scroll_to(
                                            event.position.y,
                                            drag.grab_offset,
                                            &handle,
                                        );
                                        cx.stop_propagation();
                                    }
                                    cx.notify();
                                })
                                .ok();
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture || event.button != MouseButton::Left
                            {
                                return;
                            }
                            view.update(cx, |this, cx| {
                                if this
                                    .scrollbar_drag
                                    .as_ref()
                                    .is_some_and(|drag| drag.target == target)
                                {
                                    this.scrollbar_drag = None;
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            })
                            .ok();
                        });
                    },
                )
                .size_full(),
            )
    }
}
