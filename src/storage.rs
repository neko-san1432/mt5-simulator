use crate::model::{AccountState, Dataset, Timeframe};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedDatasetEntry {
    pub file_name: String,
    pub symbol: String,
    pub broker: String,
    pub from_date: String,
    pub to_date: String,
    pub tick_count: usize,
    pub saved_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub selected_terminal_exe: Option<String>,
    pub broker_symbols: Vec<String>,
    pub symbol_input: String,
    pub timeframe: Timeframe,
    pub start_date_input: String,
    pub end_date_input: String,
    pub active_dataset_file: Option<String>,
    pub current_tick_idx: usize,
    pub balance_input: String,
    pub lots_input: f64,
    pub account: AccountState,
    pub catalog: Vec<SavedDatasetEntry>,
}

/// Returns `%APPDATA%\mt5-simulator` (or `./mt5-simulator-data` fallback).
pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("mt5-simulator")
}

pub fn datasets_dir() -> PathBuf {
    app_data_dir().join("data")
}

pub fn session_file_path() -> PathBuf {
    app_data_dir().join("session.json")
}

pub fn ensure_dirs() -> Result<(), String> {
    fs::create_dir_all(datasets_dir())
        .map_err(|e| format!("Failed to create data directory: {}", e))
}

fn sanitize_filename_part(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

/// Saves a pulled tick dataset into `%APPDATA%\mt5-simulator\data\` and returns its catalog entry.
pub fn save_dataset_to_library(dataset: &Dataset) -> Result<SavedDatasetEntry, String> {
    ensure_dirs()?;
    let from_date = dataset
        .ticks
        .first()
        .and_then(|t| chrono::DateTime::<chrono::Utc>::from_timestamp_millis(t.time_msc))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let to_date = dataset
        .ticks
        .last()
        .and_then(|t| chrono::DateTime::<chrono::Utc>::from_timestamp_millis(t.time_msc))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let broker_name = if dataset.broker.trim().is_empty() {
        dataset.source.clone()
    } else {
        dataset.broker.clone()
    };

    let sym_part = sanitize_filename_part(&dataset.specs.symbol);
    let broker_part = sanitize_filename_part(&broker_name);
    let file_name = format!(
        "{}_{}_{}_{}.json",
        sym_part,
        if broker_part.is_empty() {
            "source"
        } else {
            &broker_part[..broker_part.len().min(28)]
        },
        from_date,
        to_date
    );
    let path = datasets_dir().join(&file_name);
    let json = serde_json::to_string(dataset)
        .map_err(|e| format!("Failed to serialize tick dataset: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write {}: {}", path.display(), e))?;

    Ok(SavedDatasetEntry {
        file_name,
        symbol: dataset.specs.symbol.clone(),
        broker: broker_name,
        from_date,
        to_date,
        tick_count: dataset.ticks.len(),
        saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    })
}

pub fn load_dataset_from_library(file_name: &str) -> Result<Dataset, String> {
    let path = datasets_dir().join(file_name);
    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    let mut ds: Dataset =
        serde_json::from_str(&content).map_err(|e| format!("Invalid dataset JSON: {}", e))?;
    ds.ensure_ticks();
    Ok(ds)
}

pub fn delete_dataset_from_library(file_name: &str) -> Result<(), String> {
    let path = datasets_dir().join(file_name);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Failed to delete {}: {}", path.display(), e))?;
    }
    Ok(())
}

pub fn save_session(state: &SessionState) -> Result<(), String> {
    ensure_dirs()?;
    let path = session_file_path();
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize session: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write session: {}", e))
}

pub fn load_session() -> Option<SessionState> {
    let path: PathBuf = session_file_path();
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn open_data_folder_in_explorer() {
    let dir = datasets_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = std::process::Command::new("explorer")
        .arg(Path::new(&dir))
        .spawn();
}
