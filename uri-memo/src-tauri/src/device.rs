//! Mobile device services for friend sharing, reminders and backup files (Android: `DevicePlugin.kt` in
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

/// Backup export (mobile counterpart of backup.rs): the system "save to" screen. false if cancelled
#[tauri::command]
pub(crate) async fn backup_save<R: Runtime>(
    app: AppHandle<R>,
    file_name: String,
    filter_name: String,
    contents: String,
) -> Result<bool, String> {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Args {
        file_name: String,
        contents: String,
    }
    #[derive(Deserialize)]
    struct Saved {
        saved: bool,
    }
    let _ = filter_name; // the Android picker has no file-type filter
    let saved: Saved = run_blocking(app, "saveFile", Args { file_name, contents }).await?;
    Ok(saved.saved)
}

/// Backup import (mobile counterpart of backup.rs): the system file picker. None if cancelled
#[tauri::command]
pub(crate) async fn backup_open<R: Runtime>(
    app: AppHandle<R>,
    filter_name: String,
) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Opened {
        contents: Option<String>,
    }
    let _ = filter_name;
    let opened: Opened = run_blocking(app, "openFile", ()).await?;
    Ok(opened.contents)
}

/// Runs a plugin command that waits for the user (a system screen) off the async runtime
async fn run_blocking<R: Runtime, A, T>(app: AppHandle<R>, command: &'static str, args: A) -> Result<T, String>
where
    A: serde::Serialize + Send + 'static,
    T: serde::de::DeserializeOwned + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "android")]
        if let Some(h) = app.try_state::<Handle<R>>() {
            return h.0.run_mobile_plugin::<T>(command, args).map_err(|e| e.to_string());
        }
        let _ = (app, command, args);
        Err("not available on this device".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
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
