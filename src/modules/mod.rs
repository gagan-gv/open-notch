pub mod calendar;
pub mod calendar_sync;
pub mod clipboard;
pub mod dashboard;
pub mod drop_shelf;
pub mod mpris;
pub mod notes;
pub mod pomodoro;

use calendar::CalendarWidget;
use clipboard::ClipboardWidget;
use dashboard::DashboardWidget;
use drop_shelf::DropShelfWidget;
use mpris::MprisWidget;
use notes::NotesWidget;
use pomodoro::PomodoroWidget;

use crate::config::Config;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Grid, Image, Label, Orientation, Separator, Stack, Switch,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub struct ModulesContainer {
    pub container: GtkBox,
    #[allow(dead_code)]
    pub mpris: MprisWidget,
    pub drop_shelf: DropShelfWidget,
    #[allow(dead_code)]
    pub clipboard: ClipboardWidget,
    #[allow(dead_code)]
    pub stack: Stack,
    switch_to_drops_fn: Rc<dyn Fn()>,
}

impl ModulesContainer {
    pub fn new(shared_cfg: Rc<RefCell<Config>>, on_layout_change: Rc<dyn Fn()>) -> Self {
        let container = GtkBox::new(Orientation::Vertical, 6);
        container.add_css_class("modules-container");

        let mpris_widget = MprisWidget::new();
        let drop_shelf_widget = DropShelfWidget::new();
        let clipboard_widget = ClipboardWidget::new();

        // Start system clipboard monitor
        let clip_refresh_bg = clipboard_widget.refresh_ui_fn.clone();
        clipboard::start_clipboard_monitor(move || {
            clip_refresh_bg();
        });

        // ------------------------------------------------------------------
        // Top Navigation & Status Bar
        // ------------------------------------------------------------------
        let top_bar = GtkBox::new(Orientation::Horizontal, 8);
        top_bar.add_css_class("notch-top-bar");

        // Top Left: Quick View Switchers [ Home ] [ Drops ] [ Clipboard ] [ Focus ] [ Notes ]
        let nav_box = GtkBox::new(Orientation::Horizontal, 6);
        nav_box.set_halign(Align::Start);
        nav_box.set_valign(Align::Center);

        let home_btn = make_nav_btn("go-home-symbolic", "Dashboard (Media & Schedule)");
        home_btn.add_css_class("top-nav-active");

        let drops_box = GtkBox::new(Orientation::Horizontal, 4);
        drops_box.set_valign(Align::Center);
        let drops_icon = Image::from_icon_name("folder-download-symbolic");
        drops_icon.set_pixel_size(15);
        let drops_badge = Label::new(None);
        drops_badge.add_css_class("top-nav-badge");
        drops_badge.set_visible(false);
        drops_box.append(&drops_icon);
        drops_box.append(&drops_badge);
        let drops_btn = Button::new();
        drops_btn.set_child(Some(&drops_box));
        drops_btn.add_css_class("top-nav-btn");
        drops_btn.set_tooltip_text(Some("Drop Shelf (File Transit Tray)"));

        let clip_btn = make_nav_btn("edit-copy-symbolic", "Clipboard History");
        let focus_btn = make_nav_btn("alarm-symbolic", "Focus Timer");
        let notes_btn = make_nav_btn("document-edit-symbolic", "Quick Notes");

        nav_box.append(&home_btn);
        nav_box.append(&drops_btn);
        nav_box.append(&clip_btn);
        nav_box.append(&focus_btn);
        nav_box.append(&notes_btn);

        // Top Right: Live Battery Indicator + Settings Button
        let right_box = GtkBox::new(Orientation::Horizontal, 8);
        right_box.set_halign(Align::End);
        right_box.set_valign(Align::Center);
        right_box.set_hexpand(true);

        let battery_box = GtkBox::new(Orientation::Horizontal, 4);
        battery_box.set_halign(Align::End);
        battery_box.set_valign(Align::Center);
        battery_box.add_css_class("top-battery-badge");

        let battery_icon = Image::from_icon_name("battery-level-80-symbolic");
        battery_icon.set_pixel_size(14);
        battery_icon.add_css_class("battery-icon");

        let battery_label = Label::new(Some("100%"));
        battery_label.add_css_class("battery-text");

        battery_box.append(&battery_icon);
        battery_box.append(&battery_label);

        if let Some((pct, charging)) = dashboard::get_battery_info() {
            battery_label.set_text(&format!("{}%", pct));
            battery_icon.set_icon_name(Some(get_battery_icon_name(pct, charging)));
        }

        let bat_update_lbl = battery_label.clone();
        let bat_update_ico = battery_icon.clone();
        glib::timeout_add_local(Duration::from_secs(15), move || {
            if let Some((pct, charging)) = dashboard::get_battery_info() {
                bat_update_lbl.set_text(&format!("{}%", pct));
                bat_update_ico.set_icon_name(Some(get_battery_icon_name(pct, charging)));
            }
            glib::ControlFlow::Continue
        });

        let drops_badge_poller = drops_badge.clone();
        let drops_btn_poller = drops_btn.clone();
        glib::timeout_add_local(Duration::from_millis(500), move || {
            let count = drop_shelf::get_shelf_files().len();
            if count > 0 {
                drops_badge_poller.set_text(&count.to_string());
                drops_badge_poller.set_visible(true);
                drops_btn_poller.add_css_class("has-drops");
            } else {
                drops_badge_poller.set_visible(false);
                drops_btn_poller.remove_css_class("has-drops");
            }
            glib::ControlFlow::Continue
        });

        right_box.append(&battery_box);

        let settings_icon = Image::from_icon_name("preferences-system-symbolic");
        settings_icon.set_pixel_size(14);
        let settings_btn = Button::new();
        settings_btn.set_child(Some(&settings_icon));
        settings_btn.add_css_class("top-settings-btn");
        settings_btn.set_tooltip_text(Some("Settings & Preferences"));

        right_box.append(&settings_btn);

        top_bar.append(&nav_box);
        top_bar.append(&right_box);

        // ------------------------------------------------------------------
        // Main Stack (Dashboard view by default)
        // ------------------------------------------------------------------
        let stack = Stack::new();
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        stack.set_transition_duration(200);

        let dashboard_widget = DashboardWidget::new(&mpris_widget, Rc::clone(&shared_cfg));
        stack.add_named(&dashboard_widget.container, Some("dashboard"));
        stack.add_named(&drop_shelf_widget.container, Some("drops"));
        stack.add_named(&clipboard_widget.container, Some("clipboard"));

        let (work_min, break_min) = {
            let cfg = shared_cfg.borrow();
            (cfg.pomodoro.work_duration_min, cfg.pomodoro.break_duration_min)
        };
        let pomodoro_widget = PomodoroWidget::new(work_min, break_min);
        stack.add_named(&pomodoro_widget.container, Some("pomodoro"));

        let notes_widget = NotesWidget::new();
        stack.add_named(&notes_widget.container, Some("notes"));

        let calendar_widget = CalendarWidget::new();
        stack.add_named(&calendar_widget.container, Some("calendar"));

        let nav_buttons = vec![
            home_btn.clone(),
            drops_btn.clone(),
            clip_btn.clone(),
            focus_btn.clone(),
            notes_btn.clone(),
            settings_btn.clone(),
        ];

        let sync_nav_visibility: Rc<dyn Fn()> = {
            let cfg_ref = Rc::clone(&shared_cfg);
            let d_btn = drops_btn.clone();
            let c_btn = clip_btn.clone();
            let f_btn = focus_btn.clone();
            let n_btn = notes_btn.clone();
            Rc::new(move || {
                let cfg = cfg_ref.borrow();
                d_btn.set_visible(cfg.modules.enable_drops);
                c_btn.set_visible(cfg.modules.enable_clipboard);
                f_btn.set_visible(cfg.modules.enable_pomodoro);
                n_btn.set_visible(cfg.modules.enable_notes);
            })
        };
        sync_nav_visibility();

        let settings_view = build_settings_view(
            &settings_btn,
            Rc::clone(&shared_cfg),
            Rc::clone(&sync_nav_visibility),
            Rc::clone(&on_layout_change),
        );
        stack.add_named(&settings_view, Some("settings"));
        stack.set_visible_child_name("dashboard");

        // Unified tab switcher helper
        let select_tab = |btn: &Button, page: &'static str| {
            let stack_c = stack.clone();
            let btn_c = btn.clone();
            let all_btns = nav_buttons.clone();
            move || {
                stack_c.set_visible_child_name(page);
                for b in &all_btns {
                    b.remove_css_class("top-nav-active");
                }
                btn_c.add_css_class("top-nav-active");
            }
        };

        let on_home = select_tab(&home_btn, "dashboard");
        home_btn.connect_clicked(move |_| on_home());

        let on_drops = select_tab(&drops_btn, "drops");
        let drop_shelf_refresh = drop_shelf_widget.refresh_ui_fn.clone();
        drops_btn.connect_clicked(move |_| {
            on_drops();
            drop_shelf_refresh();
        });

        let on_clip = select_tab(&clip_btn, "clipboard");
        let clip_refresh_click = clipboard_widget.refresh_ui_fn.clone();
        clip_btn.connect_clicked(move |_| {
            on_clip();
            clip_refresh_click();
        });

        let on_focus = select_tab(&focus_btn, "pomodoro");
        focus_btn.connect_clicked(move |_| on_focus());

        let on_notes = select_tab(&notes_btn, "notes");
        let notes_tv = notes_widget.text_view.clone();
        notes_btn.connect_clicked(move |_| {
            on_notes();
            notes_tv.grab_focus();
            crate::window::position::grab_x11_input_focus();
        });

        let stack_set = stack.clone();
        let all_set = nav_buttons.clone();
        let hb_s = home_btn.clone();
        let sb_s = settings_btn.clone();
        settings_btn.connect_clicked(move |_| {
            if stack_set.visible_child_name().as_deref() == Some("settings") {
                stack_set.set_visible_child_name("dashboard");
                for b in &all_set {
                    b.remove_css_class("top-nav-active");
                }
                hb_s.add_css_class("top-nav-active");
            } else {
                stack_set.set_visible_child_name("settings");
                for b in &all_set {
                    b.remove_css_class("top-nav-active");
                }
                sb_s.add_css_class("top-nav-active");
            }
        });

        let on_drops_ext = select_tab(&drops_btn, "drops");
        let switch_to_drops_fn: Rc<dyn Fn()> = Rc::new(move || {
            on_drops_ext();
        });

        container.append(&top_bar);
        container.append(&stack);

        Self {
            container,
            mpris: mpris_widget,
            drop_shelf: drop_shelf_widget,
            clipboard: clipboard_widget,
            stack,
            switch_to_drops_fn,
        }
    }

    pub fn switch_to_drops(&self) {
        (self.switch_to_drops_fn)();
    }
}

fn make_nav_btn(icon_name: &str, tooltip: &str) -> Button {
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(15);
    let btn = Button::new();
    btn.set_child(Some(&icon));
    btn.add_css_class("top-nav-btn");
    btn.set_tooltip_text(Some(tooltip));
    btn
}

fn get_battery_icon_name(pct: u32, charging: bool) -> &'static str {
    if charging {
        if pct >= 90 {
            "battery-level-100-charging-symbolic"
        } else if pct >= 70 {
            "battery-level-80-charging-symbolic"
        } else if pct >= 50 {
            "battery-level-60-charging-symbolic"
        } else if pct >= 30 {
            "battery-level-30-charging-symbolic"
        } else {
            "battery-level-10-charging-symbolic"
        }
    } else {
        if pct >= 90 {
            "battery-level-100-symbolic"
        } else if pct >= 70 {
            "battery-level-80-symbolic"
        } else if pct >= 50 {
            "battery-level-60-symbolic"
        } else if pct >= 30 {
            "battery-level-30-symbolic"
        } else {
            "battery-level-10-symbolic"
        }
    }
}

fn make_setting_row_shell(icon_name: &str, title: &str, subtitle: &str) -> (GtkBox, GtkBox) {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.set_valign(Align::Center);
    row.set_halign(Align::Fill);
    row.add_css_class("settings-item-row");

    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(15);
    icon.add_css_class("settings-row-icon");

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_halign(Align::Start);
    text_col.set_hexpand(true);

    let title_lbl = Label::new(Some(title));
    title_lbl.add_css_class("settings-row-label");
    title_lbl.set_halign(Align::Start);

    let desc_lbl = Label::new(Some(subtitle));
    desc_lbl.add_css_class("settings-row-sub");
    desc_lbl.set_halign(Align::Start);

    text_col.append(&title_lbl);
    text_col.append(&desc_lbl);

    row.append(&icon);
    row.append(&text_col);
    (row, text_col)
}

fn make_pill_selector<T: Copy + PartialEq + 'static>(
    options: &[(&str, T)],
    initial: T,
    on_select: Rc<dyn Fn(T)>,
) -> GtkBox {
    let pill_group = GtkBox::new(Orientation::Horizontal, 4);
    pill_group.set_valign(Align::Center);

    let buttons: Rc<RefCell<Vec<Button>>> = Rc::new(RefCell::new(Vec::with_capacity(options.len())));

    for &(label, value) in options {
        let btn = Button::with_label(label);
        btn.add_css_class("settings-pill-btn");
        if value == initial {
            btn.add_css_class("pill-choice-active");
        }
        buttons.borrow_mut().push(btn.clone());

        let btns_ref = Rc::clone(&buttons);
        let cb = Rc::clone(&on_select);
        btn.connect_clicked(move |clicked| {
            for b in btns_ref.borrow().iter() {
                b.remove_css_class("pill-choice-active");
            }
            clicked.add_css_class("pill-choice-active");
            cb(value);
        });

        pill_group.append(&btn);
    }

    pill_group
}

fn make_compact_module_toggle(
    icon_name: &str,
    label: &str,
    initial: bool,
    on_toggle: impl Fn(bool) + 'static,
) -> GtkBox {
    let card = GtkBox::new(Orientation::Horizontal, 8);
    card.set_valign(Align::Center);
    card.set_halign(Align::Fill);
    card.set_hexpand(true);
    card.add_css_class("settings-module-tile");

    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(14);
    icon.add_css_class("settings-row-icon");

    let lbl = Label::new(Some(label));
    lbl.add_css_class("settings-module-label");
    lbl.set_halign(Align::Start);
    lbl.set_hexpand(true);

    let sw = Switch::new();
    sw.set_valign(Align::Center);
    sw.add_css_class("settings-switch");
    sw.set_active(initial);
    sw.connect_state_set(move |_, active| {
        on_toggle(active);
        glib::Propagation::Proceed
    });

    card.append(&icon);
    card.append(&lbl);
    card.append(&sw);
    card
}

fn build_settings_view(
    settings_btn: &Button,
    shared_cfg: Rc<RefCell<Config>>,
    sync_nav_visibility: Rc<dyn Fn()>,
    on_layout_change: Rc<dyn Fn()>,
) -> GtkBox {
    let container = GtkBox::new(Orientation::Vertical, 6);
    container.set_valign(Align::Center);
    container.set_halign(Align::Center);
    container.set_hexpand(true);
    container.set_vexpand(true);
    container.set_size_request(560, -1);
    container.add_css_class("settings-view-card");

    // 1. Header: [ Preferences ]   [ General | Modules | Appearance ]   [ v0.2.0 ]
    let header_row = GtkBox::new(Orientation::Horizontal, 8);
    header_row.set_valign(Align::Center);
    header_row.set_halign(Align::Fill);

    let title_icon = Image::from_icon_name("preferences-system-symbolic");
    title_icon.set_pixel_size(15);
    title_icon.add_css_class("settings-header-icon");

    let title_lbl = Label::new(Some("Preferences"));
    title_lbl.add_css_class("settings-header-title");
    title_lbl.set_halign(Align::Start);

    // Subtab switcher
    let subtab_bar = GtkBox::new(Orientation::Horizontal, 4);
    subtab_bar.set_halign(Align::Center);
    subtab_bar.set_hexpand(true);

    let gen_tab_btn = Button::with_label("General");
    let mod_tab_btn = Button::with_label("Modules");
    let app_tab_btn = Button::with_label("Appearance");
    for b in [&gen_tab_btn, &mod_tab_btn, &app_tab_btn] {
        b.add_css_class("settings-subtab-btn");
        subtab_bar.append(b);
    }
    gen_tab_btn.add_css_class("subtab-active");

    let cur_ver_str = format!("v{}", crate::updater::CURRENT_VERSION);
    let version_badge = Label::new(Some(&cur_ver_str));
    version_badge.add_css_class("settings-version-badge");

    header_row.append(&title_icon);
    header_row.append(&title_lbl);
    header_row.append(&subtab_bar);
    header_row.append(&version_badge);

    let sep1 = Separator::new(Orientation::Horizontal);
    sep1.add_css_class("settings-separator");

    let sub_stack = Stack::new();
    sub_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    sub_stack.set_transition_duration(140);

    // ------------------------------------------------------------------
    // Tab 1: General (Autostart, Hover Delay, Updates, Quit)
    // ------------------------------------------------------------------
    let general_page = GtkBox::new(Orientation::Vertical, 6);

    // Autostart Row
    let (autostart_row, _) = make_setting_row_shell(
        "system-run-symbolic",
        "Start at Login",
        "Launch OpenNotch automatically on boot",
    );
    let autostart_switch = Switch::new();
    autostart_switch.set_valign(Align::Center);
    autostart_switch.add_css_class("settings-switch");
    autostart_switch.set_active(crate::config::is_autostart_enabled());
    let cfg_auto = Rc::clone(&shared_cfg);
    autostart_switch.connect_state_set(move |_, active| {
        crate::config::set_autostart_enabled(active);
        cfg_auto.borrow_mut().general.autostart = active;
        glib::Propagation::Proceed
    });
    autostart_row.append(&autostart_switch);

    // Hover Collapse Delay Row
    let (debounce_row, _) = make_setting_row_shell(
        "preferences-desktop-accessibility-symbolic",
        "Hover Collapse Delay",
        "Wait time before sliding closed",
    );
    let current_debounce = shared_cfg.borrow().general.hover_debounce_ms;
    let debounce_selector = make_pill_selector(
        &[("150ms", 150u64), ("300ms", 300), ("500ms", 500), ("750ms", 750)],
        current_debounce,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let layout_cb = Rc::clone(&on_layout_change);
            Rc::new(move |ms| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.general.hover_debounce_ms = ms;
                    cfg.save();
                }
                layout_cb();
            })
        },
    );
    debounce_row.append(&debounce_selector);

    // Updates Row
    let update_row = GtkBox::new(Orientation::Horizontal, 10);
    update_row.set_valign(Align::Center);
    update_row.set_halign(Align::Fill);
    update_row.add_css_class("settings-item-row");

    let update_icon = Image::from_icon_name("software-update-available-symbolic");
    update_icon.set_pixel_size(15);
    update_icon.add_css_class("settings-row-icon");

    let update_text_col = GtkBox::new(Orientation::Vertical, 1);
    update_text_col.set_halign(Align::Start);
    update_text_col.set_hexpand(true);

    let update_title = Label::new(Some("Software Updates"));
    update_title.add_css_class("settings-row-label");
    update_title.set_halign(Align::Start);

    let default_status = format!("v{} • Up to date", crate::updater::CURRENT_VERSION);
    let update_sub = Label::new(Some(&default_status));
    update_sub.add_css_class("settings-row-sub");
    update_sub.set_halign(Align::Start);

    update_text_col.append(&update_title);
    update_text_col.append(&update_sub);

    let check_btn = Button::with_label("Check for Updates");
    check_btn.set_valign(Align::Center);
    check_btn.add_css_class("settings-update-btn");

    update_row.append(&update_icon);
    update_row.append(&update_text_col);
    update_row.append(&check_btn);

    let details_row = GtkBox::new(Orientation::Horizontal, 8);
    details_row.set_halign(Align::End);
    details_row.set_visible(false);

    let s_lbl = update_sub.clone();
    let c_btn = check_btn.clone();
    let d_row = details_row.clone();
    let top_btn = settings_btn.clone();

    let trigger_check = std::rc::Rc::new(move || {
        c_btn.set_sensitive(false);
        c_btn.set_label("Checking...");
        s_lbl.set_text("Checking GitHub for updates...");
        s_lbl.remove_css_class("settings-update-highlight");

        let s_lbl_clone = s_lbl.clone();
        let c_btn_clone = c_btn.clone();
        let d_row_clone = d_row.clone();
        let top_btn_clone = top_btn.clone();

        let (tx, rx) = std::sync::mpsc::channel::<crate::updater::UpdateStatus>();

        std::thread::spawn(move || {
            let status = crate::updater::check_updates_sync();
            let _ = tx.send(status);
        });

        glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
            match rx.try_recv() {
                Ok(status) => {
                    c_btn_clone.set_sensitive(true);
                    c_btn_clone.set_label("Check for Updates");

                    match status {
                        crate::updater::UpdateStatus::UpToDate(ver) => {
                            s_lbl_clone.set_text(&format!("v{} • You're on the latest version", ver));
                            s_lbl_clone.remove_css_class("settings-update-highlight");
                            top_btn_clone.remove_css_class("has-update");
                            d_row_clone.set_visible(false);
                        }
                        crate::updater::UpdateStatus::UpdateAvailable(info) => {
                            s_lbl_clone.set_text(&format!("🌟 {} is available!", info.tag_name));
                            s_lbl_clone.add_css_class("settings-update-highlight");
                            top_btn_clone.add_css_class("has-update");

                            while let Some(child) = d_row_clone.first_child() {
                                d_row_clone.remove(&child);
                            }

                            if info.deb_url.is_some() || info.tarball_url.is_some() {
                                let install_btn = Button::with_label("Update & Restart");
                                install_btn.add_css_class("settings-deb-btn");

                                let info_install = info.clone();
                                let s_lbl_inst = s_lbl_clone.clone();
                                let c_btn_inst = c_btn_clone.clone();
                                let i_btn_ref = install_btn.clone();

                                install_btn.connect_clicked(move |_| {
                                    i_btn_ref.set_sensitive(false);
                                    c_btn_inst.set_sensitive(false);
                                    i_btn_ref.set_label("Installing...");
                                    s_lbl_inst.set_text(&format!(
                                        "Downloading & installing {}...",
                                        info_install.tag_name
                                    ));

                                    let (utx, urx) = std::sync::mpsc::channel::<Result<(), String>>();
                                    let release_payload = info_install.clone();
                                    std::thread::spawn(move || {
                                        let res = crate::updater::install_update_sync(&release_payload);
                                        let _ = utx.send(res);
                                    });

                                    let s_lbl_poll = s_lbl_inst.clone();
                                    let c_btn_poll = c_btn_inst.clone();
                                    let i_btn_poll = i_btn_ref.clone();

                                    glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
                                        match urx.try_recv() {
                                            Ok(Ok(())) => {
                                                s_lbl_poll.set_text("✅ Updated! Restarting OpenNotch...");
                                                crate::updater::restart_into_updated_app();
                                                glib::timeout_add_local_once(
                                                    std::time::Duration::from_millis(150),
                                                    || std::process::exit(0),
                                                );
                                                glib::ControlFlow::Break
                                            }
                                            Ok(Err(err)) => {
                                                i_btn_poll.set_sensitive(true);
                                                c_btn_poll.set_sensitive(true);
                                                i_btn_poll.set_label("Retry Update");
                                                s_lbl_poll.set_text(&format!("Update failed: {}", err));
                                                glib::ControlFlow::Break
                                            }
                                            Err(std::sync::mpsc::TryRecvError::Empty) => {
                                                glib::ControlFlow::Continue
                                            }
                                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                                i_btn_poll.set_sensitive(true);
                                                c_btn_poll.set_sensitive(true);
                                                i_btn_poll.set_label("Retry Update");
                                                s_lbl_poll.set_text("Update failed unexpectedly");
                                                glib::ControlFlow::Break
                                            }
                                        }
                                    });
                                });

                                d_row_clone.append(&install_btn);
                            }

                            let view_btn = Button::with_label("Release Notes");
                            view_btn.add_css_class("settings-release-btn");
                            let url = info.html_url.clone();
                            view_btn.connect_clicked(move |_| {
                                crate::updater::open_url(&url);
                            });
                            d_row_clone.append(&view_btn);

                            d_row_clone.set_visible(true);
                        }
                        crate::updater::UpdateStatus::Error(_) => {
                            s_lbl_clone.set_text("Offline / Check failed");
                            s_lbl_clone.remove_css_class("settings-update-highlight");
                        }
                        _ => {}
                    }
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    c_btn_clone.set_sensitive(true);
                    c_btn_clone.set_label("Check for Updates");
                    s_lbl_clone.set_text("Offline / Check failed");
                    glib::ControlFlow::Break
                }
            }
        });
    });

    let tc = trigger_check.clone();
    check_btn.connect_clicked(move |_| {
        tc();
    });

    if crate::updater::should_auto_check(24) {
        let tc_auto = trigger_check.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            tc_auto();
        });
    }

    let sep_gen = Separator::new(Orientation::Horizontal);
    sep_gen.add_css_class("settings-separator");

    // Bottom Actions Row
    let actions_row = GtkBox::new(Orientation::Horizontal, 10);
    actions_row.set_valign(Align::Center);
    actions_row.set_halign(Align::Fill);

    let info_box = GtkBox::new(Orientation::Horizontal, 6);
    info_box.set_valign(Align::Center);
    info_box.set_hexpand(true);

    let info_icon = Image::from_icon_name("dialog-information-symbolic");
    info_icon.set_pixel_size(14);
    info_icon.add_css_class("settings-info-icon");

    let info_lbl = Label::new(Some("Stored locally in ~/.config/open-notch/"));
    info_lbl.add_css_class("settings-info-text");

    info_box.append(&info_icon);
    info_box.append(&info_lbl);

    let quit_btn = Button::new();
    let quit_box = GtkBox::new(Orientation::Horizontal, 6);
    quit_box.set_halign(Align::Center);
    quit_box.set_valign(Align::Center);

    let quit_icon = Image::from_icon_name("application-exit-symbolic");
    quit_icon.set_pixel_size(13);
    let quit_lbl = Label::new(Some("Quit OpenNotch"));

    quit_box.append(&quit_icon);
    quit_box.append(&quit_lbl);
    quit_btn.set_child(Some(&quit_box));
    quit_btn.add_css_class("settings-quit-btn");
    quit_btn.set_tooltip_text(Some("Close OpenNotch application"));
    quit_btn.connect_clicked(|_| {
        std::process::exit(0);
    });

    actions_row.append(&info_box);
    actions_row.append(&quit_btn);

    general_page.append(&autostart_row);
    general_page.append(&debounce_row);
    general_page.append(&update_row);
    general_page.append(&details_row);
    general_page.append(&sep_gen);
    general_page.append(&actions_row);

    // ------------------------------------------------------------------
    // Tab 2: Modules (Live visibility toggles for Shelf & Dashboard)
    // ------------------------------------------------------------------
    let modules_page = GtkBox::new(Orientation::Vertical, 8);
    modules_page.set_valign(Align::Center);

    let mod_grid = Grid::new();
    mod_grid.set_row_spacing(8);
    mod_grid.set_column_spacing(10);
    mod_grid.set_column_homogeneous(true);

    let cfg_snap = shared_cfg.borrow().modules.clone();

    let t_media = make_compact_module_toggle(
        "audio-x-generic-symbolic",
        "Media Player",
        cfg_snap.enable_media,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            move |active| {
                let mut cfg = cfg_ref.borrow_mut();
                cfg.modules.enable_media = active;
                cfg.save();
            }
        },
    );
    let t_cal = make_compact_module_toggle(
        "x-office-calendar-symbolic",
        "Calendar",
        cfg_snap.enable_calendar,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            move |active| {
                let mut cfg = cfg_ref.borrow_mut();
                cfg.modules.enable_calendar = active;
                cfg.save();
            }
        },
    );
    let t_drops = make_compact_module_toggle(
        "folder-download-symbolic",
        "Drop Shelf",
        cfg_snap.enable_drops,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let sync_cb = Rc::clone(&sync_nav_visibility);
            move |active| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.modules.enable_drops = active;
                    cfg.save();
                }
                sync_cb();
            }
        },
    );
    let t_clip = make_compact_module_toggle(
        "edit-copy-symbolic",
        "Clipboard",
        cfg_snap.enable_clipboard,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let sync_cb = Rc::clone(&sync_nav_visibility);
            move |active| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.modules.enable_clipboard = active;
                    cfg.save();
                }
                sync_cb();
            }
        },
    );
    let t_pomo = make_compact_module_toggle(
        "alarm-symbolic",
        "Focus Timer",
        cfg_snap.enable_pomodoro,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let sync_cb = Rc::clone(&sync_nav_visibility);
            move |active| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.modules.enable_pomodoro = active;
                    cfg.save();
                }
                sync_cb();
            }
        },
    );
    let t_notes = make_compact_module_toggle(
        "document-edit-symbolic",
        "Quick Notes",
        cfg_snap.enable_notes,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let sync_cb = Rc::clone(&sync_nav_visibility);
            move |active| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.modules.enable_notes = active;
                    cfg.save();
                }
                sync_cb();
            }
        },
    );

    mod_grid.attach(&t_media, 0, 0, 1, 1);
    mod_grid.attach(&t_cal, 1, 0, 1, 1);
    mod_grid.attach(&t_drops, 0, 1, 1, 1);
    mod_grid.attach(&t_clip, 1, 1, 1, 1);
    mod_grid.attach(&t_pomo, 0, 2, 1, 1);
    mod_grid.attach(&t_notes, 1, 2, 1, 1);

    let mod_hint = Label::new(Some("Toggle tabs and dashboard widgets instantly"));
    mod_hint.add_css_class("settings-info-text");
    mod_hint.set_halign(Align::Center);

    modules_page.append(&mod_grid);
    modules_page.append(&mod_hint);

    // ------------------------------------------------------------------
    // Tab 3: Appearance (Accent Theme, Pill Width, Shelf Opacity)
    // ------------------------------------------------------------------
    let appearance_page = GtkBox::new(Orientation::Vertical, 8);
    appearance_page.set_valign(Align::Center);

    // 1. Accent Theme Row
    let (theme_row, _) = make_setting_row_shell(
        "applications-graphics-symbolic",
        "Accent Theme",
        "Customize highlight palette",
    );
    let current_theme = shared_cfg.borrow().appearance.accent_theme.clone();
    let theme_options: Vec<(&str, &'static str)> = crate::theme::THEME_PRESETS
        .iter()
        .map(|p| (p.label, p.id))
        .collect();
    let initial_theme_id = crate::theme::get_preset(&current_theme).id;
    let theme_selector = make_pill_selector(
        &theme_options,
        initial_theme_id,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            Rc::new(move |theme_id: &'static str| {
                let opacity = {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.appearance.accent_theme = theme_id.to_string();
                    cfg.save();
                    cfg.appearance.shelf_opacity
                };
                crate::theme::apply_theme(theme_id, opacity);
            })
        },
    );
    theme_row.append(&theme_selector);

    // 2. Resting Pill Width Row
    let (pill_width_row, _) = make_setting_row_shell(
        "view-fullscreen-symbolic",
        "Resting Pill Size",
        "Top-screen collapsed pill width",
    );
    let cur_pill_w = shared_cfg.borrow().general.collapsed_width;
    let pill_selector = make_pill_selector(
        &[("Compact", 150i32), ("Default", 180), ("Wide", 230)],
        cur_pill_w,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            let layout_cb = Rc::clone(&on_layout_change);
            Rc::new(move |w| {
                {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.general.collapsed_width = w;
                    cfg.save();
                }
                layout_cb();
            })
        },
    );
    pill_width_row.append(&pill_selector);

    // 3. Shelf Glass Opacity Row
    let (opacity_row, _) = make_setting_row_shell(
        "weather-fog-symbolic",
        "Shelf Opacity",
        "Background translucency",
    );
    let cur_opacity = shared_cfg.borrow().appearance.shelf_opacity;
    let opacity_selector = make_pill_selector(
        &[("75%", 75u32), ("85%", 85), ("92%", 92), ("96%", 96)],
        cur_opacity,
        {
            let cfg_ref = Rc::clone(&shared_cfg);
            Rc::new(move |op| {
                let theme_id = {
                    let mut cfg = cfg_ref.borrow_mut();
                    cfg.appearance.shelf_opacity = op;
                    cfg.save();
                    cfg.appearance.accent_theme.clone()
                };
                crate::theme::apply_theme(&theme_id, op);
            })
        },
    );
    opacity_row.append(&opacity_selector);

    appearance_page.append(&theme_row);
    appearance_page.append(&pill_width_row);
    appearance_page.append(&opacity_row);

    sub_stack.add_named(&general_page, Some("general"));
    sub_stack.add_named(&modules_page, Some("modules"));
    sub_stack.add_named(&appearance_page, Some("appearance"));
    sub_stack.set_visible_child_name("general");

    // Wire subtab switcher buttons
    let subtab_btns = vec![
        (gen_tab_btn.clone(), "general"),
        (mod_tab_btn.clone(), "modules"),
        (app_tab_btn.clone(), "appearance"),
    ];
    for (btn, target_name) in &subtab_btns {
        let stack_c = sub_stack.clone();
        let btn_c = btn.clone();
        let all_c: Vec<Button> = subtab_btns.iter().map(|(b, _)| b.clone()).collect();
        let name = *target_name;
        btn.connect_clicked(move |_| {
            stack_c.set_visible_child_name(name);
            for b in &all_c {
                b.remove_css_class("subtab-active");
            }
            btn_c.add_css_class("subtab-active");
        });
    }

    container.append(&header_row);
    container.append(&sep1);
    container.append(&sub_stack);

    container
}
