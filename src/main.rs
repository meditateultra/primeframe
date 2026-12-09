#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod application;
mod domain;
mod infrastructure;
mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use application::PhotoService;
use infrastructure::nima::default_model_path;
use ui::PrimeFrame;

fn main() {
    Application::new().run(|cx: &mut App| {
        let service = PhotoService::new(default_model_path());
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1120.), px(700.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("PrimeFrame".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| PrimeFrame::new(service, window, cx)),
        )
        .expect("failed to open PrimeFrame window");
        cx.activate(true);
    });
}
