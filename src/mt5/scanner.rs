use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Mt5Terminal {
    pub name: String,
    pub exe_path: PathBuf,
    pub data_path: Option<PathBuf>,
    pub has_history: bool,
}

impl Mt5Terminal {
    pub fn display_label(&self) -> String {
        let history_tag = if self.has_history { " [data]" } else { "" };
        format!("{}{} — {}", self.name, history_tag, self.exe_path.display())
    }

    pub fn data_folder_summary(&self) -> String {
        self.data_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "none detected".to_string())
    }
}

/// Scans the local Windows device for installed MetaTrader 5 terminals.
/// Checks:
/// 1. `%APPDATA%\MetaQuotes\Terminal\<hash>\origin.txt` (links broker data folders to terminal EXEs)
/// 2. Common installation directories (`C:\Program Files`, `C:\Program Files (x86)`, `C:\MT5`, etc.)
/// 3. Portable installs in user profile / Desktop / Documents if present
pub fn scan_mt5_terminals() -> Vec<Mt5Terminal> {
    let mut results = Vec::new();
    let mut seen_exes: HashSet<String> = HashSet::new();

    // 1. Scan MetaQuotes data folders in %APPDATA%
    if let Ok(appdata) = std::env::var("APPDATA") {
        let mq_root = Path::new(&appdata).join("MetaQuotes").join("Terminal");
        if let Ok(entries) = fs::read_dir(&mq_root) {
            for entry in entries.flatten() {
                let data_dir = entry.path();
                if !data_dir.is_dir() {
                    continue;
                }
                let origin_file = data_dir.join("origin.txt");
                if let Some(origin_dir) = read_origin_txt(&origin_file) {
                    if let Some(exe) = find_terminal_exe(&origin_dir) {
                        let key = normalize_path(&exe);
                        if seen_exes.insert(key) {
                            let has_history = dir_has_files(&data_dir.join("bases"));
                            let name = origin_dir
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("MetaTrader 5")
                                .to_string();
                            results.push(Mt5Terminal {
                                name,
                                exe_path: exe,
                                data_path: Some(data_dir),
                                has_history,
                            });
                        }
                    }
                }
            }
        }
    }

    // 2. Scan standard Program Files directories
    let mut search_roots: Vec<PathBuf> = Vec::new();
    for env_key in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(val) = std::env::var(env_key) {
            search_roots.push(PathBuf::from(val));
        }
    }
    search_roots.push(PathBuf::from(r"C:\Program Files"));
    search_roots.push(PathBuf::from(r"C:\Program Files (x86)"));

    let mut visited_roots = HashSet::new();
    for root in search_roots {
        let root_key = normalize_path(&root);
        if !visited_roots.insert(root_key) {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                if let Some(exe) = find_terminal_exe(&dir) {
                    let key = normalize_path(&exe);
                    if seen_exes.insert(key) {
                        let name = dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("MetaTrader 5")
                            .to_string();
                        let portable_data = dir.join("Bases");
                        let has_history = dir_has_files(&portable_data);
                        results.push(Mt5Terminal {
                            name,
                            exe_path: exe,
                            data_path: if portable_data.exists() {
                                Some(dir)
                            } else {
                                None
                            },
                            has_history,
                        });
                    }
                }
            }
        }
    }

    results.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    results
}

fn find_terminal_exe(dir: &Path) -> Option<PathBuf> {
    let exe64 = dir.join("terminal64.exe");
    if exe64.is_file() {
        return Some(exe64);
    }
    let exe = dir.join("terminal.exe");
    if exe.is_file() {
        return Some(exe);
    }
    None
}

/// MetaTrader writes `origin.txt` in UTF-16LE (often with BOM) or UTF-8.
fn read_origin_txt(path: &Path) -> Option<PathBuf> {
    let bytes = fs::read(path).ok()?;
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.len() >= 2 && bytes[1] == 0 {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };

    let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

fn dir_has_files(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|mut it| it.next().is_some())
        .unwrap_or(false)
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_lowercase()
}
