use std::sync::Mutex;

use serde::Serialize;
use tauri::{
    menu::MenuBuilder,
    menu::MenuEvent,
    plugin::TauriPlugin,
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Emitter, Manager, Runtime, State, WebviewWindow, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_window_state::StateFlags;

use crate::domain::PrivacyMode;

const MAIN_WINDOW_LABEL: &str = "main";
const TOGGLE_SHORTCUT: &str = "CommandOrControl+Shift+J";
const SHELL_STATUS_EVENT: &str = "shell-status-changed";

pub struct ShellSettingsState {
    settings: Mutex<ShellSettings>,
}

#[derive(Clone, Copy, Debug)]
struct ShellSettings {
    privacy_mode: PrivacyMode,
    ingestion_paused: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellStatus {
    pub window_visible: bool,
    pub global_shortcut: String,
    pub tray_enabled: bool,
    pub window_state_enabled: bool,
    pub privacy_mode: PrivacyMode,
    pub ingestion_paused: bool,
}

impl Default for ShellSettings {
    fn default() -> Self {
        Self {
            privacy_mode: PrivacyMode::Off,
            ingestion_paused: false,
        }
    }
}

pub fn window_state_plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_window_state::Builder::new()
        .with_state_flags(StateFlags::POSITION)
        .build()
}

pub fn global_shortcut_plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::<R>::new()
        .with_shortcut(TOGGLE_SHORTCUT)
        .expect("valid global shortcut")
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_main_window(app);
            }
        })
        .build()
}

pub fn setup_system_shell(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    app.manage(ShellSettingsState {
        settings: Mutex::new(ShellSettings::default()),
    });

    let handle = app.handle();

    if let Some(window) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
        configure_card_window(&window)?;
    }

    install_tray(handle)?;

    Ok(())
}

#[tauri::command]
pub fn show_card_window(app: AppHandle) -> Result<ShellStatus, String> {
    show_main_window(&app).map_err(|error| error.to_string())?;
    shell_status(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn hide_card_window(app: AppHandle) -> Result<ShellStatus, String> {
    hide_main_window(&app).map_err(|error| error.to_string())?;
    shell_status(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toggle_card_window(app: AppHandle) -> Result<ShellStatus, String> {
    toggle_main_window(&app).map_err(|error| error.to_string())?;
    shell_status(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_shell_status(app: AppHandle) -> Result<ShellStatus, String> {
    shell_status(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_shell_privacy_mode(
    app: AppHandle,
    state: State<'_, ShellSettingsState>,
    privacy_mode: PrivacyMode,
) -> Result<ShellStatus, String> {
    let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
    settings.privacy_mode = privacy_mode;
    drop(settings);
    emit_shell_status(&app).map_err(|error| error.to_string())?;
    shell_status(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toggle_ingestion_paused(
    app: AppHandle,
    state: State<'_, ShellSettingsState>,
) -> Result<ShellStatus, String> {
    let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
    settings.ingestion_paused = !settings.ingestion_paused;
    drop(settings);
    emit_shell_status(&app).map_err(|error| error.to_string())?;
    shell_status(&app).map_err(|error| error.to_string())
}

pub fn ingestion_paused(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<ShellSettingsState>();
    let settings = state.settings.lock().map_err(|error| error.to_string())?;
    Ok(settings.ingestion_paused)
}

fn configure_card_window<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.set_always_on_top(true)?;
    window.set_skip_taskbar(true)?;
    let window_for_close = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window_for_close.hide();
        }
    });
    Ok(())
}

fn install_tray(handle: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(handle)
        .text("show_card", "Show Card")
        .text("hide_card", "Hide Card")
        .text("toggle_card", "Show / Hide Card")
        .separator()
        .text("privacy_mode", "Privacy Mode")
        .text("pause_ingestion", "Pause Ingestion")
        .separator()
        .text("quit", "Quit")
        .build()?;

    let mut tray = TrayIconBuilder::with_id("agentrail")
        .tooltip("AgenTrail")
        .icon_as_template(true)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(
            |app: &AppHandle<Wry>, event: MenuEvent| match event.id().as_ref() {
                "show_card" => {
                    let _ = show_main_window(app);
                }
                "hide_card" => {
                    let _ = hide_main_window(app);
                }
                "toggle_card" => {
                    let _ = toggle_main_window(app);
                }
                "privacy_mode" => {
                    if toggle_privacy_mode(app).is_ok() {
                        let _ = emit_shell_status(app);
                    }
                }
                "pause_ingestion" => {
                    if toggle_ingestion_paused_from_menu(app).is_ok() {
                        let _ = emit_shell_status(app);
                    }
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            },
        )
        .on_tray_icon_event(|tray: &TrayIcon<Wry>, event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.build(handle)?;

    Ok(())
}

fn shell_status<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<ShellStatus> {
    let settings = app
        .state::<ShellSettingsState>()
        .settings
        .lock()
        .map(|settings| *settings)
        .unwrap_or_default();

    Ok(ShellStatus {
        window_visible: main_window(app)?.is_visible()?,
        global_shortcut: TOGGLE_SHORTCUT.into(),
        tray_enabled: true,
        window_state_enabled: true,
        privacy_mode: settings.privacy_mode,
        ingestion_paused: settings.ingestion_paused,
    })
}

fn main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    app.get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| tauri::Error::WindowNotFound)
}

fn show_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = main_window(app)?;
    window.show()?;
    window.unminimize()?;
    window.set_focus()?;
    Ok(())
}

fn hide_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    main_window(app)?.hide()
}

fn toggle_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = main_window(app)?;
    if window.is_visible()? {
        window.hide()
    } else {
        window.show()?;
        window.unminimize()?;
        window.set_focus()
    }
}

fn toggle_privacy_mode(app: &AppHandle<Wry>) -> Result<(), String> {
    let state = app.state::<ShellSettingsState>();
    let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
    settings.privacy_mode = match settings.privacy_mode {
        PrivacyMode::Off => PrivacyMode::PrivateSummary,
        _ => PrivacyMode::Off,
    };
    Ok(())
}

fn toggle_ingestion_paused_from_menu(app: &AppHandle<Wry>) -> Result<(), String> {
    let state = app.state::<ShellSettingsState>();
    let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
    settings.ingestion_paused = !settings.ingestion_paused;
    Ok(())
}

fn emit_shell_status<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.emit(SHELL_STATUS_EVENT, shell_status(app)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shell_settings_should_allow_ingestion_with_privacy_off() {
        let settings = ShellSettings::default();

        assert_eq!(settings.privacy_mode, PrivacyMode::Off);
        assert!(!settings.ingestion_paused);
    }
}
