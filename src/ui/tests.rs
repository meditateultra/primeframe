use gpui::{Bounds, Modifiers, MouseButton, Pixels, TestAppContext, point, px, size};
use image::{Rgb, RgbImage};
use tempfile::TempDir;

use crate::{
    application::PhotoService,
    domain::{Decision, PhotoAsset, PhotoFilter, PhotoLibrary, PhotoScore},
};

use super::{
    PrimeFrame, scrollbar::ScrollbarGeometry, similarity_slider::distance_for_threshold,
    theme::ThemeMode,
};

fn photo_library(folder: &TempDir) -> PhotoLibrary {
    let photo_folder = folder
        .path()
        .join("旅行相册")
        .join("2026-12-04-camera-photos-with-jpeg-and-raw-files");
    std::fs::create_dir_all(&photo_folder).unwrap();
    let mut photos = Vec::new();
    for (id, (width, height)) in [(640, 160), (160, 640)].into_iter().enumerate() {
        let jpeg = photo_folder.join(format!(
            "photo-{id}-long-camera-filename-without-spaces-for-path-wrapping.jpg"
        ));
        RgbImage::from_pixel(width, height, Rgb([80, 120, 60]))
            .save(&jpeg)
            .unwrap();
        photos.push(PhotoAsset {
            id,
            stem: format!("photo-{id}"),
            relative_dir: Default::default(),
            jpeg,
            raw_files: Vec::new(),
            dimensions: Some((width, height)),
            score: None,
            decision: Decision::Unrated,
            similarity_decision: None,
        });
    }
    PhotoLibrary {
        root: folder.path().to_path_buf(),
        photos,
    }
}

#[gpui::test]
fn preview_opens_from_both_views_and_closes_without_clicking_through(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let library = photo_library(&folder);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view.selected_id = Some(0);
        view
    });
    cx.simulate_resize(size(px(1120.), px(700.)));
    cx.run_until_parked();
    let previous_focus = cx.update(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus);
        focus
    });

    let thumbnail = cx.debug_bounds("photo-preview-0").unwrap();
    cx.simulate_click(thumbnail.center(), Modifiers::none());
    cx.update(|window, cx| {
        let state = view.read(cx);
        assert_eq!(state.preview_id, Some(0));
        assert!(state.preview_focus.is_focused(window));
    });
    let image = cx.debug_bounds("photo-preview-image").unwrap();
    cx.simulate_click(image.center(), Modifiers::none());
    cx.read(|cx| {
        let state = view.read(cx);
        assert_eq!(state.preview_id, Some(0));
        assert_eq!(
            state.library.as_ref().unwrap().photos[0].decision,
            Decision::Unrated
        );
    });
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        assert_eq!(view.read(cx).preview_id, None);
        assert!(previous_focus.is_focused(window));
    });

    let detail = cx.debug_bounds("detail-photo-preview").unwrap();
    cx.simulate_click(detail.center(), Modifiers::none());
    cx.read(|cx| assert_eq!(view.read(cx).preview_id, Some(0)));
    let close = cx.debug_bounds("close-photo-preview").unwrap();
    cx.simulate_click(close.center(), Modifiers::none());
    cx.read(|cx| assert_eq!(view.read(cx).preview_id, None));

    cx.simulate_click(thumbnail.center(), Modifiers::none());
    cx.simulate_click(point(px(8.), px(8.)), Modifiers::none());
    cx.read(|cx| assert_eq!(view.read(cx).preview_id, None));
}

#[gpui::test]
fn previews_and_controls_fit_small_and_large_windows_in_both_themes(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let library = photo_library(&folder);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view.selected_id = Some(0);
        view
    });
    for mode in [ThemeMode::Light, ThemeMode::Deep] {
        for viewport in [size(px(1120.), px(700.)), size(px(1440.), px(900.))] {
            cx.update(|_, cx| {
                view.update(cx, |state, cx| {
                    state.theme.set_mode(mode);
                    cx.notify();
                });
            });
            cx.simulate_resize(viewport);
            cx.run_until_parked();
            let panel = cx.debug_bounds("detail-panel").unwrap();
            let detail = cx.debug_bounds("detail-photo-preview").unwrap();
            assert_eq!(panel.size.width, px(310.));
            assert_contains(panel, detail);
            let path = cx.debug_bounds("detail-photo-path").unwrap();
            assert_contains(panel, path);
            assert!(path.top() >= detail.bottom());
            assert!(path.size.width > px(200.));
            assert!(
                path.size.height > px(24.),
                "long path should wrap: {path:?}"
            );
            let button = cx.debug_bounds("filter-similar").unwrap();
            let help = cx.debug_bounds("similarity-help").unwrap();
            assert_contains(button, help);
            let rules = cx.debug_bounds("pick-rule-controls").unwrap();
            assert!(rules.right() <= panel.left());

            for id in [0, 1] {
                cx.update(|window, cx| {
                    view.update(cx, |state, cx| state.open_preview(id, window, cx));
                });
                cx.run_until_parked();
                let overlay = cx.debug_bounds("photo-preview-overlay").unwrap();
                let modal = cx.debug_bounds("photo-preview-panel").unwrap();
                let image = cx.debug_bounds("photo-preview-image").unwrap();
                assert_eq!(overlay.size, viewport);
                assert_contains(overlay, modal);
                assert_contains(modal, image);
                assert!(image.size.width > px(900.));
                assert!(image.size.height > px(500.));
                cx.simulate_keystrokes("escape");
            }
        }
    }
}

fn assert_contains(outer: Bounds<Pixels>, inner: Bounds<Pixels>) {
    assert!(inner.left() >= outer.left(), "{outer:?}, {inner:?}");
    assert!(inner.top() >= outer.top(), "{outer:?}, {inner:?}");
    assert!(inner.right() <= outer.right(), "{outer:?}, {inner:?}");
    assert!(inner.bottom() <= outer.bottom(), "{outer:?}, {inner:?}");
}

#[gpui::test]
fn ten_thousand_photos_only_render_visible_rows(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let mut library = photo_library(&folder);
    let first = library.photos[0].clone();
    library.photos = (0..10_000)
        .map(|id| {
            let mut photo = first.clone();
            photo.id = id;
            photo.stem = format!("{id:05}");
            photo
        })
        .collect();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("photo-preview-0").is_some());
    assert!(cx.debug_bounds("photo-preview-100").is_none());
    assert!(cx.debug_bounds("photo-preview-9999").is_none());
    cx.read(|cx| assert!(view.read(cx).thumbnails.read(cx).len() <= 64));

    let handle = cx.read(|cx| view.read(cx).gallery_scroll.0.borrow().base_handle.clone());
    let track = cx.debug_bounds("gallery-scrollbar").unwrap();
    let thumb = ScrollbarGeometry::new(track, &handle).unwrap().thumb;
    assert_contains(track, thumb);
    assert_eq!(thumb.size.height, px(24.));
    cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::none());
    let outside = point(track.left() - px(100.), track.bottom() + px(50.));
    cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(-handle.offset().y, handle.max_offset().height);
    assert!(cx.debug_bounds("photo-preview-9999").is_some());
    cx.read(|cx| assert!(view.read(cx).thumbnails.read(cx).len() <= 64));
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    cx.read(|cx| assert!(view.read(cx).scrollbar_drag.is_none()));
    cx.simulate_mouse_move(track.center(), None, Modifiers::none());
    assert_eq!(-handle.offset().y, handle.max_offset().height);

    cx.simulate_click(track.center(), Modifiers::none());
    cx.run_until_parked();
    let progress = -handle.offset().y / handle.max_offset().height;
    assert!((progress - 0.5).abs() < 0.001);
    let thumb = ScrollbarGeometry::new(track, &handle).unwrap().thumb;
    cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::none());
    let above = point(track.center().x, track.top() - px(50.));
    cx.simulate_mouse_move(above, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(above, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(handle.offset().y, px(0.));

    let position = cx.debug_bounds("virtual-photo-list").unwrap().center();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-528.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(handle.offset().y, px(-528.));
    assert!(ScrollbarGeometry::new(track, &handle).unwrap().thumb.top() > track.top());
    let sort = cx.debug_bounds("sort-Name").unwrap().center();
    cx.simulate_click(sort, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(handle.offset().y, px(0.));
    cx.simulate_click(track.center(), Modifiers::none());
    let filter = cx.debug_bounds("filter-Keep").unwrap().center();
    cx.simulate_click(filter, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(handle.offset().y, px(0.));
    assert!(ScrollbarGeometry::new(track, &handle).is_none());
}

#[gpui::test]
fn detail_scrollbar_is_independent_and_blocked_by_overlays(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let library = photo_library(&folder);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view.select_photo(Some(0));
        view
    });
    for mode in [ThemeMode::Light, ThemeMode::Deep] {
        cx.update(|_, cx| {
            view.update(cx, |state, cx| {
                state.theme.set_mode(mode);
                state.select_photo(Some(0));
                state.detail_scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            })
        });
        cx.simulate_resize(size(px(1120.), px(700.)));
        cx.run_until_parked();
        let handle = cx.read(|cx| view.read(cx).detail_scroll.clone());
        let gallery = cx.read(|cx| view.read(cx).gallery_scroll.0.borrow().base_handle.clone());
        let track = cx.debug_bounds("detail-scrollbar").unwrap();
        let preview = cx.debug_bounds("detail-photo-preview").unwrap();
        assert_eq!(preview.size.height, px(240.));
        assert!(track.top() >= preview.bottom());
        assert_contains(cx.debug_bounds("detail-panel").unwrap(), track);
        let thumb = ScrollbarGeometry::new(track, &handle).unwrap().thumb;
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::none());
        let bottom = point(track.center().x, track.bottom() + px(20.));
        cx.simulate_mouse_move(bottom, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(bottom, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(-handle.offset().y, handle.max_offset().height);
        assert_eq!(gallery.offset().y, px(0.));
        assert_eq!(cx.debug_bounds("detail-photo-preview").unwrap(), preview);
        let button = cx.debug_bounds("detail-decision-controls").unwrap();
        assert!(button.top() >= track.top() && button.bottom() <= track.bottom());
        cx.update(|_, cx| {
            view.update(cx, |state, cx| {
                state.select_photo(Some(1));
                cx.notify();
            })
        });
        cx.run_until_parked();
        assert_eq!(handle.offset().y, px(0.));

        cx.update(|window, cx| view.update(cx, |state, cx| state.open_preview(1, window, cx)));
        cx.run_until_parked();
        cx.simulate_click(track.center(), Modifiers::none());
        assert_eq!(handle.offset().y, px(0.));
        cx.read(|cx| assert!(view.read(cx).scrollbar_drag.is_none()));
        cx.simulate_keystrokes("escape");
        cx.update(|window, cx| view.update(cx, |state, cx| state.open_settings(window, cx)));
        cx.run_until_parked();
        cx.simulate_click(track.center(), Modifiers::none());
        assert_eq!(handle.offset().y, px(0.));
        cx.read(|cx| assert!(view.read(cx).scrollbar_drag.is_none()));
        cx.simulate_keystrokes("escape");

        let thumb = ScrollbarGeometry::new(track, &handle).unwrap().thumb;
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_resize(size(px(1120.), px(900.)));
        cx.run_until_parked();
        let track = cx.debug_bounds("detail-scrollbar").unwrap();
        assert!(ScrollbarGeometry::new(track, &handle).is_none());
        cx.simulate_mouse_up(track.center(), MouseButton::Left, Modifiers::none());
        cx.read(|cx| assert!(view.read(cx).scrollbar_drag.is_none()));
    }
}

#[gpui::test]
fn settings_show_update_status_and_restore_keyboard_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx)
    });
    cx.simulate_resize(size(px(1120.), px(700.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("theme-controls").is_none());
    let previous = cx.update(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus);
        focus
    });
    cx.run_until_parked();
    let button = cx.debug_bounds("open-settings").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert!(view.read(cx).settings_open);
        assert!(view.read(cx).settings_focus.is_focused(window));
        view.update(cx, |state, cx| {
            state.update_status = crate::infrastructure::updater::UpdateStatus::Available {
                version: "1.0.0".into(),
                url: crate::infrastructure::updater::RELEASES_URL.into(),
            };
            cx.notify();
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("update-status").is_some());
    assert!(cx.debug_bounds("check-updates").is_some());
    assert_contains(
        cx.debug_bounds("settings-overlay").unwrap(),
        cx.debug_bounds("settings-panel").unwrap(),
    );
    let panel = cx.debug_bounds("settings-panel").unwrap();
    let themes = cx.debug_bounds("theme-controls").unwrap();
    assert_contains(panel, themes);
    assert_contains(panel, cx.debug_bounds("check-updates").unwrap());
    for (mode, selector) in [
        (ThemeMode::Deep, "theme-Deep"),
        (ThemeMode::Light, "theme-Light"),
        (ThemeMode::System, "theme-System"),
    ] {
        let button = cx.debug_bounds(selector).unwrap();
        assert_contains(themes, button);
        cx.simulate_click(button.center(), Modifiers::none());
        cx.read(|cx| {
            assert_eq!(view.read(cx).theme.mode(), mode);
            assert!(view.read(cx).settings_open);
        });
    }
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        assert!(!view.read(cx).settings_open);
        assert!(previous.is_focused(window));
    });
}

#[gpui::test]
fn scrolling_through_photos_keeps_the_thumbnail_cache_bounded(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let mut library = photo_library(&folder);
    let first = library.photos[0].clone();
    library.photos = (0..200)
        .map(|id| {
            let mut photo = first.clone();
            photo.id = id;
            photo.stem = format!("{id:05}");
            photo.jpeg = folder.path().join(format!("{id:05}.jpg"));
            std::fs::copy(&first.jpeg, &photo.jpeg).unwrap();
            photo
        })
        .collect();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    let position = cx.debug_bounds("virtual-photo-list").unwrap().center();
    for _ in 0..15 {
        cx.simulate_event(gpui::ScrollWheelEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-528.))),
            ..Default::default()
        });
        cx.run_until_parked();
        cx.read(|cx| assert!(view.read(cx).thumbnails.read(cx).len() <= 64));
    }
    cx.read(|cx| assert_eq!(view.read(cx).thumbnails.read(cx).len(), 64));
    assert!(cx.debug_bounds("photo-preview-90").is_some());
}

#[gpui::test]
fn similarity_sidebar_runs_detection_and_shows_only_detected_survivors(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let mut library = photo_library(&folder);
    RgbImage::from_fn(256, 192, |x, y| {
        let value = if (x / 32 + y / 24) % 2 == 0 { 35 } else { 190 };
        Rgb([value, value, value])
    })
    .save(&library.photos[0].jpeg)
    .unwrap();
    let mut variant = image::open(&library.photos[0].jpeg).unwrap().to_rgb8();
    for (x, _, pixel) in variant.enumerate_pixels_mut() {
        if x < 128 {
            for channel in &mut pixel.0 {
                *channel = 255 - *channel;
            }
        }
    }
    variant.save(&library.photos[1].jpeg).unwrap();
    let mut skipped = library.photos[0].clone();
    skipped.id = 2;
    skipped.decision = Decision::Keep;
    library.photos.push(skipped);
    for (photo, mean) in library.photos.iter_mut().take(2).zip([8.0, 6.0]) {
        photo.score = Some(PhotoScore {
            mean,
            deviation: 1.0,
        });
    }
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view
    });
    cx.simulate_resize(size(px(1120.), px(700.)));
    cx.run_until_parked();
    for selector in [
        "filter-All",
        "filter-Keep",
        "filter-Reject",
        "filter-Unrated",
        "filter-Similarity",
    ] {
        assert_contains(
            cx.debug_bounds("sidebar").unwrap(),
            cx.debug_bounds(selector).unwrap(),
        );
    }
    let button = cx.debug_bounds("filter-Similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("similarity-empty").is_some());
    assert!(cx.debug_bounds("similarity-controls").is_some());
    cx.read(|cx| {
        assert_eq!(view.read(cx).selected_id, None);
        assert_eq!(view.read(cx).similarity_threshold, 2);
        assert_eq!(view.read(cx).similarity_distance(), 7);
    });
    let help = cx.debug_bounds("similarity-help").unwrap().center();
    cx.simulate_click(help, Modifiers::none());
    cx.read(|cx| {
        assert!(
            view.read(cx)
                .library
                .as_ref()
                .unwrap()
                .photos
                .iter()
                .all(|photo| photo.similarity_decision.is_none())
        );
    });
    let slider = cx.debug_bounds("similarity-slider").unwrap();
    cx.simulate_click(
        point(slider.left() + px(2.), slider.center().y),
        Modifiers::none(),
    );
    cx.read(|cx| assert_eq!(view.read(cx).similarity_distance(), 0));
    let button = cx.debug_bounds("run-similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    cx.read(|cx| {
        assert_eq!(
            view.read(cx)
                .visible_photos()
                .iter()
                .map(|photo| photo.id)
                .collect::<Vec<_>>(),
            [0, 1]
        );
    });
    cx.simulate_click(
        point(slider.right() - px(2.), slider.center().y),
        Modifiers::none(),
    );
    cx.read(|cx| assert_eq!(view.read(cx).similarity_distance(), 64));
    let button = cx.debug_bounds("run-similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    cx.read(|cx| {
        let state = view.read(cx);
        assert_eq!(state.filter, PhotoFilter::Similarity);
        assert_eq!(state.selected_id, Some(0));
        assert_eq!(
            state
                .visible_photos()
                .iter()
                .map(|photo| photo.id)
                .collect::<Vec<_>>(),
            [0]
        );
        assert_eq!(state.library.as_ref().unwrap().counts().kept, 2);
        assert_eq!(state.library.as_ref().unwrap().counts().similarity_kept, 1);
        assert!(state.progress.is_none());
        assert!(state.progress_task.is_none());
        assert!(!state.is_busy);
    });
    assert_contains(
        cx.debug_bounds("similarity-controls").unwrap(),
        cx.debug_bounds("run-similarity").unwrap(),
    );
    cx.simulate_click(
        point(slider.left() + px(2.), slider.center().y),
        Modifiers::none(),
    );
    let button = cx.debug_bounds("run-similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    cx.read(|cx| assert_eq!(view.read(cx).visible_photos().len(), 2));
    cx.simulate_click(
        point(slider.right() - px(2.), slider.center().y),
        Modifiers::none(),
    );
    let button = cx.debug_bounds("run-similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    let button = cx.debug_bounds("filter-Keep").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.read(|cx| assert_eq!(view.read(cx).visible_photos().len(), 2));
    let button = cx.debug_bounds("filter-Similarity").unwrap().center();
    cx.simulate_click(button, Modifiers::none());
    cx.update(|_, cx| view.update(cx, |state, cx| state.set_decision(0, Decision::Reject, cx)));
    cx.run_until_parked();
    cx.read(|cx| {
        assert!(view.read(cx).visible_photos().is_empty());
        assert_eq!(view.read(cx).selected_id, None);
    });
}

#[gpui::test]
fn progress_updates_fit_both_themes_and_stop_on_completion_and_scoring_failure(
    cx: &mut TestAppContext,
) {
    let folder = TempDir::new().unwrap();
    let library = photo_library(&folder);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view
    });
    for mode in [ThemeMode::Light, ThemeMode::Deep] {
        for viewport in [size(px(1120.), px(700.)), size(px(1440.), px(900.))] {
            for (label, preparing) in [("照片评分", true), ("相似去重", false)] {
                let progress = cx.update(|_, cx| {
                    view.update(cx, |state, cx| {
                        state.theme.set_mode(mode);
                        state.is_busy = true;
                        let progress = state.start_progress(label, 200, preparing, cx);
                        cx.notify();
                        progress
                    })
                });
                cx.simulate_resize(viewport);
                cx.run_until_parked();
                let footer = cx.debug_bounds("status-bar").unwrap();
                let track = cx.debug_bounds("task-progress-track").unwrap();
                assert_eq!(footer.size.height, px(82.));
                assert_contains(footer, cx.debug_bounds("task-progress").unwrap());
                assert_contains(footer, cx.debug_bounds("task-progress-label").unwrap());
                assert_contains(footer, track);
                assert_eq!(
                    cx.debug_bounds("task-progress-fill").unwrap().size.width,
                    px(0.)
                );
                assert_eq!(progress.lock().unwrap().preparing, preparing);

                progress.lock().unwrap().advance(50, 200);
                cx.executor()
                    .advance_clock(std::time::Duration::from_millis(100));
                cx.run_until_parked();
                let fill = cx.debug_bounds("task-progress-fill").unwrap();
                assert!((fill.size.width - track.size.width * 0.25).abs() < px(1.));
                assert_contains(track, fill);
                assert!(!progress.lock().unwrap().preparing);

                let button = cx.debug_bounds("open-settings").unwrap().center();
                cx.simulate_click(button, Modifiers::none());
                cx.run_until_parked();
                let theme = cx.debug_bounds("theme-Deep").unwrap().center();
                cx.simulate_click(theme, Modifiers::none());
                cx.read(|cx| {
                    assert_eq!(view.read(cx).theme.mode(), ThemeMode::Deep);
                    assert!(view.read(cx).is_busy);
                    assert!(view.read(cx).progress.is_some());
                });
                cx.simulate_keystrokes("escape");
                progress.lock().unwrap().advance(200, 200);
                cx.executor()
                    .advance_clock(std::time::Duration::from_millis(100));
                cx.run_until_parked();
                assert_eq!(
                    cx.debug_bounds("task-progress-fill").unwrap().size.width,
                    track.size.width
                );

                cx.update(|_, cx| {
                    view.update(cx, |state, cx| {
                        state.is_busy = false;
                        state.finish_progress();
                        cx.notify();
                    })
                });
                cx.run_until_parked();
                assert_eq!(cx.debug_bounds("status-bar").unwrap().size.height, px(34.));
                cx.read(|cx| {
                    assert!(view.read(cx).progress.is_none());
                    assert!(view.read(cx).progress_task.is_none());
                });
            }
        }
    }
    let score = cx.debug_bounds("score-all").unwrap().center();
    cx.simulate_click(score, Modifiers::none());
    cx.run_until_parked();
    cx.read(|cx| {
        let state = view.read(cx);
        assert!(!state.is_busy);
        assert!(state.progress.is_none());
        assert!(state.progress_task.is_none());
        assert_eq!(state.library.as_ref().unwrap().photos.len(), 2);
        assert!(
            state
                .library
                .as_ref()
                .unwrap()
                .photos
                .iter()
                .all(|photo| photo.score.is_none())
        );
    });
    assert_eq!(cx.debug_bounds("status-bar").unwrap().size.height, px(34.));
}

#[test]
fn similarity_threshold_maps_all_ten_steps_to_hamming_distance() {
    assert_eq!(
        (1..=10).map(distance_for_threshold).collect::<Vec<_>>(),
        [0, 7, 14, 21, 28, 36, 43, 50, 57, 64]
    );
    assert_eq!(distance_for_threshold(0), 0);
    assert_eq!(distance_for_threshold(u8::MAX), 64);
}

#[gpui::test]
fn similarity_slider_drags_clamps_and_handles_keyboard_and_help(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let library = photo_library(&folder);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = PrimeFrame::new(PhotoService::new("unused-model.onnx".into()), window, cx);
        view.library = Some(library);
        view.filter = PhotoFilter::Similarity;
        view
    });
    for mode in [ThemeMode::Light, ThemeMode::Deep] {
        for viewport in [size(px(1120.), px(700.)), size(px(1440.), px(900.))] {
            cx.update(|_, cx| {
                view.update(cx, |state, cx| {
                    state.theme.set_mode(mode);
                    cx.notify();
                })
            });
            cx.simulate_resize(viewport);
            cx.run_until_parked();
            let controls = cx.debug_bounds("similarity-controls").unwrap();
            let slider = cx.debug_bounds("similarity-slider").unwrap();
            let run = cx.debug_bounds("run-similarity").unwrap();
            assert_contains(controls, slider);
            assert_contains(controls, run);
            assert!(slider.right() < run.left());
            assert!(slider.size.width >= px(90.));

            cx.simulate_click(slider.center(), Modifiers::none());
            cx.update(|window, cx| {
                assert_eq!(view.read(cx).similarity_threshold, 6);
                assert!(view.read(cx).similarity_focus.is_focused(window));
                assert!(!view.read(cx).similarity_dragging);
            });
            cx.simulate_keystrokes("home left");
            cx.read(|cx| assert_eq!(view.read(cx).similarity_threshold, 1));
            cx.simulate_keystrokes("end right");
            cx.read(|cx| assert_eq!(view.read(cx).similarity_threshold, 10));
            cx.simulate_keystrokes("down");
            cx.read(|cx| assert_eq!(view.read(cx).similarity_threshold, 9));

            cx.simulate_mouse_down(slider.center(), MouseButton::Left, Modifiers::none());
            let outside = point(slider.right() + px(80.), slider.bottom() + px(80.));
            cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
            cx.read(|cx| {
                assert_eq!(view.read(cx).similarity_threshold, 10);
                assert_eq!(view.read(cx).similarity_distance(), 64);
            });
            let outside = point(slider.left() - px(80.), slider.top() - px(80.));
            cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
            cx.read(|cx| {
                assert_eq!(view.read(cx).similarity_threshold, 1);
                assert_eq!(view.read(cx).similarity_distance(), 0);
                assert!(!view.read(cx).similarity_dragging);
            });
            cx.simulate_mouse_move(slider.center(), None, Modifiers::none());
            cx.read(|cx| assert_eq!(view.read(cx).similarity_threshold, 1));

            let help = cx.debug_bounds("similarity-threshold-help").unwrap();
            cx.simulate_mouse_move(help.center(), None, Modifiers::none());
            cx.run_until_parked();
            cx.read(|cx| assert!(view.read(cx).similarity_help_visible));
            let tooltip = cx.debug_bounds("similarity-threshold-tooltip").unwrap();
            assert_contains(Bounds::new(point(px(0.), px(0.)), viewport), tooltip);
            assert!(tooltip.top() >= help.bottom());
            cx.simulate_click(help.center(), Modifiers::none());
            cx.read(|cx| {
                assert!(view.read(cx).similarity_help_visible);
                assert!(!view.read(cx).is_busy);
            });
            cx.simulate_mouse_move(slider.center(), None, Modifiers::none());
            cx.read(|cx| assert!(!view.read(cx).similarity_help_visible));
        }
    }
    let slider = cx.debug_bounds("similarity-slider").unwrap();
    cx.simulate_mouse_down(slider.center(), MouseButton::Left, Modifiers::none());
    cx.update(|_, cx| {
        view.update(cx, |state, cx| {
            state.is_busy = true;
            cx.notify();
        })
    });
    cx.simulate_mouse_move(slider.top_right(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(slider.top_right(), MouseButton::Left, Modifiers::none());
    cx.simulate_click(
        point(slider.left() + px(2.), slider.center().y),
        Modifiers::none(),
    );
    cx.simulate_keystrokes("end");
    cx.read(|cx| {
        assert_eq!(view.read(cx).similarity_threshold, 6);
        assert!(!view.read(cx).similarity_dragging);
    });
    cx.update(|window, cx| {
        view.update(cx, |state, cx| {
            state.is_busy = false;
            state.open_settings(window, cx);
        })
    });
    cx.run_until_parked();
    cx.simulate_click(slider.center(), Modifiers::none());
    cx.read(|cx| assert!(!view.read(cx).similarity_dragging));
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_down(slider.center(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(slider.center(), None, Modifiers::none());
    cx.read(|cx| assert!(!view.read(cx).similarity_dragging));
    cx.simulate_mouse_down(slider.center(), MouseButton::Left, Modifiers::none());
    let filter = cx.debug_bounds("filter-All").unwrap().center();
    cx.simulate_click(filter, Modifiers::none());
    cx.read(|cx| assert!(!view.read(cx).similarity_dragging));
}
