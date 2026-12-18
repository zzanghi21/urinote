#[cfg(mobile)]
use tauri::Manager;
use tauri_plugin_sql::{Migration, MigrationKind};

#[cfg(desktop)]
mod backup;
mod db_backup;
mod legacy;
#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod device;
mod p2p;
#[cfg(desktop)]
mod reminders;

pub const DB_URL: &str = "sqlite:urinote.db";

fn migrations() -> Vec<Migration> {
    vec![
        Migration {
            version: 1,
            description: "init",
            sql: include_str!("../migrations/0001_init.sql"),
            kind: MigrationKind::Up,
        },
        Migration {
            version: 2,
            description: "yjs documents",
            sql: include_str!("../migrations/0002_yjs.sql"),
            kind: MigrationKind::Up,
        },
        Migration {
            version: 3,
            description: "contacts",
            sql: include_str!("../migrations/0003_contacts.sql"),
            kind: MigrationKind::Up,
        },
        Migration {
            version: 4,
            description: "shares",
            sql: include_str!("../migrations/0004_shares.sql"),
            kind: MigrationKind::Up,
        },
    ]
}

/// Error log: urinote.log in the app log folder (up to 1 MB × 3). Info and above for our code and the
/// webview, warnings and above for libraries. Note contents are never logged.
fn log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::LogDir { file_name: Some("urinote".into()) }),
        ])
        .level(log::LevelFilter::Warn)
        .level_for("urinote_lib", log::LevelFilter::Info)
        .level_for("webview", log::LevelFilter::Info)
        .max_file_size(1_000_000)
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .build()
}

/// Which reminder notification the user tapped (Android: `ReminderTapPlugin.kt` in gen/android).
/// The notification plugin's own tap event carries no notification data and is dropped when it
/// fires before the frontend listens (a tap that cold-starts the app), so the app reads the
/// launch intent itself.
#[cfg(mobile)]
fn reminder_tap_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("reminder-tap")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("kr.urinote.app", "ReminderTapPlugin")?;
            Ok(())
        })
        .build()
}

/// Writes panics to the app log before the default handling (release builds abort on panic and
/// have no console, so otherwise a crash leaves no trace on the user's machine)
fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        // message and source location (release binaries are stripped, so a backtrace has no names)
        log::error!("panic in thread '{}': {info}", thread.name().unwrap_or("?"));
        log::logger().flush();
        default(info);
    }));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log_panics();
    let builder = tauri::Builder::default();

    // the single-instance plugin must be registered first
    #[cfg(desktop)]
    let builder = desktop::plugins(builder);

    let builder = builder.plugin(log_plugin());

    // friend sharing (same-Wi-Fi P2P); desktop: reminders, backup files
    let builder = p2p::init(builder);
    #[cfg(desktop)]
    let builder = backup::init(reminders::init(builder));
    let builder = builder.invoke_handler(tauri::generate_handler![
        p2p::p2p_start,
        p2p::p2p_set_contacts,
        p2p::p2p_set_pairing,
        p2p::p2p_connect,
        p2p::p2p_connect_addr,
        p2p::p2p_default_name,
        p2p::p2p_my_addr,
        p2p::p2p_send,
        p2p::p2p_disconnect,
        p2p::p2p_connected,
        p2p::p2p_sign,
        p2p::p2p_verify,
        #[cfg(desktop)]
        reminders::reminders_set,
        #[cfg(desktop)]
        backup::backup_save,
        #[cfg(desktop)]
        backup::backup_open,
        #[cfg(desktop)]
        desktop::tray_set_labels,
        #[cfg(mobile)]
        device::exact_alarms_allowed,
        #[cfg(mobile)]
        device::open_exact_alarm_settings,
        #[cfg(mobile)]
        device::backup_save,
        #[cfg(mobile)]
        device::backup_open,
    ]);

    // mobile: reminders are scheduled OS notifications (the OS shows them even if the app is closed)
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(reminder_tap_plugin())
        .plugin(device::plugin());

    builder
        .plugin(
            tauri_plugin_sql::Builder::default()
                .add_migrations(DB_URL, migrations())
                .build(),
        )
        .setup(|app| {
            // before the frontend opens the DB and migrates: move data from the old app ID → back up on version change
            legacy::run(app);
            db_backup::run(app);

            #[cfg(desktop)]
            desktop::setup(app)?;
            #[cfg(desktop)]
            reminders::start(app.handle());

            #[cfg(mobile)]
            if let Some(hub) = app.get_webview_window("main") {
                hub.show()?;
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // closing the hub window hides it to the tray instead of quitting
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            #[cfg(desktop)]
            desktop::on_run_event(_app, &_event);
        });
}
