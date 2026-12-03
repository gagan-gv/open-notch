mod config;
mod modules;
mod privacy;
pub mod theme;
pub mod updater;
mod window;

use config::Config;
use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{Application, CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

const APP_ID: &str = "com.github.open_notch.OpenNotch";

fn main() {
    // If not explicitly overridden and not built with layer-shell, default to
    // X11 / XWayland backend so window managers (Mutter, XFCE, i3, KWin) honor
    // top-center dock anchoring and always-on-top hints.
    #[cfg(not(feature = "layer-shell"))]
    {
        if std::env::var("GDK_BACKEND").is_err() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }

    let raw_args: Vec<String> = std::env::args().collect();
    let wants_replace = raw_args.iter().any(|a| a == "--replace");
    let mut flags = gtk4::gio::ApplicationFlags::ALLOW_REPLACEMENT;
    if wants_replace {
        flags |= gtk4::gio::ApplicationFlags::REPLACE;
    }

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();

    app.connect_startup(|_| {
        load_css();
        let initial_cfg = Config::load();
        theme::apply_theme(
            &initial_cfg.appearance.accent_theme,
            initial_cfg.appearance.shelf_opacity,
        );
        config::ensure_default_autostart();
        if let Some(display) = Display::default() {
            let icon_theme = gtk4::IconTheme::for_display(&display);
            icon_theme.add_search_path("resources/icons");
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    icon_theme.add_search_path(parent.join("resources/icons"));
                    if let Some(grandparent) = parent.parent() {
                        icon_theme.add_search_path(grandparent.join("share/icons"));
                    }
                }
            }
        }
    });

    app.connect_activate(|app| {
        let config = Config::load();
        window::build_ui(app, config);
    });

    let filtered_args: Vec<String> = raw_args.into_iter().filter(|a| a != "--replace").collect();
    app.run_with_args(&filtered_args);
}

fn load_css() {
    let provider = CssProvider::new();
    let css_data = include_str!("../resources/style.css");
    provider.load_from_string(css_data);

    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
