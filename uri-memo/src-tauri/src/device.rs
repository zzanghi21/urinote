//! Mobile device services for friend sharing and reminders (Android: `DevicePlugin.kt` in
//! gen/android). The webview reaches them through the app commands below, so the plugin itself
//! needs no webview permissions.

use serde::Deserialize;
use tauri::{plugin::TauriPlugin, AppHandle, Manager, Runtime};

#[cfg(target_os = "android")]
struct Handle<R: Runtime>(tauri::plugin::PluginHandle<R>);

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("device")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _app.manage(Handle(_api.register_android_plugin("kr.urinote.app", "DevicePlugin")?));
            Ok(())
        })
        .build()
}

/// The phone's name as the user sees it ("Galaxy S24"), for the friend list
pub fn name<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    #[derive(Deserialize)]
    struct Name {
        name: Option<String>,
    }
    #[cfg(target_os = "android")]
    if let Some(h) = app.try_state::<Handle<R>>() {
        return match h.0.run_mobile_plugin::<Name>("deviceName", ()) {
            Ok(n) => n.name,
            Err(e) => {
                log::warn!("device name: {e}");
                None
            }
        };
    }
    let _ = app;
    None
}

/// Whether reminders ring at the exact minute (Android 14+: the user's "Alarms & reminders" switch)
#[tauri::command]
pub(crate) fn exact_alarms_allowed<R: Runtime>(app: AppHandle<R>) -> bool {
    #[derive(Deserialize)]
    struct Allowed {
        allowed: bool,
    }
    #[cfg(target_os = "android")]
    if let Some(h) = app.try_state::<Handle<R>>() {
        return h.0.run_mobile_plugin::<Allowed>("exactAlarms", ()).map_or(true, |a| a.allowed);
    }
    let _ = app;
    true
}

/// Opens the system setting that allows exact reminders
#[tauri::command]
pub(crate) fn open_exact_alarm_settings<R: Runtime>(app: AppHandle<R>) {
    #[cfg(target_os = "android")]
    if let Some(h) = app.try_state::<Handle<R>>() {
        if let Err(e) = h.0.run_mobile_plugin::<serde_json::Value>("openExactAlarmSettings", ()) {
            log::warn!("exact alarm settings: {e}");
        }
    }
    let _ = app;
}

/// Lets mDNS packets through while sharing runs (Android filters multicast otherwise)
pub fn hold_multicast<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "android")]
    if let Some(h) = app.try_state::<Handle<R>>() {
        if let Err(e) = h.0.run_mobile_plugin::<serde_json::Value>("holdMulticast", ()) {
            log::warn!("multicast lock: {e}");
        }
    }
    let _ = app;
}
