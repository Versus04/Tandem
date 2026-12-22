#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod eyes;
mod organize;
mod planning;

use eyes::{Eyes, OpenApp, Row};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, LogicalSize, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// The keys that open the quick bar. `None` when other apps own all of them.
struct BarShortcut(Option<&'static str>);

/// Tried in order, because other apps often own the first one.
const BAR_SHORTCUTS: [(&str, Modifiers); 3] = [
    ("Ctrl Alt Space", Modifiers::CONTROL.union(Modifiers::ALT)),
    ("Ctrl Shift Space", Modifiers::CONTROL.union(Modifiers::SHIFT)),
    ("Alt Shift Space", Modifiers::ALT.union(Modifiers::SHIFT)),
];

#[tauri::command(async)]
fn open_apps(eyes: State<'_, Eyes>) -> Result<Vec<OpenApp>, String> {
    eyes.open_apps().map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
fn read_window(eyes: State<'_, Eyes>, window: isize) -> Result<Vec<Row>, String> {
    eyes.read(window).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn bar_shortcut(shortcut: State<'_, BarShortcut>) -> Option<&'static str> {
    shortcut.0
}

/// The page stays solid unless this says yes, so it is readable where there is no glass.
#[tauri::command]
fn glass() -> bool {
    tandem_platform::has_glass()
}

#[tauri::command]
fn show_main(app: AppHandle) {
    show(&app, "main");
}

#[tauri::command]
fn show_bar(app: AppHandle) {
    show(&app, "bar");
}

#[tauri::command]
fn hide_bar(app: AppHandle) {
    if let Some(bar) = app.get_webview_window("bar") {
        let _ = bar.hide();
    }
}

/// The bar grows when it has something to show, so it never covers more than it needs.
#[tauri::command]
fn resize_bar(app: AppHandle, height: f64) -> tauri::Result<()> {
    if let Some(bar) = app.get_webview_window("bar") {
        bar.set_size(LogicalSize::new(640.0, height.clamp(56.0, 400.0)))?;
    }
    Ok(())
}

/// Blur the desktop behind both windows. Windows turns it off with "Transparency effects".
fn add_glass(app: &AppHandle) -> tauri::Result<()> {
    if !tandem_platform::has_glass() {
        return Ok(());
    }
    for window in app.webview_windows().values() {
        window.set_effects(EffectsBuilder::new().effect(Effect::Acrylic).build())?;
        tandem_platform::keep_glass(tandem_platform::WindowId(window.hwnd()?.0 as isize));
    }
    if let Some(bar) = app.get_webview_window("bar") {
        // The system rounds the corners only of a window with a shadow.
        bar.set_shadow(true)?;
    }
    Ok(())
}

fn show(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Top centre of the screen the bar is on.
fn place_bar(app: &AppHandle) -> tauri::Result<()> {
    if let Some(bar) = app.get_webview_window("bar")
        && let Some(monitor) = bar.current_monitor()?.or(bar.primary_monitor()?)
    {
        let x = monitor.position().x + (monitor.size().width as i32 - bar.outer_size()?.width as i32) / 2;
        let y = monitor.position().y + (72.0 * monitor.scale_factor()) as i32;
        bar.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

fn toggle_bar(app: &AppHandle) {
    let visible = app.get_webview_window("bar").is_some_and(|b| b.is_visible().unwrap_or(false));
    if visible {
        hide_bar(app.clone());
    } else {
        show(app, "bar");
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_bar(app);
                    }
                })
                .build(),
        )
        .manage(Eyes::start())
        .manage(planning::Pending::default())
        .invoke_handler(tauri::generate_handler![
            open_apps,
            read_window,
            bar_shortcut,
            glass,
            show_main,
            show_bar,
            hide_bar,
            resize_bar,
            planning::service,
            planning::save_key,
            planning::list_models,
            planning::preview_plan,
            planning::make_plan,
            organize::read_downloads,
            organize::move_downloads,
            organize::undo_downloads,
        ])
        .setup(|app| {
            let shortcut = BAR_SHORTCUTS.iter().find(|(_, modifiers)| {
                app.global_shortcut().register(Shortcut::new(Some(*modifiers), Code::Space)).is_ok()
            });
            app.manage(organize::organizer(app.path().app_local_data_dir()?));
            app.manage(BarShortcut(shortcut.map(|(name, _)| *name)));
            add_glass(app.handle())?;
            place_bar(app.handle())?;

            let menu = Menu::with_items(
                app,
                &[
                    &MenuItem::with_id(app, "main", "Open Tandem", true, None::<&str>)?,
                    &MenuItem::with_id(app, "bar", "Quick bar", true, None::<&str>)?,
                    &MenuItem::with_id(app, "quit", "Quit Tandem", true, None::<&str>)?,
                ],
            )?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("the app has an icon").clone())
                .tooltip("Tandem")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => app.exit(0),
                    label => show(app, label),
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show(tray.app_handle(), "main");
                    }
                })
                .build(app)?;
            Ok(())
        })
        // Closing a window keeps Tandem in the tray. "Quit Tandem" ends it.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("start Tandem");
}
