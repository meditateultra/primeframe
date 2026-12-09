use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px, rgb,
    rgba,
};

use crate::infrastructure::updater::{self, UpdateStatus};

use super::{PrimeFrame, components::action_button, theme::ThemeMode};

impl PrimeFrame {
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_id.is_some() {
            self.close_preview(window, cx);
        }
        self.settings_previous_focus = window.focused(cx);
        self.cancel_similarity_interaction();
        self.settings_open = true;
        window.focus(&self.settings_focus);
        if self.update_status != UpdateStatus::Checking {
            cx.spawn(async |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async { updater::read_token() })
                    .await;
                this.update(cx, |this, cx| {
                    match result {
                        Ok(token) => this.github_connected = token.is_some(),
                        Err(error) => this.update_status = UpdateStatus::Failed(error.to_string()),
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        if let Some(focus) = self.settings_previous_focus.take() {
            window.focus(&focus);
        } else {
            window.blur();
        }
        cx.notify();
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_status == UpdateStatus::Checking {
            return;
        }
        self.update_status = UpdateStatus::Checking;
        cx.notify();
        cx.spawn(async |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async {
                    updater::check().unwrap_or_else(|error| UpdateStatus::Failed(error.to_string()))
                })
                .await;
            this.update(cx, |this, cx| {
                this.update_status = status;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn connect_github(&mut self, cx: &mut Context<Self>) {
        if self.update_status == UpdateStatus::Checking {
            return;
        }
        let Some(token) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            self.update_status = UpdateStatus::Failed("请先复制 GitHub 授权令牌".into());
            cx.notify();
            return;
        };
        self.update_status = UpdateStatus::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let status = updater::check_with_token(&token)?;
                    updater::store_token(token.trim())?;
                    Ok::<_, anyhow::Error>(status)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(status) => {
                        this.github_connected = true;
                        this.update_status = status;
                    }
                    Err(error) => this.update_status = UpdateStatus::Failed(error.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn settings_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let colors = self.theme.colors();
        let checking = self.update_status == UpdateStatus::Checking;
        Some(
            div()
                .id("settings-overlay")
                .debug_selector(|| "settings-overlay".into())
                .absolute()
                .inset_0()
                .occlude()
                .track_focus(&self.settings_focus)
                .p_6()
                .bg(rgba(colors.preview_scrim))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.close_settings(window, cx);
                }))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_settings(window, cx);
                    }
                }))
                .child(
                    div()
                        .id("settings-panel")
                        .debug_selector(|| "settings-panel".into())
                        .w(px(560.))
                        .max_w_full()
                        .max_h_full()
                        .overflow_y_scroll()
                        .p_6()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.surface))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div().flex().items_center().justify_between()
                                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("设置"))
                                .child(action_button("关闭", false, colors)
                                    .id("close-settings")
                                    .on_click(cx.listener(|this, _, window, cx| this.close_settings(window, cx)))),
                        )
                        .child(self.theme_controls(cx))
                        .child(div().pt_4().border_t_1().border_color(rgb(colors.border))
                            .text_sm().font_weight(FontWeight::MEDIUM).child("更新"))
                        .child(div().text_sm().child(format!("当前版本 {}", updater::CURRENT_VERSION)))
                        .child(
                            div()
                                .id("auto-check-updates")
                                .debug_selector(|| "auto-check-updates".into())
                                .cursor_pointer()
                                .p_3()
                                .rounded_md()
                                .bg(rgb(colors.primary_soft))
                                .text_sm()
                                .child(if self.settings.auto_check_updates { "☑ 启动时自动检查更新" } else { "☐ 启动时自动检查更新" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.auto_check_updates = !this.settings.auto_check_updates;
                                    if let Err(error) = this.settings.save() {
                                        this.settings.auto_check_updates = !this.settings.auto_check_updates;
                                        this.update_status = UpdateStatus::Failed(error.to_string());
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .debug_selector(|| "update-status".into())
                                .text_sm()
                                .text_color(rgb(colors.primary))
                                .child(self.update_status.message()),
                        )
                        .child(
                            div().flex().gap_3()
                                .child(action_button(if checking { "检查中…" } else { "检查更新" }, true, colors)
                                    .id("check-updates")
                                    .debug_selector(|| "check-updates".into())
                                    .when(checking, |button| button.opacity(0.5))
                                    .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx))))
                                .when_some(match &self.update_status {
                                    UpdateStatus::Available { url, .. } => Some(url.clone()),
                                    _ => None,
                                }, |row, url| row.child(action_button("下载新版本", false, colors)
                                    .id("download-update")
                                    .on_click(move |_, _, cx| cx.open_url(&url)))),
                        )
                        .child(
                            div().pt_4().border_t_1().border_color(rgb(colors.border))
                                .flex().flex_col().gap_3()
                                .child(div().text_sm().child(if self.github_connected {
                                    "GitHub 更新 · 已授权"
                                } else { "GitHub 更新 · 未授权" }))
                                .child(div().text_xs().text_color(rgb(colors.muted)).child(
                                    "创建仅限 meditateultra/primeframe 仓库的令牌，授予 Contents 只读权限。复制令牌后点击“粘贴并授权”，保存到 macOS 钥匙串或 Windows 凭据管理器。"
                                ))
                                .child(div().flex().gap_2()
                                    .child(action_button("创建令牌", false, colors)
                                        .id("create-github-token")
                                        .on_click(|_, _, cx| cx.open_url(updater::TOKEN_URL)))
                                    .child(action_button("粘贴并授权", false, colors)
                                        .id("connect-github")
                                        .when(checking, |button| button.opacity(0.5))
                                        .on_click(cx.listener(|this, _, _, cx| this.connect_github(cx))))
                                    .when(self.github_connected, |row| row.child(
                                        action_button("清除授权", false, colors)
                                            .id("disconnect-github")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if this.update_status == UpdateStatus::Checking { return; }
                                                this.update_status = UpdateStatus::Checking;
                                                cx.notify();
                                                cx.spawn(async |this, cx| {
                                                    let result = cx.background_executor().spawn(async { updater::clear_token() }).await;
                                                    this.update(cx, |this, cx| {
                                                        match result {
                                                            Ok(()) => {
                                                                this.github_connected = false;
                                                                this.update_status = UpdateStatus::AuthorizationRequired;
                                                            }
                                                            Err(error) => this.update_status = UpdateStatus::Failed(error.to_string()),
                                                        }
                                                        cx.notify();
                                                    }).ok();
                                                }).detach();
                                            })),
                                    ))),
                        )
                        .child(div().text_xs().text_color(rgb(colors.muted)).child(
                            "发现新版本后打开 GitHub 下载对应安装包。照片评分和筛选始终在本机完成。"
                        )),
                )
                .into_any_element(),
        )
    }

    fn theme_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "theme-controls".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("主题"),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(self.theme_button(ThemeMode::System, "跟随系统", cx))
                    .child(self.theme_button(ThemeMode::Light, "浅色", cx))
                    .child(self.theme_button(ThemeMode::Deep, "深色", cx)),
            )
    }

    fn theme_button(
        &self,
        mode: ThemeMode,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.theme.colors();
        let active = self.theme.mode() == mode;
        div()
            .id(SharedString::from(format!("theme-{mode:?}")))
            .debug_selector(move || format!("theme-{mode:?}"))
            .flex_1()
            .h(px(34.))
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
            .text_sm()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.theme.set_mode(mode);
                cx.notify();
            }))
            .into_any_element()
    }
}
