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

#[tauri::command]
fn ping() -> String {
    "pong".to_string()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![list_boards, ping])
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
}
