use gpui::WindowAppearance;

use super::branding::LogoVariant;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ThemeMode {
    #[default]
    System,
    Light,
    Deep,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ThemeColors {
    pub logo: LogoVariant,
    pub background: u32,
    pub surface: u32,
    pub sidebar: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub primary_soft: u32,
    pub warning: u32,
    pub danger: u32,
    pub danger_soft: u32,
    pub preview_background: u32,
    pub preview_scrim: u32,
    pub status_background: u32,
    pub score_background: u32,
    pub score_text: u32,
}

const LIGHT_COLORS: ThemeColors = ThemeColors {
    logo: LogoVariant::Light,
    background: 0xf3f3ef,
    surface: 0xffffff,
    sidebar: 0xe9ede7,
    text: 0x171a17,
    muted: 0x666f67,
    border: 0xd8ded6,
    primary: 0x317c59,
    on_primary: 0xffffff,
    primary_soft: 0xe1efe7,
    warning: 0x966016,
    danger: 0xb75b52,
    danger_soft: 0xf4e5e2,
    preview_background: 0xe7e8e2,
    preview_scrim: 0x171a1799,
    status_background: 0xf9f9f6,
    score_background: 0x171a17,
    score_text: 0xffffff,
};

const DEEP_COLORS: ThemeColors = ThemeColors {
    logo: LogoVariant::Deep,
    background: 0x101816,
    surface: 0x1b2722,
    sidebar: 0x111b1a,
    text: 0xedf2ed,
    muted: 0xa4afa7,
    border: 0x2c3c34,
    primary: 0x86d8bc,
    on_primary: 0x10241a,
    primary_soft: 0x253f31,
    warning: 0xeccb82,
    danger: 0xed9388,
    danger_soft: 0x482d2b,
    preview_background: 0x202c26,
    preview_scrim: 0x050907cc,
    status_background: 0x111b18,
    score_background: 0x0b120e,
    score_text: 0xedf2ed,
};

pub(super) struct Theme {
    mode: ThemeMode,
    system_appearance: WindowAppearance,
}

impl Theme {
    pub fn new(system_appearance: WindowAppearance) -> Self {
        Self {
            mode: ThemeMode::System,
            system_appearance,
        }
    }

    pub fn mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
    }

    pub fn set_system_appearance(&mut self, appearance: WindowAppearance) {
        self.system_appearance = appearance;
    }

    pub fn colors(&self) -> &'static ThemeColors {
        match self.mode {
            ThemeMode::Light => &LIGHT_COLORS,
            ThemeMode::Deep => &DEEP_COLORS,
            ThemeMode::System => match self.system_appearance {
                WindowAppearance::Light | WindowAppearance::VibrantLight => &LIGHT_COLORS,
                WindowAppearance::Dark | WindowAppearance::VibrantDark => &DEEP_COLORS,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_all_system_appearance_variants() {
        let mut theme = Theme::new(WindowAppearance::Light);
        assert_eq!(theme.mode(), ThemeMode::System);
        for appearance in [WindowAppearance::Light, WindowAppearance::VibrantLight] {
            theme.set_system_appearance(appearance);
            assert_eq!(theme.colors(), &LIGHT_COLORS);
        }
        for appearance in [WindowAppearance::Dark, WindowAppearance::VibrantDark] {
            theme.set_system_appearance(appearance);
            assert_eq!(theme.colors(), &DEEP_COLORS);
        }
    }

    #[test]
    fn manual_modes_ignore_system_changes() {
        let mut theme = Theme::new(WindowAppearance::Dark);
        theme.set_mode(ThemeMode::Light);
        theme.set_system_appearance(WindowAppearance::VibrantDark);
        assert_eq!(theme.colors(), &LIGHT_COLORS);
        theme.set_mode(ThemeMode::Deep);
        theme.set_system_appearance(WindowAppearance::Light);
        assert_eq!(theme.colors(), &DEEP_COLORS);
    }

    #[test]
    fn returning_to_system_uses_its_latest_appearance() {
        let mut theme = Theme::new(WindowAppearance::Light);
        theme.set_mode(ThemeMode::Light);
        theme.set_system_appearance(WindowAppearance::Dark);
        theme.set_mode(ThemeMode::System);
        assert_eq!(theme.colors(), &DEEP_COLORS);
    }

    #[test]
    fn logos_follow_the_selected_and_system_theme() {
        let mut theme = Theme::new(WindowAppearance::Dark);
        assert_eq!(theme.colors().logo, LogoVariant::Deep);
        let deep_background = theme.colors().background;

        theme.set_mode(ThemeMode::Deep);
        theme.set_system_appearance(WindowAppearance::Light);
        assert_eq!(theme.colors().logo, LogoVariant::Deep);
        assert_eq!(theme.colors().background, deep_background);

        theme.set_mode(ThemeMode::Light);
        assert_eq!(theme.colors().logo, LogoVariant::Light);
        theme.set_mode(ThemeMode::System);
        assert_eq!(theme.colors().logo, LogoVariant::Light);
        theme.set_system_appearance(WindowAppearance::Dark);
        assert_eq!(theme.colors().logo, LogoVariant::Deep);
    }
}
