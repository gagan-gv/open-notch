use gtk4::gdk::Display;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub primary: &'static str,
    pub strong: &'static str,
    pub hover_strong: &'static str,
    pub soft_tint: &'static str,
    pub primary_rgb: &'static str,
    pub strong_rgb: &'static str,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset {
        id: "ocean_blue",
        label: "Ocean Blue",
        primary: "#38bdf8",
        strong: "#2563eb",
        hover_strong: "#1d4ed8",
        soft_tint: "#93c5fd",
        primary_rgb: "56, 189, 248",
        strong_rgb: "37, 99, 235",
    },
    ThemePreset {
        id: "cyber_mint",
        label: "Cyber Mint",
        primary: "#00ff9d",
        strong: "#059669",
        hover_strong: "#047857",
        soft_tint: "#6ee7b7",
        primary_rgb: "0, 255, 157",
        strong_rgb: "5, 150, 105",
    },
    ThemePreset {
        id: "violet_aurora",
        label: "Violet",
        primary: "#c084fc",
        strong: "#7c3aed",
        hover_strong: "#6d28d9",
        soft_tint: "#d8b4fe",
        primary_rgb: "192, 132, 252",
        strong_rgb: "124, 58, 237",
    },
    ThemePreset {
        id: "amber_glow",
        label: "Amber",
        primary: "#fb923c",
        strong: "#ea580c",
        hover_strong: "#c2410c",
        soft_tint: "#fdba74",
        primary_rgb: "251, 146, 60",
        strong_rgb: "234, 88, 12",
    },
    ThemePreset {
        id: "monochrome",
        label: "Mono",
        primary: "#e2e8f0",
        strong: "#475569",
        hover_strong: "#334155",
        soft_tint: "#cbd5e1",
        primary_rgb: "226, 232, 240",
        strong_rgb: "71, 85, 105",
    },
];

pub fn get_preset(id: &str) -> &'static ThemePreset {
    THEME_PRESETS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&THEME_PRESETS[0])
}

/// Generates dynamic GTK4 CSS overrides for accent colors and shelf glass opacity.
pub fn build_theme_css(accent_theme: &str, shelf_opacity: u32) -> String {
    let preset = get_preset(accent_theme);
    let alpha = (shelf_opacity.clamp(70, 100) as f64) / 100.0;

    format!(
        r#"
.modules-container {{
    background: rgba(11, 12, 16, {alpha:.2});
}}
.notch-pill.media-active {{
    border-color: rgba({p_rgb}, 0.35);
}}
.notch-pill.media-active .pill-icon,
.notch-pill.drops-active .pill-icon,
.settings-header-icon,
.settings-row-icon,
.agenda-empty-title,
.agenda-sys-badge,
.glance-weekday,
.pomodoro-mode-label {{
    color: {p};
}}
.pomodoro-mode-label {{
    background: rgba({p_rgb}, 0.14);
    border-color: rgba({p_rgb}, 0.28);
}}
.calendar-glance-card {{
    background: linear-gradient(145deg, rgba({s_rgb}, 0.22), rgba(255, 255, 255, 0.02));
}}
.agenda-item-time,
.mpris-app-badge,
.agenda-sync-btn {{
    color: {soft};
}}
.agenda-item-time {{
    background: rgba({s_rgb}, 0.22);
}}
.mpris-progress-bar progress {{
    background: linear-gradient(90deg, {s}, {p});
}}
.mpris-album-art.playing {{
    background: linear-gradient(135deg, {s}, {p});
    box-shadow: 0 6px 20px rgba({s_rgb}, 0.35);
}}
.notch-switcher button:checked,
.agenda-add-btn:hover,
.top-nav-badge,
.settings-switch:checked {{
    background: {s};
    color: #ffffff;
}}
.notch-switcher button:checked {{
    box-shadow: 0 2px 8px rgba({s_rgb}, 0.4);
}}
.agenda-sync-btn:hover {{
    background: rgba({s_rgb}, 0.3);
    color: #ffffff;
}}
.pomodoro-preset-active {{
    background: {s};
    color: #ffffff;
    border-color: {p};
    box-shadow: 0 2px 10px rgba({s_rgb}, 0.4);
}}
.pomodoro-btn-primary {{
    background: {s};
    color: #ffffff;
    box-shadow: 0 3px 12px rgba({s_rgb}, 0.4);
}}
.pomodoro-btn-primary:hover {{
    background: {hs};
    box-shadow: 0 4px 16px rgba({s_rgb}, 0.6);
}}
.drop-shelf-badge {{
    color: {p};
    background: rgba({p_rgb}, 0.12);
    border-color: rgba({p_rgb}, 0.25);
}}
.drop-shelf-empty:hover,
.drop-shelf-empty.drop-active,
.drop-shelf-widget.drop-active .drop-shelf-empty {{
    border-color: {p};
    background: rgba({p_rgb}, 0.08);
}}
.drop-card:hover {{
    border-color: rgba({p_rgb}, 0.45);
}}
.settings-pill-btn.pill-choice-active {{
    background: rgba({p_rgb}, 0.18);
    color: {p};
    border-color: rgba({p_rgb}, 0.55);
}}
.settings-subtab-btn.subtab-active {{
    background: rgba({p_rgb}, 0.16);
    color: {p};
    border-color: rgba({p_rgb}, 0.4);
}}
.notes-editor,
.notes-editor text {{
    caret-color: {p};
}}
"#,
        alpha = alpha,
        p = preset.primary,
        s = preset.strong,
        hs = preset.hover_strong,
        soft = preset.soft_tint,
        p_rgb = preset.primary_rgb,
        s_rgb = preset.strong_rgb,
    )
}

thread_local! {
    static THEME_PROVIDER: RefCell<Option<CssProvider>> = const { RefCell::new(None) };
}

/// Applies the selected theme and opacity live on the active GTK Display.
pub fn apply_theme(accent_theme: &str, shelf_opacity: u32) {
    let css = build_theme_css(accent_theme, shelf_opacity);
    THEME_PROVIDER.with(|cell| {
        let mut opt = cell.borrow_mut();
        let provider = opt.get_or_insert_with(|| {
            let p = CssProvider::new();
            if let Some(display) = Display::default() {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &p,
                    STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
            }
            p
        });
        provider.load_from_string(&css);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_lookup_and_fallback() {
        assert_eq!(get_preset("cyber_mint").primary, "#00ff9d");
        assert_eq!(get_preset("violet_aurora").strong, "#7c3aed");
        assert_eq!(get_preset("nonexistent").id, "ocean_blue");
    }

    #[test]
    fn test_build_theme_css_contains_opacity_and_accent() {
        let css = build_theme_css("cyber_mint", 85);
        assert!(css.contains("rgba(11, 12, 16, 0.85)"));
        assert!(css.contains("#00ff9d"));
        assert!(css.contains("#059669"));
        assert!(css.contains("#047857"));
        assert!(css.contains("0 3px 12px rgba(5, 150, 105, 0.4)"));
        assert!(!css.contains("37, 99, 235"));

        // Verify opacity clamping
        let clamped_low = build_theme_css("ocean_blue", 10);
        assert!(clamped_low.contains("rgba(11, 12, 16, 0.70)"));
        let clamped_high = build_theme_css("ocean_blue", 150);
        assert!(clamped_high.contains("rgba(11, 12, 16, 1.00)"));
    }
}
