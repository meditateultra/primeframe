use std::sync::{Arc, Mutex};

use gpui::{
    Context, Entity, FocusHandle, FontWeight, IntoElement, Render, ScrollHandle, SharedString,
    Subscription, Task, UniformListScrollHandle, Window, deferred, div, prelude::*, px, rgb,
};

use crate::{
    application::PhotoService,
    domain::{
        Decision, PhotoAsset, PhotoFilter, PhotoLibrary, PhotoSort, SelectionRule, apply_selection,
    },
    infrastructure::{
        nima::InferenceBackend,
        settings::Settings,
        updater::{self, UpdateStatus},
    },
};

use super::{
    branding::LogoAssets, components::action_button, image_cache::BoundedImageCache,
    progress::WorkProgress, scrollbar::ScrollDrag, similarity_slider::DEFAULT_THRESHOLD,
    theme::Theme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PickRule {
    MinimumScore,
    TopPercent,
}

pub struct PrimeFrame {
    service: PhotoService,
    pub(super) library: Option<PhotoLibrary>,
    pub(super) selected_id: Option<usize>,
    pub(super) preview_id: Option<usize>,
    pub(super) preview_focus: FocusHandle,
    pub(super) previous_focus: Option<FocusHandle>,
    pub(super) filter: PhotoFilter,
    pub(super) sort_mode: PhotoSort,
    pub(super) gallery_scroll: UniformListScrollHandle,
    pub(super) detail_scroll: ScrollHandle,
    pub(super) scrollbar_drag: Option<ScrollDrag>,
    pub(super) pick_rule: PickRule,
    pub(super) minimum_score: u8,
    pub(super) top_percent: u8,
    pub(super) similarity_threshold: u8,
    pub(super) similarity_dragging: bool,
    pub(super) similarity_help_visible: bool,
    pub(super) similarity_focus: FocusHandle,
    pub(super) status: SharedString,
    pub(super) is_busy: bool,
    pub(super) progress: Option<Arc<Mutex<WorkProgress>>>,
    pub(super) progress_task: Option<Task<()>>,
    pub(super) theme: Theme,
    pub(super) logos: LogoAssets,
    pub(super) thumbnails: Entity<BoundedImageCache>,
    pub(super) previews: Entity<BoundedImageCache>,
    pub(super) inference_backend: Option<InferenceBackend>,
    pub(super) settings: Settings,
    pub(super) settings_open: bool,
    pub(super) settings_focus: FocusHandle,
    pub(super) settings_previous_focus: Option<FocusHandle>,
    pub(super) update_status: UpdateStatus,
    pub(super) github_connected: bool,
    _appearance_subscription: Subscription,
}

impl PrimeFrame {
    pub fn new(service: PhotoService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::new(window.appearance());
        let appearance_subscription = cx.observe_window_appearance(window, |this, window, cx| {
            this.theme.set_system_appearance(window.appearance());
            cx.notify();
        });
        let (settings, settings_error) = match Settings::load() {
            Ok(settings) => (settings, None),
            Err(error) => (Settings::default(), Some(error.to_string())),
        };
        let auto_check = settings.auto_check_updates && !cfg!(test);
        if auto_check {
            cx.spawn(async move |this, cx| {
                let (connected, status) = cx
                    .background_executor()
                    .spawn(async {
                        let connected = updater::read_token().ok().flatten().is_some();
                        let status = updater::check()
                            .unwrap_or_else(|error| UpdateStatus::Failed(error.to_string()));
                        (connected, status)
                    })
                    .await;
                this.update(cx, |this, cx| {
                    this.github_connected = connected;
                    this.update_status = status;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        Self {
            service,
            library: None,
            selected_id: None,
            preview_id: None,
            preview_focus: cx.focus_handle(),
            previous_focus: None,
            filter: PhotoFilter::All,
            sort_mode: PhotoSort::Score,
            gallery_scroll: UniformListScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            scrollbar_drag: None,
            pick_rule: PickRule::TopPercent,
            minimum_score: 70,
            top_percent: 30,
            similarity_threshold: DEFAULT_THRESHOLD,
            similarity_dragging: false,
            similarity_help_visible: false,
            similarity_focus: cx.focus_handle(),
            status: "选择相机或 SD 卡目录开始".into(),
            is_busy: false,
            progress: None,
            progress_task: None,
            theme,
            logos: LogoAssets::new(),
            thumbnails: BoundedImageCache::new(512, 64, cx),
            previews: BoundedImageCache::new(2048, 2, cx),
            inference_backend: None,
            settings,
            settings_open: false,
            settings_focus: cx.focus_handle(),
            settings_previous_focus: None,
            update_status: match settings_error {
                Some(error) => UpdateStatus::Failed(error),
                None if auto_check => UpdateStatus::Checking,
                None => UpdateStatus::NotChecked,
            },
            github_connected: false,
            _appearance_subscription: appearance_subscription,
        }
    }

    pub(super) fn choose_workspace(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy {
            return;
        }
        let Some(folder) = rfd::FileDialog::new()
            .set_title("选择照片工作目录")
            .pick_folder()
        else {
            return;
        };
        let service = self.service.clone();
        self.status = "正在扫描 JPG 与 RAW…".into();
        self.is_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.scan(&folder).map_err(|error| format!("{error:#}")) })
                .await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                match result {
                    Ok(library) => {
                        this.thumbnails.update(cx, |cache, cx| cache.clear(cx));
                        this.previews.update(cx, |cache, cx| cache.clear(cx));
                        this.preview_id = None;
                        if this.filter == PhotoFilter::Similarity {
                            this.filter = PhotoFilter::All;
                        }
                        let counts = library.counts();
                        this.reset_gallery_scroll();
                        this.detail_scroll.set_offset(gpui::point(px(0.), px(0.)));
                        this.select_photo(library.photos.first().map(|photo| photo.id));
                        this.library = Some(library);
                        this.status = format!(
                            "已发现 {} 张照片，其中 {} 组包含 RAW",
                            counts.total, counts.with_raw
                        )
                        .into();
                        this.start_scoring(cx);
                    }
                    Err(error) => this.status = format!("扫描失败：{error}").into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn score_all(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_scoring(cx);
    }

    fn start_scoring(&mut self, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let Some(library) = &self.library else {
            self.status = "请先选择工作目录".into();
            cx.notify();
            return;
        };
        let mut library = library.clone();
        let service = self.service.clone();
        let progress = self.start_progress("照片评分", library.photos.len(), true, cx);
        self.status = match self.inference_backend {
            Some(backend) => format!("正在使用 NIMA MobileNet（{}）评分…", backend.label()).into(),
            None => "正在检测可用 GPU 并准备 NIMA 评分…".into(),
        };
        self.is_busy = true;
        self.cancel_similarity_interaction();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let summary = service
                        .score_all(&mut library, |completed, total| {
                            if let Ok(mut progress) = progress.lock() {
                                progress.advance(completed, total);
                            }
                        })
                        .map_err(|error| format!("{error:#}"))?;
                    Ok::<_, String>((library, summary))
                })
                .await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                this.finish_progress();
                match result {
                    Ok((library, summary)) => {
                        this.library = Some(library);
                        this.reset_gallery_scroll();
                        this.inference_backend = Some(summary.backend);
                        this.status = if summary.failed == 0 {
                            format!(
                                "{} 张照片评分完成 · {}",
                                summary.scored,
                                summary.backend.label()
                            )
                            .into()
                        } else {
                            format!(
                                "{} 张评分完成，{} 张处理失败 · {}",
                                summary.scored,
                                summary.failed,
                                summary.backend.label()
                            )
                            .into()
                        };
                    }
                    Err(error) => this.status = error.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn apply_pick_rule(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy {
            return;
        }
        let Some(library) = self.library.as_mut() else {
            return;
        };
        let rule = match self.pick_rule {
            PickRule::MinimumScore => SelectionRule::MinimumScore(self.minimum_score),
            PickRule::TopPercent => SelectionRule::TopPercent(self.top_percent),
        };
        let Some(summary) = apply_selection(library, rule) else {
            self.status = "请先运行 NIMA 评分".into();
            cx.notify();
            return;
        };
        let label = match self.pick_rule {
            PickRule::MinimumScore => format!("评分 ≥ {}", self.minimum_score),
            PickRule::TopPercent => format!("排名前 {}%", self.top_percent),
        };
        self.status = format!(
            "已按{label}保留 {} 张，淘汰 {} 张",
            summary.kept, summary.rejected
        )
        .into();
        self.reset_gallery_scroll();
        cx.notify();
    }

    pub(super) fn filter_similar_photos(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy {
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        if !library.has_similarity_candidates() {
            self.status = "请先完成评分，并确保有未淘汰的照片".into();
            cx.notify();
            return;
        }
        let mut library = library.clone();
        let service = self.service.clone();
        let progress = self.start_progress("相似去重", library.photos.len(), false, cx);
        let threshold = self.similarity_threshold;
        let max_distance = self.similarity_distance();
        self.is_busy = true;
        self.cancel_similarity_interaction();
        self.status =
            format!("正在检测相似照片（相似度阈值 {threshold}），每组保留评分最高的一张…").into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (library, summary) = cx
                .background_executor()
                .spawn(async move {
                    let summary = service.filter_similar(&mut library, max_distance, |completed, total| {
                        if let Ok(mut progress) = progress.lock() {
                            progress.advance(completed, total);
                        }
                    });
                    (library, summary)
                })
                .await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                this.finish_progress();
                this.library = Some(library);
                this.filter = PhotoFilter::Similarity;
                this.reset_gallery_scroll();
                this.select_photo(this.visible_photos().first().map(|photo| photo.id));
                this.status = format!(
                    "相似检测完成（相似度阈值 {}）：{} 组相似照片，保留 {} 张，淘汰 {} 张；跳过 {} 张（未评分、读取失败或画面信息不足）",
                    threshold, summary.groups, summary.kept, summary.rejected, summary.skipped
                ).into();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn adjust_pick_value(&mut self, direction: i16, cx: &mut Context<Self>) {
        match self.pick_rule {
            PickRule::MinimumScore => {
                self.minimum_score =
                    (i16::from(self.minimum_score) + direction).clamp(0, 100) as u8;
            }
            PickRule::TopPercent => {
                self.top_percent =
                    (i16::from(self.top_percent) + direction * 5).clamp(1, 100) as u8;
            }
        }
        cx.notify();
    }

    pub(super) fn export_kept(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy {
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let similarity_results = self.filter == PhotoFilter::Similarity;
        let Some(destination) = rfd::FileDialog::new()
            .set_title(if similarity_results {
                "选择相似检测结果的导出目录"
            } else {
                "选择保留照片的导出目录"
            })
            .pick_folder()
        else {
            return;
        };
        let mut library = library.clone();
        if similarity_results {
            library
                .photos
                .retain(|photo| PhotoFilter::Similarity.matches(photo));
        }
        let service = self.service.clone();
        self.is_busy = true;
        self.status = "正在复制保留的 JPG 与 RAW…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    service
                        .export_kept(&library, &destination)
                        .map_err(|error| format!("{error:#}"))
                })
                .await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                this.status = match result {
                    Ok(summary) => format!(
                        "已导出 {} 组照片、{} 个文件（JPG 与 RAW 同步）",
                        summary.assets, summary.files
                    )
                    .into(),
                    Err(error) => format!("导出失败：{error}").into(),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn set_decision(&mut self, id: usize, decision: Decision, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let Some(library) = self.library.as_mut() else {
            return;
        };
        let Some(photo) = library.set_decision(id, decision) else {
            return;
        };
        let selected_is_hidden = self.selected_id == Some(id) && !self.filter.matches(photo);
        self.status = match decision {
            Decision::Keep => format!("已保留 {}（包含配套 RAW）", photo.stem).into(),
            Decision::Reject => format!("已标记淘汰 {}", photo.stem).into(),
            Decision::Unrated => format!("已清除 {} 的选择", photo.stem).into(),
        };
        if selected_is_hidden {
            self.select_photo(self.visible_photos().first().map(|photo| photo.id));
        }
        cx.notify();
    }

    pub(super) fn selected_photo(&self) -> Option<&PhotoAsset> {
        let id = self.selected_id?;
        self.library.as_ref()?.photo(id)
    }

    pub(super) fn visible_photos(&self) -> Vec<&PhotoAsset> {
        match &self.library {
            Some(library) => library.visible_photos(self.filter, self.sort_mode),
            None => Vec::new(),
        }
    }

    fn empty_state(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(520.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .child(
                        div()
                            .size(px(84.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(colors.border))
                            .bg(rgb(colors.surface))
                            .shadow_sm()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_3xl()
                            .text_color(rgb(colors.primary))
                            .child("▣"),
                    )
                    .child(
                        div()
                            .mt_6()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("连接相机，开始挑片"),
                    )
                    .child(
                        div()
                            .mt_3()
                            .max_w(px(430.))
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child(
                                "选择 SD 卡或照片目录。PrimeFrame 会自动绑定同名 JPG 与 RAW，所有选择和导出都保持成对。",
                            ),
                    )
                    .child(
                        action_button("选择工作目录", true, colors)
                            .id("empty-choose-directory")
                            .mt_6()
                            .on_click(cx.listener(Self::choose_workspace)),
                    ),
            )
    }
}

impl Render for PrimeFrame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.theme.colors();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(colors.background))
            .text_color(rgb(colors.text))
            .flex()
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.toolbar(cx))
                    .child(if self.library.is_none() {
                        self.empty_state(cx).into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .flex()
                            .child(self.photo_grid(window, cx))
                            .child(self.detail_panel(cx))
                            .into_any_element()
                    })
                    .child(self.status_bar()),
            )
            .children(
                self.preview_overlay(cx)
                    .map(|overlay| deferred(overlay).with_priority(1)),
            )
            .children(
                self.settings_overlay(cx)
                    .map(|overlay| deferred(overlay).with_priority(2)),
            )
    }
}
