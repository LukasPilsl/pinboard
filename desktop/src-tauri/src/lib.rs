//! Pinboard desktop shell (Tauri 2). Thin command glue; mock data until the
//! `engine` crate lands.

use serde::Serialize;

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

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![list_boards, get_board, ping])
        .run(tauri::generate_context!())
        .expect("error while running Pinboard");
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
    fn boards_load_with_art() {
        for id in ["uno", "mega2560"] {
            let b = board_data(id).unwrap();
            assert!(b.art["layers"].is_array());
            assert!(b.board["layout"]["headers"].is_array());
        }
        assert!(board_data("nope").is_err());
    }
}
