use crate::chart::Drawing;
use crate::model::{AccountState, Dataset, RrPlan, Tick, Timeframe};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedDrawings {
    #[serde(default)]
    pub drawings: Vec<Drawing>,
    #[serde(default)]
    pub rr_plan: Option<RrPlan>,
}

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
    #[serde(default)]
    pub drawings_by_dataset: HashMap<String, SavedDrawings>,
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

/// Merges overlapping or adjacent date intervals and returns only the missing gaps inside `[req_from, req_to]`.
pub fn compute_missing_ranges(
    req_from: NaiveDate,
    req_to: NaiveDate,
    existing: &[(NaiveDate, NaiveDate)],
) -> Vec<(NaiveDate, NaiveDate)> {
    if req_to < req_from {
        return Vec::new();
    }
    let mut intervals: Vec<(NaiveDate, NaiveDate)> = existing
        .iter()
        .filter(|(a, b)| *b >= req_from && *a <= req_to && *b >= *a)
        .map(|(a, b)| ((*a).max(req_from), (*b).min(req_to)))
        .collect();
    intervals.sort_by_key(|(a, _)| *a);

    let mut merged: Vec<(NaiveDate, NaiveDate)> = Vec::new();
    for (s, e) in intervals {
        if let Some(last) = merged.last_mut() {
            if let Some(next_day) = last.1.succ_opt() {
                if s <= next_day {
                    if e > last.1 {
                        last.1 = e;
                    }
                    continue;
                }
            }
        }
        merged.push((s, e));
    }

    let mut missing = Vec::new();
    let mut cursor = req_from;
    for (s, e) in merged {
        if cursor < s {
            if let Some(before_s) = s.pred_opt() {
                missing.push((cursor, before_s));
            }
        }
        if let Some(after_e) = e.succ_opt() {
            cursor = after_e;
        } else {
            return missing;
        }
    }
    if cursor <= req_to {
        missing.push((cursor, req_to));
    }
    missing
}

/// Concatenates two tick slices, sorts chronologically by `time_msc`, and removes exact duplicates.
pub fn merge_ticks(existing: &[Tick], incoming: &[Tick]) -> Vec<Tick> {
    let mut all = Vec::with_capacity(existing.len() + incoming.len());
    all.extend_from_slice(existing);
    all.extend_from_slice(incoming);
    all.sort_by_key(|t| t.time_msc);
    all.dedup_by(|a, b| {
        a.time_msc == b.time_msc
            && a.bid.to_bits() == b.bid.to_bits()
            && a.ask.to_bits() == b.ask.to_bits()
    });
    all
}

/// Merges `incoming` with any existing saved datasets for the same `(symbol, broker)`,
/// writes one unified file, removes superseded old files, and returns `(entry, merged_dataset, replaced_files)`.
pub fn save_merged_dataset_to_library(
    mut incoming: Dataset,
    catalog: &mut Vec<SavedDatasetEntry>,
) -> Result<(SavedDatasetEntry, Dataset, Vec<String>), String> {
    incoming.ensure_ticks();
    let target_sym = incoming.specs.symbol.trim().to_uppercase();
    let target_broker = if incoming.broker.trim().is_empty() {
        incoming.source.trim().to_string()
    } else {
        incoming.broker.trim().to_string()
    };

    let matching_files: Vec<String> = catalog
        .iter()
        .filter(|e| {
            e.symbol.trim().eq_ignore_ascii_case(&target_sym)
                && e.broker.trim().eq_ignore_ascii_case(&target_broker)
        })
        .map(|e| e.file_name.clone())
        .collect();

    let mut existing_ticks = Vec::new();
    for fname in &matching_files {
        if let Ok(old_ds) = load_dataset_from_library(fname) {
            existing_ticks.extend_from_slice(&old_ds.ticks);
        }
    }

    if !existing_ticks.is_empty() {
        incoming.ticks = merge_ticks(&existing_ticks, &incoming.ticks);
        incoming.bars = crate::model::build_bars_from_ticks(
            &incoming.ticks,
            incoming.timeframe,
            incoming.specs.point,
        );
    }

    let entry = save_dataset_to_library(&incoming)?;
    let new_file_name = entry.file_name.clone();

    // Remove superseded old files so we don't keep overlapping duplicates
    let mut replaced_files = Vec::new();
    for fname in matching_files {
        if fname != new_file_name {
            let _ = delete_dataset_from_library(&fname);
            replaced_files.push(fname);
        }
    }
    catalog.retain(|e| {
        !(e.symbol.trim().eq_ignore_ascii_case(&target_sym)
            && e.broker.trim().eq_ignore_ascii_case(&target_broker))
            || e.file_name == new_file_name
    });
    catalog.retain(|e| e.file_name != new_file_name);
    catalog.insert(0, entry.clone());

    Ok((entry, incoming, replaced_files))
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
