use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui::{Context, IntoElement, div, prelude::*, px, relative, rgb};

use super::PrimeFrame;

#[derive(Clone)]
pub(super) struct WorkProgress {
    pub label: &'static str,
    pub completed: usize,
    pub total: usize,
    pub preparing: bool,
}

impl WorkProgress {
    pub fn advance(&mut self, completed: usize, total: usize) {
        self.total = total;
        self.completed = completed.min(total);
        self.preparing = false;
    }

    fn fraction(&self) -> f32 {
        if self.preparing {
            0.
        } else if self.total == 0 {
            1.
        } else {
            self.completed as f32 / self.total as f32
        }
    }

    fn percent(&self) -> u8 {
        if self.preparing {
            0
        } else if self.total == 0 {
            100
        } else {
            (self.completed as u128 * 100 / self.total as u128) as u8
        }
    }
}

impl PrimeFrame {
    pub(super) fn start_progress(
        &mut self,
        label: &'static str,
        total: usize,
        preparing: bool,
        cx: &mut Context<Self>,
    ) -> Arc<Mutex<WorkProgress>> {
        let progress = Arc::new(Mutex::new(WorkProgress {
            label,
            completed: 0,
            total,
            preparing,
        }));
        self.progress = Some(progress.clone());
        // Sample the latest count instead of enqueueing a UI event for every photo.
        self.progress_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
        progress
    }

    pub(super) fn finish_progress(&mut self) {
        self.progress_task = None;
        self.progress = None;
    }

    pub(super) fn status_bar(&self) -> impl IntoElement {
        let colors = self.theme.colors();
        let progress = self
            .progress
            .as_ref()
            .and_then(|progress| progress.lock().ok().map(|progress| progress.clone()));
        div()
            .debug_selector(|| "status-bar".into())
            .h(px(if progress.is_some() { 82. } else { 34. }))
            .flex_none()
            .px_5()
            .py_2()
            .border_t_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.status_background))
            .flex()
            .flex_col()
            .justify_center()
            .gap_1()
            .text_xs()
            .text_color(rgb(colors.muted))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .child(self.status.clone()),
            )
            .when_some(progress, |bar, progress| {
                let fraction = progress.fraction();
                let percent = progress.percent();
                bar.child(
                    div()
                        .debug_selector(|| "task-progress".into())
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().debug_selector(|| "task-progress-label".into()).child(
                            format!(
                                "{} · {} / {} · {}%{}",
                                progress.label,
                                progress.completed,
                                progress.total,
                                percent,
                                if progress.preparing {
                                    " · 准备推理引擎…"
                                } else {
                                    ""
                                },
                            ),
                        ))
                        .child(
                            div()
                                .debug_selector(|| "task-progress-track".into())
                                .w_full()
                                .h(px(6.))
                                .rounded_full()
                                .bg(rgb(colors.border))
                                .child(
                                    div()
                                        .debug_selector(|| "task-progress-fill".into())
                                        .h_full()
                                        .w(relative(fraction))
                                        .rounded_full()
                                        .bg(rgb(colors.primary)),
                                ),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::WorkProgress;

    #[test]
    fn percent_is_exact_and_only_reaches_one_hundred_when_complete() {
        let mut progress = WorkProgress {
            label: "照片评分",
            completed: 0,
            total: 0,
            preparing: true,
        };
        assert_eq!(progress.percent(), 0);
        for (completed, total, percent) in [
            (0, 0, 100),
            (0, 100, 0),
            (53, 100, 53),
            (199, 200, 99),
            (200, 200, 100),
            (usize::MAX - 1, usize::MAX, 99),
            (usize::MAX, usize::MAX, 100),
        ] {
            progress.advance(completed, total);
            assert_eq!(progress.percent(), percent);
        }
    }
}
