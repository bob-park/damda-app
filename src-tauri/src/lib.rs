mod app;
mod domain;
mod shared;

use app::state::AppState;
use domain::{bookmarks, notion, pages, search, settings, storage, tags, workspaces};
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch focuses the existing window.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            app::window::show_main(app)
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .manage(app::updater::UpdateState::default())
        .manage(notion::commands::ImportState::default())
        .setup(|app| {
            // ponytail: a DB open failure aborts setup; add an error dialog (tauri-plugin-dialog,
            // as in vee-app) once real user data is at stake.
            let data_dir = app.path().app_data_dir()?;
            let conn = shared::db::open(&data_dir.join("app.db"))?;
            // The page files are the truth; bring the index in line with them on every start.
            let home = app.path().home_dir()?;
            let mode = storage::mode(&conn)?;
            let notes_dir = storage::notes_dir(mode, &data_dir, &home, cfg!(debug_assertions));
            // An iCloud folder that is away (signed out, access taken back) is left alone:
            // creating it here would put a plain folder where iCloud Drive belongs.
            let reachable = mode == storage::Mode::Local
                || storage::location::availability(&home) == storage::CloudAvailability::Available;
            if mode == storage::Mode::Icloud {
                // Before the index is built: saves parked earlier are written back first.
                storage::tracker::activate(storage::tracker::Tracker::start(
                    &notes_dir,
                    &data_dir.join("sync"),
                    storage::commands::now_ms(),
                ));
            }
            if reachable {
                let labels = app::i18n::labels(app::i18n::resolve(settings::locale(&conn)?));
                workspaces::store::init(&notes_dir, labels.default_workspace)?;
                // Page tags became database columns; moved once, on the files, before indexing.
                for ws in workspaces::store::read_all(&notes_dir)? {
                    let moved = workspaces::store::dir_of(&notes_dir, &ws.id)
                        .and_then(|dir| tags::into_properties(&dir, labels.tags_column));
                    if let Err(e) = moved {
                        log::warn!(
                            "could not move the tags of workspace {} into its databases: {e}",
                            ws.id
                        );
                    }
                }
                workspaces::reindex_all(&conn, &notes_dir)?;
            }
            if mode == storage::Mode::Icloud {
                let _ = app.asset_protocol_scope().allow_directory(&notes_dir, true);
            }
            app.manage(AppState::new(conn, notes_dir));
            // After manage(): menu labels read the stored language.
            #[cfg(target_os = "macos")]
            {
                app.set_menu(app::menu::build(app.handle())?)?;
                app.on_menu_event(app::menu::on_event);
            }
            app::window::build_all(app)?;
            app::tray::create(app.handle())?;
            app::updater::spawn_periodic(app.handle().clone());
            app::sync::spawn(app.handle().clone());
            Ok(())
        })
        .on_window_event(app::window::hide_on_close)
        .invoke_handler(tauri::generate_handler![
            app::window::open_settings,
            app::quit::confirm_quit,
            app::opener::open_external,
            app::autostart::get_autostart,
            app::autostart::set_autostart,
            app::updater::check_update,
            app::updater::get_update_status,
            app::updater::install_update_and_restart,
            settings::commands::get_greeting,
            settings::commands::get_theme,
            settings::commands::set_theme,
            settings::commands::get_locale,
            settings::commands::set_locale,
            settings::commands::get_auto_update,
            settings::commands::set_auto_update,
            notion::commands::notion_roots,
            notion::commands::notion_import,
            notion::commands::notion_cancel,
            storage::commands::storage_status,
            storage::commands::move_to_icloud,
            storage::commands::list_versions,
            storage::commands::restore_version,
            storage::commands::discard_conflict,
            storage::commands::ack_page_change,
            workspaces::commands::list_workspaces,
            workspaces::commands::create_workspace,
            workspaces::commands::rename_workspace,
            workspaces::commands::delete_workspace,
            pages::commands::list_pages,
            pages::commands::get_page,
            pages::commands::create_page,
            pages::commands::rename_page,
            pages::commands::set_page_icon,
            pages::commands::save_page_content,
            pages::commands::move_page,
            pages::commands::trash_page,
            pages::commands::restore_page,
            pages::commands::list_trash,
            pages::commands::purge_page,
            pages::commands::empty_trash,
            pages::commands::set_page_cover,
            pages::commands::create_database,
            pages::commands::set_database,
            pages::commands::patch_page_properties,
            bookmarks::commands::fetch_link_preview,
            search::commands::search_pages,
            search::commands::search_tags,
            tags::commands::list_tags,
            tags::commands::create_tag,
            tags::commands::update_tag,
            tags::commands::delete_tag,
            tags::commands::set_page_tags,
            pages::commands::save_attachment,
            pages::commands::attachment_path,
            pages::commands::open_attachment,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { api, .. } => app::quit::on_exit_requested(app, &api),
            // Dock icon click with no visible window.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } => app::window::show_main(app),
            _ => {}
        });
}
