use cpui::{Appearance, Color, Theme};

pub fn night_flight() -> Theme {
    let mut theme = Theme::dark()
        .with_accent(Color::hex(0x78AEF2))
        .with_font_size(16.0)
        .with_radius(10.0);
    theme.background = Color::hex(0x15171C);
    theme.foreground = Color::hex(0xD4D8DF);
    theme.surface = Color::hex(0x1B1E24);
    theme.muted = Color::hex(0x23272E);
    theme.muted_foreground = Color::hex(0x959CA8);
    theme.border = Color::hex(0x2A2E36);
    theme.border_strong = Color::hex(0x3A404C);
    theme.accent = Color::hex(0x78AEF2);
    theme.accent_hover = Color::hex(0x8CBCF5);
    theme.accent_active = Color::hex(0x5E97E0);
    theme.accent_foreground = Color::hex(0x10141A);
    theme.secondary = Color::hex(0x23272E);
    theme.secondary_foreground = Color::hex(0xD4D8DF);
    theme.danger = Color::hex(0xF07F7F);
    theme.danger_hover = Color::hex(0xF39999);
    theme.danger_active = Color::hex(0xD86A6A);
    theme.danger_foreground = Color::hex(0x1A1010);
    theme.success = Color::hex(0x5FBFA0);
    theme.success_foreground = Color::hex(0x0E1613);
    theme.warning = Color::hex(0xE2BA6A);
    theme.warning_foreground = Color::hex(0x1A160C);
    theme.ring = Color::hex(0x78AEF2);
    theme.selection = Color::hex(0x2C4468);
    theme.tooltip = Color::hex(0x23272E);
    theme.tooltip_foreground = Color::hex(0xD4D8DF);
    theme.shadow = Color::hex(0x000000).alpha(0.35);
    theme.scrim = Color::hex(0x0B0C10).alpha(0.55);
    theme.control_height_sm = 36.0;
    theme.control_height = 46.0;
    theme.control_height_lg = 54.0;
    theme.row_height = 44.0;
    theme.spacing = 8.0;
    theme.font_size_sm = 13.0;
    theme.font_size_heading = 20.0;
    theme.font_size_title = 28.0;
    theme
}

pub fn daylight() -> Theme {
    let mut theme = Theme::light()
        .with_accent(Color::hex(0x2B66D2))
        .with_font_size(16.0)
        .with_radius(10.0);
    theme.background = Color::hex(0xE9EBEF);
    theme.foreground = Color::hex(0x24272E);
    theme.surface = Color::hex(0xFBFBFC);
    theme.muted = Color::hex(0xF1F3F6);
    theme.muted_foreground = Color::hex(0x5C6370);
    theme.border = Color::hex(0xD5D9E0);
    theme.border_strong = Color::hex(0xB7BDC8);
    theme.accent = Color::hex(0x2B66D2);
    theme.accent_hover = Color::hex(0x3B74DC);
    theme.accent_active = Color::hex(0x2156B8);
    theme.accent_foreground = Color::hex(0xFFFFFF);
    theme.secondary = Color::hex(0xF1F3F6);
    theme.secondary_foreground = Color::hex(0x24272E);
    theme.danger = Color::hex(0xC2373A);
    theme.danger_hover = Color::hex(0xD0484B);
    theme.danger_active = Color::hex(0xA62E31);
    theme.danger_foreground = Color::hex(0xFFFFFF);
    theme.success = Color::hex(0x16805F);
    theme.success_foreground = Color::hex(0xFFFFFF);
    theme.warning = Color::hex(0x9A6200);
    theme.warning_foreground = Color::hex(0xFFFFFF);
    theme.ring = Color::hex(0x2B66D2);
    theme.selection = Color::hex(0xC9DCFA);
    theme.tooltip = Color::hex(0xFFFFFF);
    theme.tooltip_foreground = Color::hex(0x24272E);
    theme.shadow = Color::hex(0x24272E).alpha(0.10);
    theme.scrim = Color::hex(0x24272E).alpha(0.28);
    theme.control_height_sm = 36.0;
    theme.control_height = 46.0;
    theme.control_height_lg = 54.0;
    theme.row_height = 44.0;
    theme.spacing = 8.0;
    theme.font_size_sm = 13.0;
    theme.font_size_heading = 20.0;
    theme.font_size_title = 28.0;
    theme
}

pub fn appearance_for(dark: bool) -> Appearance {
    if dark {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}
