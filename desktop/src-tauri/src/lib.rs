//! Pinboard desktop shell (Tauri 2). Thin command glue; mock data until the
//! `engine` crate lands.

#[cfg(test)]
#[path = "../build_support.rs"]
mod build_support;
mod circuit_cmds;

use serde::Serialize;
use tauri::Manager;

mod project_cmds;
mod selftest;
mod serial_ports;
mod sim_cmds;
mod state;
mod template_cmds;
mod toolchain_cmds;

#[derive(Serialize)]
pub struct BoardInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub mcu: &'static str,
}

#[tauri::command]
fn list_boards() -> Vec<BoardInfo> {
    vec![
        BoardInfo {
            id: "uno",
            name: "Arduino Uno",
            mcu: "ATmega328P",
        },
        BoardInfo {
            id: "mega2560",
            name: "Arduino Mega 2560",
            mcu: "ATmega2560",
        },
    ]
}

/// Board data for the canvas: parsed `board.toml` plus the `art.json` vector art.
#[derive(Serialize)]
pub struct BoardData {
    pub id: String,
    pub board: serde_json::Value,
    pub art: serde_json::Value,
}

const UNO: (&str, &str) = (
    include_str!("../../../boards/uno/board.toml"),
    include_str!("../../../boards/uno/art.json"),
);
const MEGA: (&str, &str) = (
    include_str!("../../../boards/mega2560/board.toml"),
    include_str!("../../../boards/mega2560/art.json"),
);

fn board_data(id: &str) -> Result<BoardData, String> {
    let (toml_src, art_src) = match id {
        "uno" => UNO,
        "mega2560" => MEGA,
        _ => return Err(format!("unknown board '{id}'")),
    };
    Ok(BoardData {
        id: id.to_string(),
        board: toml::from_str(toml_src).map_err(|e| e.to_string())?,
        art: serde_json::from_str(art_src).map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
fn get_board(id: String) -> Result<BoardData, String> {
    board_data(&id)
}

#[tauri::command]
fn ping() -> String {
    "pong".to_string()
}

/// True for `https://github.com/LukasPilsl/pinboard` and paths below it (owner/repo compared case-insensitively).
fn is_release_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    if rest
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let rest = rest.to_ascii_lowercase();
    let base = "lukaspilsl/pinboard";
    rest == base
        || rest
            .strip_prefix(base)
            .is_some_and(|t| t.starts_with('/') || t.starts_with('?') || t.starts_with('#'))
}

/// Opens a Pinboard release page in the system browser (update pill). Only the project's own GitHub URLs.
#[tauri::command]
fn open_release_page(url: String) -> Result<(), String> {
    if !is_release_url(&url) {
        return Err("refusing to open a URL outside github.com/LukasPilsl/pinboard".to_string());
    }
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn run() {
    selftest::isolate_env();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Installed builds: bundled boards/components/template firmware live in the resource dir.
            if std::env::var_os("PINBOARD_DATA_DIR").is_none() {
                if let Ok(res) = app.path().resource_dir() {
                    if res.join("boards").is_dir() {
                        std::env::set_var("PINBOARD_DATA_DIR", &res);
                    }
                }
            }
            app.manage(state::Backend::with_defaults()?);
            sim_cmds::start_snapshot_pump(app.handle().clone());
            selftest::start(app.handle());
            if let Some(p) = project_cmds::project_arg(std::env::args()) {
                project_cmds::open_external(app.handle(), &app.state::<state::Backend>(), &p);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_boards,
            get_board,
            ping,
            open_release_page,
            selftest::log_frontend,
            selftest::selftest_report,
            selftest::selftest_info,
            selftest::selftest_shot,
            selftest::selftest_close,
            selftest::selftest_alive,
            selftest::selftest_exit,
            selftest::selftest_ls,
            selftest::selftest_frames,
            project_cmds::project_create,
            project_cmds::project_open,
            project_cmds::project_save,
            project_cmds::project_rename,
            project_cmds::project_recent,
            project_cmds::project_current,
            project_cmds::take_startup_error,
            project_cmds::project_list_sources,
            project_cmds::source_read,
            project_cmds::source_write,
            project_cmds::schematic_load,
            project_cmds::schematic_save,
            project_cmds::set_program_mode_enabled,
            project_cmds::program_owns_board,
            project_cmds::dialog_pick_folder,
            project_cmds::dialog_pick_project,
            project_cmds::dialog_pick_hex,
            sim_cmds::sim_load_hex,
            sim_cmds::sim_run,
            sim_cmds::sim_pause,
            sim_cmds::sim_stop,
            sim_cmds::sim_reset,
            sim_cmds::sim_set_speed,
            sim_cmds::sim_serial_send,
            sim_cmds::sim_apply_schematic,
            sim_cmds::sim_set_input,
            sim_cmds::sim_set_part_input,
            sim_cmds::sim_probe_set,
            sim_cmds::sim_trace_set,
            sim_cmds::sim_trace_pull,
            template_cmds::template_load,
            circuit_cmds::breadboard_presets,
            circuit_cmds::breadboard_layout,
            circuit_cmds::component_library,
            circuit_cmds::circuit_check,
            circuit_cmds::placement_check,
            toolchain_cmds::toolchain_status,
            toolchain_cmds::program_build,
            serial_ports::serial_port_status,
            serial_ports::serial_scratch_board,
            serial_ports::serial_port_install,
            serial_ports::serial_port_uninstall,
            serial_ports::serial_set_identify,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Pinboard");
    app.run(|_app, _event| {
        // macOS delivers double-clicked files as an event, not as an argument.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &_event {
            for u in urls {
                if let Ok(path) = u.to_file_path() {
                    project_cmds::open_external(
                        _app,
                        &_app.state::<state::Backend>(),
                        &path.to_string_lossy(),
                    );
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_listed() {
        assert_eq!(list_boards().len(), 2);
        assert_eq!(ping(), "pong");
    }

    #[test]
    fn release_urls_only_the_project_repo() {
        assert!(is_release_url(
            "https://github.com/LukasPilsl/pinboard/releases/tag/v0.2.0"
        ));
        assert!(is_release_url("https://github.com/lukaspilsl/pinboard"));
        assert!(!is_release_url("http://github.com/LukasPilsl/pinboard"));
        assert!(!is_release_url(
            "https://github.com/LukasPilsl/pinboard-evil"
        ));
        assert!(!is_release_url(
            "https://github.com.evil.com/LukasPilsl/pinboard"
        ));
        assert!(!is_release_url("https://github.com/other/pinboard"));
        assert!(!is_release_url("file:///etc/passwd"));
    }

    #[test]
    fn boards_load_with_art() {
        for id in ["uno", "mega2560"] {
            let b = board_data(id).unwrap();
            assert!(b.art["layers"].is_array());
            assert!(b.board["layout"]["headers"].is_array());
        }
        assert!(board_data("nope").is_err());
    }
}
