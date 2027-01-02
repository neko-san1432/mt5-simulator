use crate::chart::{show_chart, tool_icon_button, ChartState, ChartTool, ShapeKind};
use crate::indicators::{draw_wiki_diagram, wiki_for, IndicatorKind, IndicatorSettings};
use crate::model::{
    build_bars_from_ticks, push_tick_to_bars, AccountState, Bar, CloseReason, Dataset, OrderSide,
    Tick, Timeframe,
};
use crate::mt5::{
    fetch_broker_symbols, generate_sample_ticks_dataset, load_dataset_json,
    pull_ticks_from_mt5_ranges, save_dataset_json, scan_mt5_terminals, Mt5Terminal, PullEvent,
    PullStage,
};
use crate::picker::{analog_clock_picker, calendar_grid, date_picker_button, DateTimePickerState};
use crate::storage::{
    compute_missing_ranges, datasets_dir, delete_dataset_from_library, load_dataset_from_library,
    load_session, open_data_folder_in_explorer, save_merged_dataset_to_library, save_session,
    SavedDatasetEntry, SavedDrawings, SessionState,
};
use chrono::Local;
use egui::{Color32, Pos2, Rect, RichText, ScrollArea, Ui, Vec2};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BottomTab {
    Positions,
    History,
}

pub struct SimulatorApp {
    // MT5 terminal scanning
    terminals: Vec<Mt5Terminal>,
    selected_terminal: usize,

    // Broker symbols (editable + merged autocomplete dropdown)
    broker_symbols: Vec<String>,
    symbol_input: String,
    timeframe: Timeframe,
    start_date_input: String,
    end_date_input: String,

    // Local downloaded tick library & persistence
    catalog: Vec<SavedDatasetEntry>,
    drawings_by_dataset: HashMap<String, SavedDrawings>,
    active_dataset_file: Option<String>,
    show_data_manager: bool,
    session_dirty: bool,

    // Background MT5 task, cancellation & multi-stage progress
    pull_rx: Option<Receiver<PullEvent>>,
    pull_cancel: Option<Arc<AtomicBool>>,
    pull_in_progress: bool,
    pull_stage: PullStage,
    pull_progress: f32,
    pull_status: String,
    show_trace_window: bool,
    stack_trace: String,
    logs: Vec<String>,

    // Loaded dataset & tick-by-tick replay state
    dataset: Option<Dataset>,
    current_tick_idx: usize,
    cached_bars: Vec<Bar>,
    cached_bars_tick_idx: usize,
    cached_bars_tf: Timeframe,
    tick_prev_price: Option<f64>,
    tick_last_dir: i64,
    tick_cvd: i64,
    is_playing: bool,
    speed_idx: usize,
    last_tick_time: Instant,
    jump_to_input: String,
    jump_picker: DateTimePickerState,

    // Trading account & order entry
    balance_input: String,
    account: AccountState,
    lots_input: f64,
    sl_input: String,
    tp_input: String,

    // Chart & UI state
    chart_state: ChartState,
    ind_settings: IndicatorSettings,
    show_indicators_window: bool,
    show_wiki_window: bool,
    wiki_selected: IndicatorKind,
    bottom_tab: BottomTab,
    status_message: String,
    status_is_error: bool,
}

const SPEEDS: [(usize, &str); 6] = [
    (1, "1 t/f"),
    (5, "5 t/f"),
    (15, "15 t/f"),
    (50, "50 t/f"),
    (150, "150 t/f"),
    (500, "500 t/f"),
];

impl SimulatorApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let terminals = scan_mt5_terminals();
        let mut logs = Vec::new();
        let scan_msg = if terminals.is_empty() {
            "No MT5 terminals detected. Use 'Load Sample' or 'Import'.".to_string()
        } else {
            format!("Found {} MT5 terminal(s) on device.", terminals.len())
        };
        logs.push(format!("[{}] {}", Local::now().format("%H:%M:%S"), scan_msg));
        for t in &terminals {
            logs.push(format!(
                "[{}] Terminal: {} | data: {}",
                Local::now().format("%H:%M:%S"),
                t.exe_path.display(),
                t.data_folder_summary()
            ));
        }

        let mut app = Self {
            terminals,
            selected_terminal: 0,
            broker_symbols: vec![
                "XAUUSD".to_string(),
                "EURUSD".to_string(),
                "GBPUSD".to_string(),
                "USDJPY".to_string(),
                "BTCUSD".to_string(),
                "US30".to_string(),
            ],
            symbol_input: "XAUUSD".to_string(),
            timeframe: Timeframe::M15,
            start_date_input: "2025-01-02".to_string(),
            end_date_input: "2025-01-03".to_string(),
            catalog: Vec::new(),
            drawings_by_dataset: HashMap::new(),
            active_dataset_file: None,
            show_data_manager: false,
            session_dirty: false,
            pull_rx: None,
            pull_cancel: None,
            pull_in_progress: false,
            pull_stage: PullStage::Connecting,
            pull_progress: 0.0,
            pull_status: String::new(),
            show_trace_window: false,
            stack_trace: String::new(),
            logs,
            dataset: None,
            current_tick_idx: 0,
            cached_bars: Vec::new(),
            cached_bars_tick_idx: 0,
            cached_bars_tf: Timeframe::M15,
            tick_prev_price: None,
            tick_last_dir: 1,
            tick_cvd: 0,
            is_playing: false,
            speed_idx: 1,
            last_tick_time: Instant::now(),
            jump_to_input: String::new(),
            jump_picker: DateTimePickerState::default(),
            balance_input: "10000".to_string(),
            account: AccountState::new(10_000.0),
            lots_input: 0.10,
            sl_input: String::new(),
            tp_input: String::new(),
            chart_state: ChartState::default(),
            ind_settings: IndicatorSettings::default(),
            show_indicators_window: false,
            show_wiki_window: false,
            wiki_selected: IndicatorKind::Vwap,
            bottom_tab: BottomTab::Positions,
            status_message: scan_msg,
            status_is_error: false,
        };

        // Restore saved session automatically on startup
        if let Some(sess) = load_session() {
            if let Some(saved_exe) = &sess.selected_terminal_exe {
                if let Some(idx) = app
                    .terminals
                    .iter()
                    .position(|t| t.exe_path.to_string_lossy() == *saved_exe)
                {
                    app.selected_terminal = idx;
                }
            }
            if !sess.broker_symbols.is_empty() {
                app.broker_symbols = sess.broker_symbols;
            }
            app.symbol_input = sess.symbol_input;
            app.timeframe = sess.timeframe;
            app.start_date_input = sess.start_date_input;
            app.end_date_input = sess.end_date_input;
            app.balance_input = sess.balance_input;
            app.lots_input = sess.lots_input;
            app.account = sess.account;
            app.catalog = sess.catalog;
            app.drawings_by_dataset = sess.drawings_by_dataset;
            app.active_dataset_file = sess.active_dataset_file.clone();

            if let Some(file_name) = sess.active_dataset_file {
                match load_dataset_from_library(&file_name) {
                    Ok(ds) => {
                        let max_idx = ds.ticks.len().saturating_sub(1);
                        app.current_tick_idx = sess.current_tick_idx.min(max_idx);
                        app.dataset = Some(ds);
                        app.restore_drawings_for(&file_name);
                        app.refresh_bars_cache();
                        app.log(format!(
                            "Restored session: {} at tick {}/{}",
                            file_name,
                            app.current_tick_idx + 1,
                            app.dataset.as_ref().map(|d| d.ticks.len()).unwrap_or(0)
                        ));
                    }
                    Err(e) => {
                        app.active_dataset_file = None;
                        app.log(format!("Could not restore last dataset: {}", e));
                    }
                }
            }
        }

        app
    }

    fn save_current_drawings(&mut self) {
        if let Some(fname) = &self.active_dataset_file {
            self.drawings_by_dataset.insert(
                fname.clone(),
                SavedDrawings {
                    drawings: self.chart_state.drawings.clone(),
                    rr_plan: self.chart_state.rr_plan.clone(),
                },
            );
        }
    }

    fn restore_drawings_for(&mut self, file_name: &str) {
        if let Some(saved) = self.drawings_by_dataset.get(file_name) {
            self.chart_state.drawings = saved.drawings.clone();
            self.chart_state.rr_plan = saved.rr_plan.clone();
        } else {
            self.chart_state.clear_drawings();
        }
    }

    fn persist_session(&mut self) {
        self.save_current_drawings();
        let selected_terminal_exe = self
            .terminals
            .get(self.selected_terminal)
            .map(|t| t.exe_path.to_string_lossy().into_owned());
        let state = SessionState {
            selected_terminal_exe,
            broker_symbols: self.broker_symbols.clone(),
            symbol_input: self.symbol_input.clone(),
            timeframe: self.timeframe,
            start_date_input: self.start_date_input.clone(),
            end_date_input: self.end_date_input.clone(),
            active_dataset_file: self.active_dataset_file.clone(),
            current_tick_idx: self.current_tick_idx,
            balance_input: self.balance_input.clone(),
            lots_input: self.lots_input,
            account: self.account.clone(),
            catalog: self.catalog.clone(),
            drawings_by_dataset: self.drawings_by_dataset.clone(),
        };
        if let Err(e) = save_session(&state) {
            self.log(format!("Session save warning: {}", e));
        }
        self.session_dirty = false;
    }

    fn log(&mut self, msg: impl Into<String>) {
        let line = format!("[{}] {}", Local::now().format("%H:%M:%S"), msg.into());
        self.logs.push(line);
        if self.logs.len() > 400 {
            let drain = self.logs.len() - 400;
            self.logs.drain(0..drain);
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        let m = msg.into();
        self.status_message = m.clone();
        self.status_is_error = is_error;
        self.log(m);
    }

    fn clear_active_chart(&mut self) {
        self.dataset = None;
        self.active_dataset_file = None;
        self.cached_bars.clear();
        self.current_tick_idx = 0;
        self.cached_bars_tick_idx = 0;
        self.is_playing = false;
        self.chart_state.clear_drawings();
        self.chart_state.reset_view();
        self.sl_input.clear();
        self.tp_input.clear();
        self.account.reset(self.parse_balance_input());
        self.session_dirty = true;
        self.set_status("Cleared active chart data.", false);
    }

    fn current_tick(&self) -> Option<Tick> {
        let ds = self.dataset.as_ref()?;
        ds.ticks
            .get(self.current_tick_idx.min(ds.ticks.len().saturating_sub(1)))
            .copied()
    }

    fn refresh_bars_cache(&mut self) {
        let Some(ds) = &self.dataset else {
            self.cached_bars.clear();
            return;
        };
        if ds.ticks.is_empty() {
            self.cached_bars.clear();
            return;
        }
        let idx = self.current_tick_idx.min(ds.ticks.len() - 1);
        if self.cached_bars_tf != self.timeframe
            || idx < self.cached_bars_tick_idx
            || self.cached_bars.is_empty()
        {
            self.cached_bars =
                build_bars_from_ticks(&ds.ticks[..=idx], self.timeframe, ds.specs.point);
            self.tick_prev_price = Some(ds.ticks[idx].bid);
            self.tick_last_dir = self
                .cached_bars
                .last()
                .map(|b| if b.delta >= 0 { 1 } else { -1 })
                .unwrap_or(1);
            self.tick_cvd = self.cached_bars.last().map(|b| b.cvd).unwrap_or(0);
        } else if idx > self.cached_bars_tick_idx {
            let tf_sec = self.timeframe.seconds();
            let point = ds.specs.point;
            for &t in &ds.ticks[(self.cached_bars_tick_idx + 1)..=idx] {
                push_tick_to_bars(
                    &mut self.cached_bars,
                    t,
                    tf_sec,
                    point,
                    &mut self.tick_prev_price,
                    &mut self.tick_last_dir,
                    &mut self.tick_cvd,
                );
            }
        }
        self.cached_bars_tick_idx = idx;
        self.cached_bars_tf = self.timeframe;
    }

    fn apply_dataset(&mut self, mut ds: Dataset, save_to_lib: bool, existing_file: Option<String>) {
        // Save drawings for the previously active dataset before switching.
        self.save_current_drawings();
        ds.ensure_ticks();
        let mut merged_note = String::new();
        if save_to_lib {
            match save_merged_dataset_to_library(ds.clone(), &mut self.catalog) {
                Ok((entry, merged_ds, replaced_files)) => {
                    ds = merged_ds;
                    let new_name = entry.file_name.clone();
                    // Migrate drawings from any superseded overlapping dataset file(s).
                    let mut migrated = self
                        .drawings_by_dataset
                        .get(&new_name)
                        .cloned()
                        .unwrap_or_default();
                    for old_name in &replaced_files {
                        if let Some(old_saved) = self.drawings_by_dataset.remove(old_name) {
                            migrated.drawings.extend(old_saved.drawings);
                            if migrated.rr_plan.is_none() {
                                migrated.rr_plan = old_saved.rr_plan;
                            }
                        }
                    }
                    if !migrated.drawings.is_empty() || migrated.rr_plan.is_some() {
                        self.drawings_by_dataset.insert(new_name.clone(), migrated);
                    }
                    self.active_dataset_file = Some(new_name);
                    if !replaced_files.is_empty() {
                        merged_note =
                            format!(" [merged with {} existing file(s)]", replaced_files.len());
                    }
                    self.log(format!(
                        "Saved ticks locally under {}{}",
                        datasets_dir().display(),
                        merged_note
                    ));
                }
                Err(e) => {
                    self.log(format!("Failed to save dataset locally: {}", e));
                }
            }
        } else {
            self.active_dataset_file = existing_file;
        }

        let initial_tick_idx = (ds.ticks.len() / 3).min(ds.ticks.len().saturating_sub(1));
        self.lots_input = self
            .lots_input
            .clamp(ds.specs.volume_min, ds.specs.volume_max);
        let msg = format!(
            "Loaded {} — {} ticks ({}){}",
            ds.specs.symbol,
            ds.ticks.len(),
            if ds.broker.is_empty() {
                ds.source.as_str()
            } else {
                ds.broker.as_str()
            },
            merged_note
        );
        self.dataset = Some(ds);
        self.current_tick_idx = initial_tick_idx;
        self.cached_bars.clear();
        self.refresh_bars_cache();
        self.is_playing = false;
        self.chart_state.reset_view();
        if let Some(fname) = self.active_dataset_file.clone() {
            self.restore_drawings_for(&fname);
        } else {
            self.chart_state.clear_drawings();
        }
        self.sl_input.clear();
        self.tp_input.clear();
        self.account.reset(self.parse_balance_input());
        self.session_dirty = true;
        self.set_status(msg, false);
    }

    fn parse_balance_input(&self) -> f64 {
        self.balance_input
            .trim()
            .replace(',', "")
            .parse::<f64>()
            .ok()
            .filter(|&v| v > 0.0)
            .unwrap_or(10_000.0)
    }

    fn step_ticks(&mut self, count: usize) {
        let Some(ds) = &self.dataset else { return };
        if ds.ticks.is_empty() {
            return;
        }
        let max_idx = ds.ticks.len() - 1;
        let mut last_closed = None;
        for _ in 0..count {
            if self.current_tick_idx >= max_idx {
                self.is_playing = false;
                self.set_status("Reached end of loaded tick stream.", false);
                break;
            }
            self.current_tick_idx += 1;
            let tick = ds.ticks[self.current_tick_idx];
            let closed = self.account.process_tick_sl_tp(&ds.specs, tick);
            if let Some(last) = closed.into_iter().last() {
                last_closed = Some((last, ds.specs.currency_profit.clone()));
            }
        }
        if let Some(((id, reason, pnl), curr)) = last_closed {
            self.session_dirty = true;
            self.set_status(
                format!(
                    "Position #{} closed by {} ({:+.2} {})",
                    id,
                    reason.label(),
                    pnl,
                    curr
                ),
                false,
            );
        }
        self.refresh_bars_cache();
    }

    fn step_back_ticks(&mut self, count: usize) {
        self.is_playing = false;
        self.current_tick_idx = self.current_tick_idx.saturating_sub(count);
        self.refresh_bars_cache();
    }

    fn jump_to_date(&mut self) {
        let Some(ds) = &self.dataset else {
            self.set_status("No tick data loaded to jump within.", true);
            return;
        };
        if ds.ticks.is_empty() {
            return;
        }
        let raw = self.jump_to_input.trim();
        if raw.is_empty() {
            return;
        }

        let target_msc = if let Ok(dt) =
            chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        {
            dt.and_utc().timestamp_millis()
        } else if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M") {
            dt.and_utc().timestamp_millis()
        } else if let Ok(d) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
            d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis()
        } else {
            self.set_status(
                format!(
                    "Invalid Jump date '{}'. Use YYYY-MM-DD or YYYY-MM-DD HH:MM (UTC).",
                    raw
                ),
                true,
            );
            return;
        };

        let first_msc = ds.ticks.first().unwrap().time_msc;
        let last_msc = ds.ticks.last().unwrap().time_msc;
        let total_ticks = ds.ticks.len();
        let idx = ds.ticks.partition_point(|t| t.time_msc < target_msc);
        let clamped_idx = idx.min(total_ticks - 1);
        let landed = ds.ticks[clamped_idx];

        self.is_playing = false;
        self.current_tick_idx = clamped_idx;
        self.chart_state.auto_follow = true;
        self.chart_state.pan_offset = 0.0;
        self.refresh_bars_cache();
        self.session_dirty = true;

        if target_msc < first_msc || target_msc > last_msc {
            let fmt = |ms: i64| {
                chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms)
                    .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|| ms.to_string())
            };
            self.set_status(
                format!(
                    "Out of range ({} → {}). Jumped to nearest: {}",
                    fmt(first_msc),
                    fmt(last_msc),
                    landed.format_time_msc()
                ),
                false,
            );
        } else {
            self.set_status(
                format!(
                    "Jumped to {} (tick {}/{})",
                    landed.format_time_msc(),
                    clamped_idx + 1,
                    total_ticks
                ),
                false,
            );
        }
    }

    fn place_order(&mut self, side: OrderSide) {
        let (specs, tick) = match (&self.dataset, self.current_tick()) {
            (Some(ds), Some(t)) => (ds.specs.clone(), t),
            _ => {
                self.set_status("No tick data loaded.", true);
                return;
            }
        };
        let lots = self.lots_input.clamp(specs.volume_min, specs.volume_max);
        let entry = match side {
            OrderSide::Buy => tick.ask,
            OrderSide::Sell => tick.bid,
        };
        let sl = self.sl_input.trim().parse::<f64>().ok();
        let tp = self.tp_input.trim().parse::<f64>().ok();

        let id = self
            .account
            .open_position(side, lots, entry, sl, tp, tick.time_sec());
        self.chart_state.rr_plan = None;
        self.session_dirty = true;
        self.set_status(
            format!(
                "Opened #{} {} {:.2} {} @ {}",
                id,
                side.label(),
                lots,
                specs.symbol,
                specs.format_price(entry)
            ),
            false,
        );
    }

    fn finish_pull(&mut self) {
        self.pull_in_progress = false;
        self.pull_progress = 0.0;
        self.pull_status.clear();
        self.pull_rx = None;
        self.pull_cancel = None;
    }

    fn cancel_pull(&mut self) {
        if let Some(flag) = &self.pull_cancel {
            flag.store(true, Ordering::Relaxed);
            self.pull_status = "Cancelling...".to_string();
            self.log("Cancellation requested by user.");
        }
    }

    fn start_pull_symbols(&mut self) {
        if self.pull_in_progress {
            return;
        }
        let Some(term) = self.terminals.get(self.selected_terminal).cloned() else {
            self.set_status("No MT5 terminal selected. Click 'Scan' first.", true);
            return;
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.pull_rx = Some(rx);
        self.pull_cancel = Some(cancel.clone());
        self.pull_in_progress = true;
        self.pull_stage = PullStage::Connecting;
        self.pull_progress = 0.0;
        self.pull_status = "1/3 Connecting to MT5...".to_string();
        self.stack_trace.clear();

        thread::spawn(move || {
            fetch_broker_symbols(&term.exe_path, &tx, cancel);
        });
    }

    fn start_pull_ticks(&mut self) {
        if self.pull_in_progress {
            return;
        }
        let Some(term) = self.terminals.get(self.selected_terminal).cloned() else {
            self.set_status("No MT5 terminal selected. Click 'Scan' or 'Load Sample'.", true);
            return;
        };
        let symbol = self.symbol_input.trim().to_string();
        let chart_tf = self.timeframe;
        let start_str = self.start_date_input.trim().to_string();
        let end_str = self.end_date_input.trim().to_string();

        let dt_from = match chrono::NaiveDate::parse_from_str(&start_str, "%Y-%m-%d") {
            Ok(d) => d,
            Err(_) => {
                self.set_status(format!("Invalid From date '{}' (use YYYY-MM-DD)", start_str), true);
                return;
            }
        };
        let dt_to = match chrono::NaiveDate::parse_from_str(&end_str, "%Y-%m-%d") {
            Ok(d) => d,
            Err(_) => {
                self.set_status(format!("Invalid To date '{}' (use YYYY-MM-DD)", end_str), true);
                return;
            }
        };
        if dt_to < dt_from {
            self.set_status("'To' date must be on or after 'From' date.", true);
            return;
        }

        // Check locally cached ranges for this symbol so we only download missing date gaps.
        let mut existing_ranges = Vec::new();
        let mut first_matching_file: Option<String> = None;
        for e in &self.catalog {
            if e.symbol.trim().eq_ignore_ascii_case(&symbol) {
                if let (Ok(a), Ok(b)) = (
                    chrono::NaiveDate::parse_from_str(&e.from_date, "%Y-%m-%d"),
                    chrono::NaiveDate::parse_from_str(&e.to_date, "%Y-%m-%d"),
                ) {
                    existing_ranges.push((a, b));
                    if first_matching_file.is_none() {
                        first_matching_file = Some(e.file_name.clone());
                    }
                }
            }
        }
        let missing = compute_missing_ranges(dt_from, dt_to, &existing_ranges);
        if missing.is_empty() {
            if let Some(fname) = first_matching_file {
                match load_dataset_from_library(&fname) {
                    Ok(ds) => {
                        self.apply_dataset(ds, false, Some(fname));
                        self.set_status(
                            format!("{} {}..{} already cached — loaded from disk.", symbol, dt_from, dt_to),
                            false,
                        );
                        return;
                    }
                    Err(e) => {
                        self.log(format!("Cache miss ({}); falling back to MT5 pull.", e));
                    }
                }
            }
        }
        let ranges_to_pull = if missing.is_empty() {
            vec![(dt_from, dt_to)]
        } else {
            missing
        };
        if !existing_ranges.is_empty() && ranges_to_pull != vec![(dt_from, dt_to)] {
            let gap_desc = ranges_to_pull
                .iter()
                .map(|(a, b)| format!("{}..{}", a, b))
                .collect::<Vec<_>>()
                .join(", ");
            self.log(format!("Smart cache: pulling only missing gap(s): {}", gap_desc));
        }

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.pull_rx = Some(rx);
        self.pull_cancel = Some(cancel.clone());
        self.pull_in_progress = true;
        self.pull_stage = PullStage::Connecting;
        self.pull_progress = 0.0;
        self.pull_status = format!("1/3 Connecting ({})...", symbol);
        self.stack_trace.clear();

        thread::spawn(move || {
            pull_ticks_from_mt5_ranges(
                &term.exe_path,
                &symbol,
                chart_tf,
                &ranges_to_pull,
                &tx,
                cancel,
            );
        });
    }

    fn poll_pull_events(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &self.pull_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                PullEvent::Stage {
                    stage,
                    progress,
                    status,
                } => {
                    self.pull_stage = stage;
                    self.pull_progress = progress.clamp(0.0, 1.0);
                    self.pull_status = status;
                }
                PullEvent::Log(line) => {
                    self.log(line);
                }
                PullEvent::SymbolsReady(symbols) => {
                    let count = symbols.len();
                    self.broker_symbols = symbols;
                    self.session_dirty = true;
                    self.finish_pull();
                    self.set_status(format!("Loaded {} symbols from broker.", count), false);
                }
                PullEvent::DatasetReady(ds) => {
                    self.finish_pull();
                    self.apply_dataset(ds, true, None);
                }
                PullEvent::Cancelled => {
                    self.finish_pull();
                    self.set_status("MT5 pull cancelled.", false);
                }
                PullEvent::Error { message, trace } => {
                    self.finish_pull();
                    self.stack_trace = trace;
                    self.show_trace_window = true;
                    self.set_status(message, true);
                }
            }
        }
    }

    fn sync_order_inputs_from_rr(&mut self) {
        if let (Some(ds), Some(rr)) = (&self.dataset, &self.chart_state.rr_plan) {
            self.sl_input = ds.specs.format_price(rr.sl);
            self.tp_input = ds.specs.format_price(rr.tp);
        }
    }

    fn render_top_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("MT5:").strong());

            let selected_text = self
                .terminals
                .get(self.selected_terminal)
                .map(|t| t.display_label())
                .unwrap_or_else(|| "(None detected)".to_string());

            egui::ComboBox::from_id_salt("terminal_picker")
                .width(210.0)
                .selected_text(selected_text)
                .show_ui(ui, |ui| {
                    for (i, term) in self.terminals.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.selected_terminal, i, term.display_label())
                            .changed()
                        {
                            self.session_dirty = true;
                        }
                    }
                });

            if ui.button("Scan").clicked() {
                self.terminals = scan_mt5_terminals();
                self.selected_terminal = 0;
                if self.terminals.is_empty() {
                    self.set_status("Scan complete: no MT5 terminals found.", true);
                } else {
                    self.set_status(
                        format!("Found {} MT5 terminal(s).", self.terminals.len()),
                        false,
                    );
                }
            }

            if ui
                .add_enabled(!self.pull_in_progress, egui::Button::new("Load Symbols"))
                .clicked()
            {
                self.start_pull_symbols();
            }

            ui.separator();

            // Merged searchable symbol input with autocomplete dropdown directly below it
            ui.label("Symbol:");
            let sym_id = ui.make_persistent_id("symbol_autocomplete_input");
            let popup_id = ui.make_persistent_id("symbol_autocomplete_popup");
            let sym_resp = ui.add(
                egui::TextEdit::singleline(&mut self.symbol_input)
                    .id(sym_id)
                    .desired_width(115.0)
                    .hint_text("Type symbol..."),
            );
            if sym_resp.gained_focus() || sym_resp.clicked() || sym_resp.changed() {
                ui.memory_mut(|m| m.open_popup(popup_id));
            }
            if ui.memory(|m| m.is_popup_open(popup_id)) {
                let query = self.symbol_input.trim().to_uppercase();
                let popup_pos = sym_resp.rect.left_bottom() + Vec2::new(0.0, 2.0);
                let popup_w = sym_resp.rect.width().max(136.0);
                let mut pick: Option<String> = None;
                let area_resp = egui::Area::new(popup_id)
                    .order(egui::Order::Foreground)
                    .fixed_pos(popup_pos)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style())
                            .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                            .show(ui, |ui| {
                                ui.set_width(popup_w);
                                ScrollArea::vertical()
                                    .max_height(240.0)
                                    .auto_shrink([false, true])
                                    .scroll_bar_visibility(
                                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                                    )
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let mut shown = 0;
                                        for sym in &self.broker_symbols {
                                            if query.is_empty()
                                                || sym.to_uppercase().contains(&query)
                                            {
                                                let item_w = ui.available_width();
                                                let resp = ui.add_sized(
                                                    [item_w, 20.0],
                                                    egui::SelectableLabel::new(
                                                        self.symbol_input == *sym,
                                                        sym,
                                                    ),
                                                );
                                                if resp.clicked() {
                                                    pick = Some(sym.clone());
                                                }
                                                shown += 1;
                                                if shown >= 150 {
                                                    ui.label(
                                                        RichText::new("Keep typing to filter…")
                                                            .small(),
                                                    );
                                                    break;
                                                }
                                            }
                                        }
                                        if shown == 0 {
                                            ui.label(
                                                RichText::new("No matching symbols").small(),
                                            );
                                        }
                                    });
                            });
                    });

                if let Some(chosen) = pick {
                    self.symbol_input = chosen;
                    self.session_dirty = true;
                    ui.memory_mut(|m| m.close_popup());
                } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
                    || (ui.input(|i| i.pointer.any_click())
                        && !sym_resp.hovered()
                        && !area_resp.response.hovered())
                {
                    ui.memory_mut(|m| m.close_popup());
                }
            }

            ui.label("From:");
            if date_picker_button(ui, "from_date", &mut self.start_date_input, 92.0) {
                self.session_dirty = true;
            }

            ui.label("To:");
            if date_picker_button(ui, "to_date", &mut self.end_date_input, 92.0) {
                self.session_dirty = true;
            }

            if self.pull_in_progress {
                if ui
                    .button(RichText::new("Cancel Pull").color(Color32::from_rgb(241, 116, 108)))
                    .clicked()
                {
                    self.cancel_pull();
                }
            } else if ui.button(RichText::new("Pull Ticks").strong()).clicked() {
                self.start_pull_ticks();
            }

            if ui
                .button(format!("Tick Data ({})", self.catalog.len()))
                .clicked()
            {
                self.show_data_manager = !self.show_data_manager;
            }

            if ui.button("Load Sample").clicked() {
                let ds = generate_sample_ticks_dataset(
                    &self.symbol_input,
                    self.timeframe,
                    &self.start_date_input,
                    4500,
                );
                self.apply_dataset(ds, true, None);
            }

            if ui.button("Import").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Dataset JSON", &["json"])
                    .pick_file()
                {
                    match load_dataset_json(&path) {
                        Ok(ds) => self.apply_dataset(ds, true, None),
                        Err(e) => self.set_status(e, true),
                    }
                }
            }

            if ui
                .add_enabled(self.dataset.is_some(), egui::Button::new("Save"))
                .clicked()
            {
                if let Some(ds) = &self.dataset {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("{}_ticks.json", ds.specs.symbol))
                        .add_filter("Dataset JSON", &["json"])
                        .save_file()
                    {
                        match save_dataset_json(ds, &path) {
                            Ok(()) => self.set_status(
                                format!("Saved dataset to {}", path.display()),
                                false,
                            ),
                            Err(e) => self.set_status(e, true),
                        }
                    }
                }
            }
        });
    }

    fn render_replay_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let play_label = if self.is_playing { "Pause" } else { "Play" };
            if ui.button(RichText::new(play_label).strong()).clicked() {
                self.is_playing = !self.is_playing;
                self.last_tick_time = Instant::now();
            }
            if ui.button("-1t").clicked() {
                self.step_back_ticks(1);
            }
            if ui.button("+1t").clicked() {
                self.step_ticks(1);
            }
            if ui.button("+25t").clicked() {
                self.step_ticks(25);
            }

            ui.separator();
            ui.label("Speed:");
            egui::ComboBox::from_id_salt("speed_picker")
                .width(74.0)
                .selected_text(SPEEDS[self.speed_idx].1)
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in SPEEDS.iter().enumerate() {
                        ui.selectable_value(&mut self.speed_idx, i, *label);
                    }
                });

            ui.separator();

            let slider_info = self.dataset.as_ref().map(|ds| {
                let max_idx = ds.ticks.len().saturating_sub(1);
                let total = ds.ticks.len();
                let tick = ds.ticks.get(self.current_tick_idx.min(max_idx)).copied();
                (max_idx, total, tick)
            });
            if let Some((max_idx, total, tick)) = slider_info {
                let mut idx = self.current_tick_idx.min(max_idx);
                if ui
                    .add(
                        egui::Slider::new(&mut idx, 0..=max_idx)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .changed()
                {
                    self.current_tick_idx = idx;
                    self.is_playing = false;
                    self.refresh_bars_cache();
                }
                if let Some(tick) = tick {
                    ui.monospace(format!(
                        "{}  ({}/{})",
                        tick.format_time_msc(),
                        self.current_tick_idx + 1,
                        total
                    ));
                }

                ui.separator();
                ui.label("Jump:");
                let jump_popup_id = ui.make_persistent_id("jump_datetime_popup");
                let jump_btn = ui.button(
                    RichText::new(if self.jump_to_input.trim().is_empty() {
                        "Pick Date & Time".to_string()
                    } else {
                        self.jump_to_input.clone()
                    })
                    .monospace(),
                );
                if jump_btn.clicked() {
                    let was_open = ui.memory(|m| m.is_popup_open(jump_popup_id));
                    if was_open {
                        ui.memory_mut(|m| m.close_popup());
                    } else {
                        if let Some(t) = tick {
                            self.jump_picker.set_from_timestamp_ms(t.time_msc);
                            self.jump_to_input = self.jump_picker.format_datetime();
                        }
                        ui.memory_mut(|m| m.open_popup(jump_popup_id));
                    }
                }

                let ds_bounds = self.dataset.as_ref().and_then(|ds| {
                    let first = ds.ticks.first()?.time_msc;
                    let last = ds.ticks.last()?.time_msc;
                    let lo = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(first)?.date_naive();
                    let hi = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(last)?.date_naive();
                    Some((lo, hi))
                });

                if ui.memory(|m| m.is_popup_open(jump_popup_id)) {
                    let pos = jump_btn.rect.left_bottom() + Vec2::new(0.0, 2.0);
                    let mut do_jump = false;
                    let area_resp = egui::Area::new(jump_popup_id)
                        .order(egui::Order::Foreground)
                        .fixed_pos(pos)
                        .show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                ui.set_max_width(400.0);
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        let (lo, hi) = ds_bounds
                                            .map(|(a, b)| (Some(a), Some(b)))
                                            .unwrap_or((None, None));
                                        if let Some(d) = calendar_grid(
                                            ui,
                                            &mut self.jump_picker.view_year,
                                            &mut self.jump_picker.view_month,
                                            self.jump_picker.selected_date,
                                            lo,
                                            hi,
                                        ) {
                                            self.jump_picker.selected_date = d;
                                            self.jump_to_input = self.jump_picker.format_datetime();
                                        }
                                    });
                                    ui.separator();
                                    ui.vertical(|ui| {
                                        analog_clock_picker(
                                            ui,
                                            &mut self.jump_picker.hour,
                                            &mut self.jump_picker.minute,
                                            &mut self.jump_picker.second,
                                            &mut self.jump_picker.clock_mode,
                                        );
                                        self.jump_to_input = self.jump_picker.format_datetime();
                                    });
                                });
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.monospace(self.jump_picker.format_datetime());
                                    if ui.button(RichText::new("Jump").strong()).clicked() {
                                        do_jump = true;
                                    }
                                    if ui.small_button("Close").clicked() {
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                });
                            });
                        });

                    if do_jump {
                        self.jump_to_input = self.jump_picker.format_datetime();
                        self.jump_to_date();
                        ui.memory_mut(|m| m.close_popup());
                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
                        || (ui.input(|i| i.pointer.any_click())
                            && !jump_btn.hovered()
                            && !area_resp.response.hovered())
                    {
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            }
        });
    }

    /// MT5-style vector-icon drawing toolbar + chart display timeframe selector.
    fn render_drawing_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let old_tf = self.timeframe;
            egui::ComboBox::from_id_salt("tf_picker")
                .width(56.0)
                .selected_text(self.timeframe.label())
                .show_ui(ui, |ui| {
                    for tf in Timeframe::ALL {
                        ui.selectable_value(&mut self.timeframe, tf, tf.label());
                    }
                });
            if self.timeframe != old_tf {
                self.session_dirty = true;
                self.refresh_bars_cache();
            }

            ui.separator();

            let icon_tools = [
                (ChartTool::Cursor, "Cursor (Select / Pan / Drag Entry or SL-TP)"),
                (ChartTool::Crosshair, "Crosshair"),
                (ChartTool::VerticalLine, "Vertical Line"),
                (ChartTool::HorizontalLine, "Horizontal Line"),
                (ChartTool::Trendline, "Trendline"),
                (ChartTool::Channel, "Equidistant Channel"),
                (ChartTool::Fibonacci, "Fibonacci Retracement"),
                (ChartTool::Text, "Text Label"),
            ];
            for (i, (tool, tip)) in icon_tools.into_iter().enumerate() {
                if i == 2 {
                    ui.separator();
                }
                let selected = self.chart_state.tool == tool;
                if tool_icon_button(ui, tool, selected, tip) {
                    self.chart_state.tool = tool;
                }
            }

            egui::ComboBox::from_id_salt("shape_picker")
                .width(96.0)
                .selected_text(format!("Shape: {}", self.chart_state.last_shape.label()))
                .show_ui(ui, |ui| {
                    for kind in [ShapeKind::Rectangle, ShapeKind::Triangle, ShapeKind::Circle] {
                        if ui
                            .selectable_label(
                                self.chart_state.tool == ChartTool::Shape(kind),
                                kind.label(),
                            )
                            .clicked()
                        {
                            self.chart_state.last_shape = kind;
                            self.chart_state.tool = ChartTool::Shape(kind);
                        }
                    }
                });

            if self.chart_state.tool == ChartTool::Text {
                ui.add(
                    egui::TextEdit::singleline(&mut self.chart_state.text_draft)
                        .desired_width(90.0)
                        .hint_text("Label text"),
                );
            }

            ui.separator();
            ui.selectable_value(&mut self.chart_state.tool, ChartTool::LongRr, "Long TP/SL");
            ui.selectable_value(&mut self.chart_state.tool, ChartTool::ShortRr, "Short TP/SL");
            ui.selectable_value(&mut self.chart_state.tool, ChartTool::Measure, "Measure");

            ui.separator();
            if ui.small_button("Undo").clicked() {
                self.chart_state.undo_drawing();
                self.session_dirty = true;
            }
            if ui.small_button("Clear").clicked() {
                self.chart_state.clear_drawings();
                self.session_dirty = true;
            }
            if ui
                .small_button("Reset View")
                .on_hover_text("Reset price & time scaling")
                .clicked()
            {
                self.chart_state.reset_view();
            }
            ui.checkbox(&mut self.chart_state.auto_follow, "Follow");
            ui.separator();
            ui.toggle_value(&mut self.chart_state.show_grid, "Grid")
                .on_hover_text("Toggle chart gridlines");
            ui.toggle_value(&mut self.chart_state.show_volume_profile, "Profile")
                .on_hover_text("Toggle Visible-Range Volume Profile (POC / VAH / VAL)");
            ui.toggle_value(&mut self.chart_state.show_footprint, "Footprint")
                .on_hover_text("Toggle Footprint / Cluster candles (zoom in for Sell×Buy numbers)");
            ui.toggle_value(&mut self.chart_state.show_delta_cvd, "Delta/CVD")
                .on_hover_text("Toggle Tick Delta & Cumulative Volume Delta sub-panel");
            ui.toggle_value(&mut self.chart_state.show_trade_history, "Trades")
                .on_hover_text("Toggle closed trade history markers on the chart");
            ui.separator();
            if ui
                .button("Indicators")
                .on_hover_text("Configure all statistical overlays & oscillators")
                .clicked()
            {
                self.show_indicators_window = !self.show_indicators_window;
            }
            if ui
                .button("Wiki")
                .on_hover_text("Open Indicator Wiki with formulas & sample entry pictures")
                .clicked()
            {
                self.show_wiki_window = !self.show_wiki_window;
            }
        });
    }

    fn render_sidebar(&mut self, ui: &mut Ui) {
        let cur_tick = self.current_tick();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.group(|ui| {
                    ui.label(RichText::new("Demo Account").strong());
                    ui.horizontal(|ui| {
                        ui.label("Balance:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.balance_input).desired_width(88.0),
                        );
                        if ui.button("Set / Reset").clicked() {
                            let bal = self.parse_balance_input();
                            self.account.reset(bal);
                            self.session_dirty = true;
                            self.set_status(format!("Demo balance reset to ${:.2}.", bal), false);
                        }
                    });

                    let (equity, floating, used_margin, free_margin, currency) =
                        match (&self.dataset, cur_tick) {
                            (Some(ds), Some(t)) => (
                                self.account.equity(&ds.specs, t),
                                self.account.floating_pnl(&ds.specs, t),
                                self.account.used_margin(&ds.specs),
                                self.account.free_margin(&ds.specs, t),
                                ds.specs.currency_profit.as_str(),
                            ),
                            _ => (self.account.balance, 0.0, 0.0, self.account.balance, "USD"),
                        };

                    egui::Grid::new("account_grid")
                        .num_columns(2)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("Balance:");
                            ui.monospace(format!("{:.2} {}", self.account.balance, currency));
                            ui.end_row();
                            ui.label("Equity:");
                            ui.monospace(format!("{:.2} {}", equity, currency));
                            ui.end_row();
                            ui.label("Used Margin:");
                            ui.monospace(format!("{:.2} {}", used_margin, currency));
                            ui.end_row();
                            ui.label("Free Margin:");
                            ui.monospace(format!("{:.2} {}", free_margin, currency));
                            ui.end_row();
                            ui.label("Floating PnL:");
                            let col = if floating > 0.0 {
                                Color32::from_rgb(46, 204, 113)
                            } else if floating < 0.0 {
                                Color32::from_rgb(231, 76, 60)
                            } else {
                                Color32::LIGHT_GRAY
                            };
                            ui.colored_label(col, format!("{:+.2} {}", floating, currency));
                            ui.end_row();
                            ui.label("Realized PnL:");
                            ui.monospace(format!("{:+.2} {}", self.account.realized_pnl(), currency));
                            ui.end_row();
                            ui.label("Win Rate:");
                            let wr = self
                                .account
                                .win_rate()
                                .map(|w| format!("{:.1}% ({})", w, self.account.closed_trades.len()))
                                .unwrap_or_else(|| "—".to_string());
                            ui.monospace(wr);
                            ui.end_row();
                        });
                });

                ui.add_space(6.0);

                ui.group(|ui| {
                    ui.label(RichText::new("Order Entry").strong());
                    if let (Some(ds), Some(tick)) = (&self.dataset, cur_tick) {
                        ui.horizontal(|ui| {
                            ui.label("Lots:");
                            ui.add(
                                egui::DragValue::new(&mut self.lots_input)
                                    .range(ds.specs.volume_min..=ds.specs.volume_max)
                                    .speed(ds.specs.volume_step.max(0.01))
                                    .max_decimals(2),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("SL:  ");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.sl_input).desired_width(110.0),
                            );
                            if ui.small_button("x").clicked() {
                                self.sl_input.clear();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("TP:  ");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.tp_input).desired_width(110.0),
                            );
                            if ui.small_button("x").clicked() {
                                self.tp_input.clear();
                            }
                        });

                        let est_margin = ds.specs.margin_for(self.lots_input, tick.ask);
                        let eff_lev = ds.specs.effective_leverage();
                        ui.monospace(format!(
                            "Margin ({:.2} lot): {:.2} {} (1:{:.0})",
                            self.lots_input, est_margin, ds.specs.currency_profit, eff_lev
                        ));

                        if let Ok(sl) = self.sl_input.trim().parse::<f64>() {
                            let risk = ds
                                .specs
                                .pnl(OrderSide::Buy, self.lots_input, tick.ask, sl)
                                .abs();
                            ui.monospace(format!("Est. SL: -${:.2}", risk));
                        }
                        if let Ok(tp) = self.tp_input.trim().parse::<f64>() {
                            let reward = ds
                                .specs
                                .pnl(OrderSide::Buy, self.lots_input, tick.ask, tp)
                                .abs();
                            ui.monospace(format!("Est. TP: +${:.2}", reward));
                        }

                        ui.add_space(4.0);
                        let ask_str = ds.specs.format_price(tick.ask);
                        let bid_str = ds.specs.format_price(tick.bid);
                        let mut pending_order = None;
                        ui.columns(2, |cols| {
                            let buy_btn = egui::Button::new(
                                RichText::new(format!("BUY\n{}", ask_str))
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(Color32::from_rgb(26, 127, 100));
                            if cols[0]
                                .add_sized([cols[0].available_width(), 44.0], buy_btn)
                                .clicked()
                            {
                                pending_order = Some(OrderSide::Buy);
                            }

                            let sell_btn = egui::Button::new(
                                RichText::new(format!("SELL\n{}", bid_str))
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(Color32::from_rgb(190, 56, 56));
                            if cols[1]
                                .add_sized([cols[1].available_width(), 44.0], sell_btn)
                                .clicked()
                            {
                                pending_order = Some(OrderSide::Sell);
                            }
                        });
                        if let Some(side) = pending_order {
                            self.place_order(side);
                        }
                    } else {
                        ui.label("Pull tick data to place trades.");
                    }
                });

                ui.add_space(6.0);

                ui.group(|ui| {
                    egui::CollapsingHeader::new(RichText::new("Symbol Details").strong())
                        .default_open(true)
                        .show(ui, |ui| {
                            if let Some(ds) = &self.dataset {
                                let s = &ds.specs;
                                egui::Grid::new("specs_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 3.0])
                                    .show(ui, |ui| {
                                        ui.label("Symbol:");
                                        ui.monospace(&s.symbol);
                                        ui.end_row();
                                        ui.label("Description:");
                                        ui.label(RichText::new(&s.description).small());
                                        ui.end_row();
                                        ui.label("Broker:");
                                        ui.label(
                                            RichText::new(if ds.broker.is_empty() {
                                                &ds.source
                                            } else {
                                                &ds.broker
                                            })
                                            .small(),
                                        );
                                        ui.end_row();
                                        ui.label("Account Leverage:");
                                        let lev_str = if s.leverage > 0 {
                                            format!("1:{}", s.leverage)
                                        } else {
                                            "n/a".to_string()
                                        };
                                        ui.monospace(lev_str);
                                        ui.end_row();
                                        ui.label("Symbol Leverage:");
                                        let sym_lev_str = if s.symbol_leverage > 0.0 {
                                            format!("1:{:.0}", s.symbol_leverage)
                                        } else {
                                            "n/a (re-pull)".to_string()
                                        };
                                        ui.monospace(sym_lev_str);
                                        ui.end_row();
                                        if s.margin_per_lot > 0.0 {
                                            ui.label("Margin (1.0 lot):");
                                            ui.monospace(format!(
                                                "{:.2} {}",
                                                s.margin_per_lot, s.currency_profit
                                            ));
                                            ui.end_row();
                                        }
                                        if s.margin_initial > 0.0 || s.margin_maintenance > 0.0 {
                                            ui.label("Margin Init / Maint:");
                                            ui.monospace(format!(
                                                "{:.2} / {:.2}",
                                                s.margin_initial, s.margin_maintenance
                                            ));
                                            ui.end_row();
                                        }
                                        ui.label("Contract Size:");
                                        ui.monospace(format!("{:.2}", s.contract_size));
                                        ui.end_row();
                                        ui.label("Digits / Point:");
                                        ui.monospace(format!("{} / {}", s.digits, s.point));
                                        ui.end_row();
                                        ui.label("Tick Size:");
                                        ui.monospace(format!("{}", s.tick_size));
                                        ui.end_row();
                                        ui.label("Tick Value:");
                                        ui.monospace(format!(
                                            "{:.4} {}",
                                            s.tick_value, s.currency_profit
                                        ));
                                        ui.end_row();
                                        ui.label("Spread (pts):");
                                        ui.monospace(format!("{}", s.spread_points));
                                        ui.end_row();
                                        ui.label("Stops Level:");
                                        ui.monospace(format!("{} pts", s.stops_level));
                                        ui.end_row();
                                        ui.label("Vol Min/Max/Step:");
                                        ui.monospace(format!(
                                            "{} / {} / {}",
                                            s.volume_min, s.volume_max, s.volume_step
                                        ));
                                        ui.end_row();
                                        ui.label("Swap Long / Short:");
                                        ui.monospace(format!(
                                            "{:.2} / {:.2}",
                                            s.swap_long, s.swap_short
                                        ));
                                        ui.end_row();
                                        if !s.currency_base.is_empty()
                                            || !s.currency_margin.is_empty()
                                        {
                                            ui.label("Base / Margin / Profit:");
                                            ui.monospace(format!(
                                                "{} / {} / {}",
                                                s.currency_base,
                                                s.currency_margin,
                                                s.currency_profit
                                            ));
                                            ui.end_row();
                                        }
                                        ui.label("Ticks Loaded:");
                                        ui.monospace(format!("{}", ds.ticks.len()));
                                        ui.end_row();
                                    });
                            } else {
                                ui.label("No symbol details loaded.");
                            }
                        });
                });
            });
    }

    fn render_bottom_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.bottom_tab,
                BottomTab::Positions,
                format!("Open Positions ({})", self.account.positions.len()),
            );
            ui.selectable_value(
                &mut self.bottom_tab,
                BottomTab::History,
                format!("Trade History ({})", self.account.closed_trades.len()),
            );
            if self.bottom_tab == BottomTab::Positions && !self.account.positions.is_empty() {
                if ui.button("Close All").clicked() {
                    if let (Some(ds), Some(tick)) = (&self.dataset, self.current_tick()) {
                        self.account.close_all(&ds.specs, tick);
                        self.session_dirty = true;
                        self.set_status("Closed all open positions.", false);
                    }
                }
            }
        });
        ui.separator();

        let (Some(ds), Some(tick)) = (&self.dataset, self.current_tick()) else {
            return;
        };
        let specs = ds.specs.clone();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match self.bottom_tab {
                BottomTab::Positions => {
                    if self.account.positions.is_empty() {
                        ui.label("No open positions.");
                        return;
                    }
                    let mut close_id = None;
                    egui::Grid::new("open_pos_grid")
                        .striped(true)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            for hdr in ["ID", "Side", "Lots", "Entry", "SL", "TP", "PnL", "Action"] {
                                ui.label(RichText::new(hdr).strong());
                            }
                            ui.end_row();
                            for p in &self.account.positions {
                                let exit = AccountState::exit_price_for(p.side, tick);
                                let pnl = specs.pnl(p.side, p.lots, p.entry_price, exit);
                                let pnl_col = if pnl >= 0.0 {
                                    Color32::from_rgb(46, 204, 113)
                                } else {
                                    Color32::from_rgb(231, 76, 60)
                                };
                                ui.monospace(format!("#{}", p.id));
                                ui.monospace(p.side.label());
                                ui.monospace(format!("{:.2}", p.lots));
                                ui.monospace(specs.format_price(p.entry_price));
                                ui.monospace(
                                    p.sl.map(|v| specs.format_price(v))
                                        .unwrap_or_else(|| "—".to_string()),
                                );
                                ui.monospace(
                                    p.tp.map(|v| specs.format_price(v))
                                        .unwrap_or_else(|| "—".to_string()),
                                );
                                ui.colored_label(pnl_col, format!("{:+.2}", pnl));
                                if ui.small_button("Close").clicked() {
                                    close_id = Some((p.id, exit));
                                }
                                ui.end_row();
                            }
                        });
                    if let Some((id, exit)) = close_id {
                        self.account.close_position(
                            id,
                            &specs,
                            exit,
                            tick.time_sec(),
                            CloseReason::Manual,
                        );
                        self.session_dirty = true;
                    }
                }
                BottomTab::History => {
                    if self.account.closed_trades.is_empty() {
                        ui.label("No closed trades yet.");
                        return;
                    }
                    egui::Grid::new("history_grid")
                        .striped(true)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            for hdr in ["ID", "Side", "Lots", "Entry", "Exit", "Reason", "PnL"] {
                                ui.label(RichText::new(hdr).strong());
                            }
                            ui.end_row();
                            for t in self.account.closed_trades.iter().rev() {
                                let pnl_col = if t.pnl >= 0.0 {
                                    Color32::from_rgb(46, 204, 113)
                                } else {
                                    Color32::from_rgb(231, 76, 60)
                                };
                                ui.monospace(format!("#{}", t.id));
                                ui.monospace(t.side.label());
                                ui.monospace(format!("{:.2}", t.lots));
                                ui.monospace(specs.format_price(t.entry_price));
                                ui.monospace(specs.format_price(t.exit_price));
                                ui.monospace(t.reason.label());
                                ui.colored_label(pnl_col, format!("{:+.2}", t.pnl));
                                ui.end_row();
                            }
                        });
                }
            });
    }

    fn render_data_manager_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_data_manager;
        let mut load_file: Option<String> = None;
        let mut delete_file: Option<String> = None;
        let mut clear_active = false;

        egui::Window::new("Downloaded Tick Data")
            .open(&mut open)
            .default_size(Vec2::new(660.0, 320.0))
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Storage: {}", datasets_dir().display())).small(),
                    );
                    if ui.small_button("Open Folder").clicked() {
                        open_data_folder_in_explorer();
                    }
                    if ui
                        .add_enabled(self.dataset.is_some(), egui::Button::new("Clear Active Chart"))
                        .clicked()
                    {
                        clear_active = true;
                    }
                });
                ui.separator();

                if self.catalog.is_empty() {
                    ui.label("No downloaded tick datasets saved yet. Pull ticks from MT5 or click 'Load Sample'.");
                    return;
                }

                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("catalog_grid")
                            .striped(true)
                            .spacing([14.0, 5.0])
                            .show(ui, |ui| {
                                for hdr in ["Symbol", "Broker / Source", "From", "To", "Ticks", "Actions"] {
                                    ui.label(RichText::new(hdr).strong());
                                }
                                ui.end_row();

                                for entry in &self.catalog {
                                    let is_active = self.active_dataset_file.as_deref()
                                        == Some(entry.file_name.as_str());
                                    let sym_text = if is_active {
                                        RichText::new(format!("{} (active)", entry.symbol)).strong()
                                    } else {
                                        RichText::new(&entry.symbol)
                                    };
                                    ui.label(sym_text);
                                    ui.label(&entry.broker);
                                    ui.monospace(&entry.from_date);
                                    ui.monospace(&entry.to_date);
                                    ui.monospace(format!("{}", entry.tick_count));
                                    ui.horizontal(|ui| {
                                        if ui.small_button("Load").clicked() {
                                            load_file = Some(entry.file_name.clone());
                                        }
                                        if ui
                                            .small_button(
                                                RichText::new("Delete")
                                                    .color(Color32::from_rgb(241, 116, 108)),
                                            )
                                            .clicked()
                                        {
                                            delete_file = Some(entry.file_name.clone());
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
            });

        self.show_data_manager = open;

        if clear_active {
            self.clear_active_chart();
        }
        if let Some(file_name) = load_file {
            match load_dataset_from_library(&file_name) {
                Ok(ds) => self.apply_dataset(ds, false, Some(file_name)),
                Err(e) => self.set_status(e, true),
            }
        }
        if let Some(file_name) = delete_file {
            if let Err(e) = delete_dataset_from_library(&file_name) {
                self.set_status(e, true);
            } else {
                self.catalog.retain(|e| e.file_name != file_name);
                self.drawings_by_dataset.remove(&file_name);
                if self.active_dataset_file.as_deref() == Some(file_name.as_str()) {
                    self.clear_active_chart();
                }
                self.session_dirty = true;
                self.set_status(format!("Deleted saved tick dataset: {}", file_name), false);
            }
        }
    }

    fn render_status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let col = if self.status_is_error {
                Color32::from_rgb(241, 116, 108)
            } else {
                Color32::from_rgb(170, 185, 205)
            };
            ui.colored_label(col, &self.status_message);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let trace_label = if !self.stack_trace.is_empty() {
                    RichText::new("Stack Trace (!)").color(Color32::from_rgb(241, 116, 108))
                } else {
                    RichText::new("Logs / Trace")
                };
                if ui.small_button(trace_label).clicked() {
                    self.show_trace_window = !self.show_trace_window;
                }

                if self.pull_in_progress {
                    if ui
                        .small_button(
                            RichText::new("Cancel").color(Color32::from_rgb(241, 116, 108)),
                        )
                        .clicked()
                    {
                        self.cancel_pull();
                    }

                    if self.pull_stage.is_scanning() {
                        draw_scanning_progress_bar(
                            ui,
                            210.0,
                            18.0,
                            &self.pull_status,
                            match self.pull_stage {
                                PullStage::Connecting => Color32::from_rgb(56, 189, 248),
                                PullStage::Authenticating => Color32::from_rgb(250, 204, 21),
                                PullStage::Downloading => Color32::from_rgb(38, 166, 154),
                            },
                        );
                    } else {
                        let bar = egui::ProgressBar::new(self.pull_progress)
                            .desired_width(210.0)
                            .show_percentage()
                            .text(&self.pull_status);
                        ui.add(bar);
                    }
                }
            });
        });
    }

    fn render_trace_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_trace_window;
        egui::Window::new("MT5 Pull Logs & Stack Trace")
            .open(&mut open)
            .default_size(Vec2::new(620.0, 320.0))
            .resizable(true)
            .show(ctx, |ui| {
                if !self.stack_trace.is_empty() {
                    ui.label(
                        RichText::new("Last Error Stack Trace:")
                            .strong()
                            .color(Color32::from_rgb(241, 116, 108)),
                    );
                    ScrollArea::vertical()
                        .id_salt("trace_scroll")
                        .max_height(130.0)
                        .show(ui, |ui| {
                            let mut trace_copy = self.stack_trace.clone();
                            ui.add(
                                egui::TextEdit::multiline(&mut trace_copy)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    ui.separator();
                }

                ui.label(RichText::new("Activity Log:").strong());
                ScrollArea::vertical()
                    .id_salt("log_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.monospace(line);
                        }
                    });
            });
        self.show_trace_window = open;
    }
}

fn draw_scanning_progress_bar(
    ui: &mut Ui,
    width: f32,
    height: f32,
    text: &str,
    accent: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(28, 33, 42));

    let t = ui.input(|i| i.time) as f32;
    let phase = (t * 1.4).sin() * 0.5 + 0.5;
    let seg_w = rect.width() * 0.30;
    let x = rect.min.x + phase * (rect.width() - seg_w);
    let scan_rect = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(seg_w, rect.height()));
    painter.rect_filled(
        scan_rect,
        4.0,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 165),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(11.5),
        Color32::WHITE,
    );
    ui.ctx().request_repaint();
}

impl eframe::App for SimulatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_pull_events();
        if self.pull_in_progress {
            ctx.request_repaint_after(Duration::from_millis(40));
        }

        if self.is_playing {
            let ticks_per_frame = SPEEDS[self.speed_idx].0;
            let interval = Duration::from_millis(50);
            if self.last_tick_time.elapsed() >= interval {
                self.last_tick_time = Instant::now();
                self.step_ticks(ticks_per_frame);
            }
            ctx.request_repaint_after(interval);
        }

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            self.render_top_toolbar(ui);
            ui.separator();
            self.render_replay_bar(ui);
        });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            self.render_status_bar(ui);
        });

        egui::TopBottomPanel::bottom("bottom_trades_panel")
            .resizable(true)
            .min_height(90.0)
            .default_height(175.0)
            .show(ctx, |ui| {
                self.render_bottom_panel(ui);
            });

        egui::SidePanel::right("right_sidebar")
            .resizable(true)
            .default_width(290.0)
            .show(ctx, |ui| {
                self.render_sidebar(ui);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_drawing_toolbar(ui);
            ui.separator();

            let chart_action = if let (Some(ds), Some(tick)) = (&self.dataset, self.current_tick()) {
                let safe_idx = self.current_tick_idx.min(ds.ticks.len().saturating_sub(1));
                let replay_ticks = if ds.ticks.is_empty() {
                    &[][..]
                } else {
                    &ds.ticks[..=safe_idx]
                };
                let out = show_chart(
                    ui,
                    &mut self.chart_state,
                    &self.cached_bars,
                    replay_ticks,
                    self.timeframe,
                    &ds.specs,
                    &self.account.positions,
                    &self.account.closed_trades,
                    &self.ind_settings,
                    self.lots_input,
                    self.account.balance,
                    tick.bid,
                    tick.ask,
                );
                Some((out, ds.specs.clone(), tick))
            } else {
                let empty_specs = crate::model::SymbolSpecs::sample_xauusd();
                show_chart(
                    ui,
                    &mut self.chart_state,
                    &[],
                    &[],
                    self.timeframe,
                    &empty_specs,
                    &[],
                    &[],
                    &self.ind_settings,
                    self.lots_input,
                    self.account.balance,
                    0.0,
                    0.0,
                );
                None
            };

            if let Some((out, specs, tick)) = chart_action {
                if let Some((id, new_sl, new_tp)) = out.sl_tp_modified {
                    if let Some(pos) = self.account.positions.iter_mut().find(|p| p.id == id) {
                        pos.sl = new_sl;
                        pos.tp = new_tp;
                        self.session_dirty = true;
                    }
                }
                if let Some(close_id) = out.close_position_id {
                    if let Some(side) = self
                        .account
                        .positions
                        .iter()
                        .find(|p| p.id == close_id)
                        .map(|p| p.side)
                    {
                        let exit_px = AccountState::exit_price_for(side, tick);
                        if let Some(pnl) = self.account.close_position(
                            close_id,
                            &specs,
                            exit_px,
                            tick.time_sec(),
                            CloseReason::Manual,
                        ) {
                            self.session_dirty = true;
                            self.set_status(
                                format!(
                                    "Closed position #{} ({:+.2} {})",
                                    close_id, pnl, specs.currency_profit
                                ),
                                false,
                            );
                        }
                    }
                }
                if out.rr_plan_changed {
                    self.sync_order_inputs_from_rr();
                }
                if out.drawings_changed {
                    self.session_dirty = true;
                }
            }
        });

        if self.show_data_manager {
            self.render_data_manager_window(ctx);
        }

        if self.show_indicators_window {
            self.render_indicators_window(ctx);
        }

        if self.show_wiki_window {
            self.render_wiki_window(ctx);
        }

        if self.show_trace_window {
            self.render_trace_window(ctx);
        }

        if self.session_dirty {
            self.persist_session();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_session();
    }
}

impl SimulatorApp {
    fn render_indicators_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_indicators_window;
        let mut open_wiki_for: Option<IndicatorKind> = None;
        let mut remove_id: Option<u64> = None;
        let mut add_kind: Option<IndicatorKind> = None;

        egui::Window::new("Indicators & Multi-Instance Stacking")
            .open(&mut open)
            .default_size(Vec2::new(500.0, 520.0))
            .resizable(true)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!(
                            "Active Stack ({})",
                            self.ind_settings.instances.len()
                        ));
                        if !self.ind_settings.instances.is_empty()
                            && ui.small_button("Clear All").clicked()
                        {
                            self.ind_settings.instances.clear();
                        }
                    });
                    ui.separator();

                    if self.ind_settings.instances.is_empty() {
                        ui.label(
                            RichText::new("No indicators added yet. Click any '+ Add' button below — you can add the same indicator multiple times with different settings (e.g. EMA 20, EMA 50, EMA 200).")
                                .small()
                                .color(Color32::from_rgb(155, 165, 180)),
                        );
                    } else {
                        for inst in &mut self.ind_settings.instances {
                            ui.group(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut inst.enabled, "");

                                    // Compact color picker button
                                    let mut rgba = egui::Color32::from_rgba_unmultiplied(
                                        inst.color[0],
                                        inst.color[1],
                                        inst.color[2],
                                        inst.color[3],
                                    );
                                    if ui.color_edit_button_srgba(&mut rgba).changed() {
                                        inst.color = [rgba.r(), rgba.g(), rgba.b(), rgba.a()];
                                    }

                                    ui.strong(inst.kind.short_label());

                                    if inst.uses_period() {
                                        ui.label("P:");
                                        ui.add(
                                            egui::DragValue::new(&mut inst.period)
                                                .range(2..=500),
                                        );
                                    }
                                    if inst.uses_mult() {
                                        ui.label("σ/×:");
                                        ui.add(
                                            egui::DragValue::new(&mut inst.mult)
                                                .range(0.2..=6.0)
                                                .speed(0.1)
                                                .max_decimals(1),
                                        );
                                    }
                                    if inst.kind == IndicatorKind::Vwap {
                                        ui.label("σ2:");
                                        ui.add(
                                            egui::DragValue::new(&mut inst.mult2)
                                                .range(0.5..=6.0)
                                                .speed(0.1)
                                                .max_decimals(1),
                                        );
                                    }
                                    if inst.kind == IndicatorKind::VarianceRatio {
                                        ui.label("Lag:");
                                        ui.add(egui::DragValue::new(&mut inst.lag).range(2..=16));
                                    }

                                    if ui.small_button("?").on_hover_text("Open Wiki").clicked() {
                                        open_wiki_for = Some(inst.kind);
                                    }
                                    if ui
                                        .small_button(
                                            RichText::new("×")
                                                .color(Color32::from_rgb(241, 116, 108)),
                                        )
                                        .on_hover_text("Remove instance")
                                        .clicked()
                                    {
                                        remove_id = Some(inst.id);
                                    }
                                });
                            });
                        }
                    }

                    ui.add_space(10.0);
                    ui.strong("+ Add Price Overlay");
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        for kind in [
                            IndicatorKind::Sma,
                            IndicatorKind::Ema,
                            IndicatorKind::Wma,
                            IndicatorKind::Vwma,
                            IndicatorKind::Vwap,
                            IndicatorKind::BollingerBands,
                            IndicatorKind::KeltnerChannels,
                            IndicatorKind::Lsma,
                            IndicatorKind::LinRegChannel,
                        ] {
                            if ui
                                .button(format!("+ {}", kind.short_label()))
                                .on_hover_text(kind.name())
                                .clicked()
                            {
                                add_kind = Some(kind);
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.strong("+ Add Oscillator Sub-Panel (up to 3 shown at once)");
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        for kind in IndicatorKind::ALL {
                            if !kind.is_oscillator() {
                                continue;
                            }
                            if ui
                                .button(format!("+ {}", kind.short_label()))
                                .on_hover_text(kind.name())
                                .clicked()
                            {
                                add_kind = Some(kind);
                            }
                        }
                    });
                });
            });

        if let Some(id) = remove_id {
            self.ind_settings.remove(id);
        }
        if let Some(k) = add_kind {
            self.ind_settings.add(k);
        }
        self.show_indicators_window = open;
        if let Some(k) = open_wiki_for {
            self.wiki_selected = k;
            self.show_wiki_window = true;
        }
    }

    fn render_wiki_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_wiki_window;

        egui::Window::new("Indicator Wiki & Entry Guide")
            .open(&mut open)
            .default_size(Vec2::new(760.0, 500.0))
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left column: searchable/grouped list of all indicators
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        ScrollArea::vertical()
                            .id_salt("wiki_list_scroll")
                            .max_height(450.0)
                            .show(ui, |ui| {
                                let mut last_cat = "";
                                for kind in IndicatorKind::ALL {
                                    let cat = kind.category();
                                    if cat != last_cat {
                                        last_cat = cat;
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(cat)
                                                .small()
                                                .strong()
                                                .color(Color32::from_rgb(130, 180, 255)),
                                        );
                                    }
                                    if ui
                                        .selectable_label(
                                            self.wiki_selected == kind,
                                            kind.short_label(),
                                        )
                                        .on_hover_text(kind.name())
                                        .clicked()
                                    {
                                        self.wiki_selected = kind;
                                    }
                                }
                            });
                    });

                    ui.separator();

                    // Right column: details, formula, entry diagram, proper usage
                    ui.vertical(|ui| {
                        ScrollArea::vertical()
                            .id_salt("wiki_detail_scroll")
                            .max_height(450.0)
                            .show(ui, |ui| {
                                let kind = self.wiki_selected;
                                let entry = wiki_for(kind);

                                ui.heading(kind.name());
                                ui.label(
                                    RichText::new(kind.category())
                                        .small()
                                        .color(Color32::from_rgb(150, 165, 190)),
                                );
                                ui.add_space(4.0);
                                ui.label(entry.summary);
                                ui.add_space(6.0);

                                ui.group(|ui| {
                                    ui.label(RichText::new("Formula:").strong());
                                    ui.monospace(entry.formula);
                                });

                                ui.add_space(6.0);
                                ui.label(RichText::new("Sample Entry Setup:").strong());
                                draw_wiki_diagram(ui, kind);

                                ui.add_space(6.0);
                                ui.label(RichText::new("How to Enter:").strong());
                                ui.label(entry.entry_guide);

                                ui.add_space(4.0);
                                ui.label(RichText::new("SL / TP Placement:").strong());
                                ui.label(entry.sl_tp_guide);

                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Common Pitfall:")
                                        .strong()
                                        .color(Color32::from_rgb(245, 180, 90)),
                                );
                                ui.label(entry.pitfall);
                            });
                    });
                });
            });

        self.show_wiki_window = open;
    }
}
