#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod platform;
mod session;
mod store;
mod updates;
mod window;

use platform::{Host, Platform};
use session::Session;
use std::sync::Mutex;
use std::time::Duration;
use tauri::utils::config::{AppDirectoriesOverride, AppDirectoryOverrides};
use tauri::utils::platform::bundle_type;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn main() {
    let mut context = tauri::generate_context!();
    updates::allow_admin_prompt(&mut context.config_mut().plugins.0, bundle_type());
    if let Some(cache) = Host::cache_dir() {
        let only_cache = AppDirectoryOverrides {
            local_data: Some(cache),
            ..Default::default()
        };
        context.config_mut().app.app_directories_override =
            Some(AppDirectoriesOverride::Directories(only_cache));
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Mutex::new(Session::load()))
        .manage(updates::Pending::default())
        .manage(commands::Jobs::default())
        .manage(window::Place::default())
        .on_window_event(|window, event| {
            let app = window.app_handle();
            if let WindowEvent::Moved(_) | WindowEvent::Resized(_) = event {
                window::changed(app);
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                window::look(app);
                if app.state::<commands::Jobs>().busy() {
                    api.prevent_close();
                    let _ = app.emit("still-working", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::view,
            commands::ready,
            commands::open_website,
            commands::edit,
            commands::cancel_typing,
            commands::nudge,
            commands::slide,
            commands::pick_target,
            commands::convert,
            commands::fit_grid,
            commands::add_target,
            commands::remove_target,
            commands::change_target,
            commands::reorder,
            commands::history,
            commands::show_page,
            commands::new_target,
            commands::reset,
            commands::load_preset,
            commands::save_preset,
            commands::copy_preset,
            commands::rename_preset,
            commands::delete_preset,
            commands::app_setting,
            commands::keep_panels,
            commands::export,
            commands::print,
            commands::screen_ppi,
            commands::place_maximize,
            updates::check_update,
            updates::install_update,
        ])
        .setup(|app| {
            window::restore(app.handle());
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                commands::reveal(&handle);
                remove_old(&handle);
                loop {
                    std::thread::sleep(Duration::from_millis(700));
                    window::look_later(&handle);
                    save(&handle);
                }
            });
            Ok(())
        })
        .build(context)
        .expect("the app could not start");
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            save(handle);
        }
    });
}

fn remove_old(app: &tauri::AppHandle) {
    let session = app.state::<Mutex<Session>>();
    let moved = session.lock().is_ok_and(|s| s.moved);
    if let Some(old) = platform::old_dir().filter(|_| moved) {
        session::remove_old(&old);
        Host::remove_old_cache(&app.config().identifier);
    }
}

fn save(app: &tauri::AppHandle) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock();
    window::save(app);
    let session = app.state::<Mutex<Session>>();
    let next = session.lock().ok().and_then(|mut s| s.take_unsaved());
    let Some((file, turn, text)) = next else {
        return;
    };
    if let Err(e) = file.save(turn, &text) {
        if let Ok(mut s) = session.lock() {
            s.save_failed(e);
        }
    }
}
