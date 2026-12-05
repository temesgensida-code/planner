use std::fs;
use std::path::PathBuf;

use crate::model::Data;

fn path() -> PathBuf {
    let mut p = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("planner");
    let _ = fs::create_dir_all(&p);
    p.push("data.json");
    p
}

pub fn load() -> Data {
    fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(data: &Data) {
    if let Ok(s) = serde_json::to_string_pretty(data) {
        let tmp = path().with_extension("json.tmp");
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::rename(tmp, path());
        }
    }
}
