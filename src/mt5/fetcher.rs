use crate::model::{build_bars_from_ticks, Dataset, SymbolSpecs, Tick, Timeframe};
use chrono::{NaiveDate, TimeZone, Utc};
use serde::Deserialize;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullStage {
    Connecting,
    Authenticating,
    Downloading,
}

impl PullStage {
    /// True for indeterminate/scanning progress bar stages.
    pub fn is_scanning(self) -> bool {
        matches!(self, PullStage::Connecting | PullStage::Authenticating)
    }

    pub fn from_wire(s: &str) -> Self {
        match s {
            "connecting" => PullStage::Connecting,
            "authenticating" => PullStage::Authenticating,
            _ => PullStage::Downloading,
        }
    }
}

/// Streaming progress/log events emitted from background MT5 worker threads.
#[derive(Debug, Clone)]
pub enum PullEvent {
    Stage {
        stage: PullStage,
        progress: f32,
        status: String,
    },
    Log(String),
    DatasetReady(Dataset),
    SymbolsReady(Vec<String>),
    Cancelled,
    Error {
        message: String,
        trace: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event")]
enum BridgeEvent {
    #[serde(rename = "stage")]
    Stage {
        stage: String,
        pct: f32,
        msg: String,
    },
    #[serde(rename = "log")]
    Log { msg: String },
    #[serde(rename = "error")]
    Error { msg: String, trace: String },
    #[serde(rename = "symbols")]
    Symbols { symbols: Vec<String> },
    #[serde(rename = "done")]
    Done {
        specs: SymbolSpecs,
        ticks: Vec<Tick>,
        #[serde(default)]
        broker: String,
    },
}

/// Shared Python helper that attaches to an already-running MT5 terminal,
/// or launches `terminal64.exe` silently in the background (hidden via
/// `STARTF_USESHOWWINDOW = SW_HIDE` plus a Win32 window-hiding watcher thread
/// for that PID), and terminates it afterward only if we launched it.
const SILENT_MT5_HELPER: &str = r#"
import ctypes, os, subprocess, threading, time
from ctypes import wintypes

SW_HIDE = 0
STARTF_USESHOWWINDOW = 0x00000001
CREATE_NO_WINDOW = 0x08000000

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
TH32CS_SNAPPROCESS = 0x00000002

class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", wintypes.WCHAR * 260),
    ]

def _norm(p):
    return os.path.normcase(os.path.abspath(p))

def find_running_pids(exe_path):
    target = _norm(exe_path)
    target_name = os.path.basename(target)
    pids = []
    snap = kernel32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if snap == wintypes.HANDLE(-1).value:
        return pids
    try:
        pe = PROCESSENTRY32W()
        pe.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        if kernel32.Process32FirstW(snap, ctypes.byref(pe)):
            while True:
                if os.path.normcase(pe.szExeFile) == target_name:
                    h = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pe.th32ProcessID)
                    if h:
                        try:
                            buf = ctypes.create_unicode_buffer(1024)
                            sz = wintypes.DWORD(1024)
                            if kernel32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(sz)):
                                if _norm(buf.value) == target:
                                    pids.append(pe.th32ProcessID)
                        finally:
                            kernel32.CloseHandle(h)
                if not kernel32.Process32NextW(snap, ctypes.byref(pe)):
                    break
    finally:
        kernel32.CloseHandle(snap)
    return pids

EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

def hide_pid_windows(pid):
    def cb(hwnd, _):
        wpid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(wpid))
        if wpid.value == pid:
            user32.ShowWindow(hwnd, SW_HIDE)
        return True
    user32.EnumWindows(EnumWindowsProc(cb), 0)

class SilentMt5Session:
    def __init__(self, term_path, emit_fn):
        self.term_path = term_path
        self.emit = emit_fn
        self.proc = None
        self.stop_hide = threading.Event()
        self.hider = None

    def open(self, mt5):
        running = find_running_pids(self.term_path)
        if running:
            self.emit({"event": "log", "msg": f"MT5 already running (PID {running[0]}); attaching silently."})
            if mt5.initialize(path=self.term_path):
                return True
            self.emit({"event": "log", "msg": f"Attach to running MT5 returned {mt5.last_error()}."})
            return False

        self.emit({"event": "log", "msg": "MT5 not running; launching hidden in background..."})
        si = subprocess.STARTUPINFO()
        si.dwFlags |= STARTF_USESHOWWINDOW
        si.wShowWindow = SW_HIDE
        self.proc = subprocess.Popen(
            [self.term_path],
            startupinfo=si,
            creationflags=CREATE_NO_WINDOW,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        pid = self.proc.pid

        def _watch():
            while not self.stop_hide.is_set():
                hide_pid_windows(pid)
                time.sleep(0.05)

        self.hider = threading.Thread(target=_watch, daemon=True)
        self.hider.start()

        deadline = time.time() + 25.0
        attempt = 0
        while time.time() < deadline:
            attempt += 1
            hide_pid_windows(pid)
            if mt5.initialize(path=self.term_path):
                hide_pid_windows(pid)
                self.emit({"event": "log", "msg": f"Attached silently to hidden MT5 (PID {pid}) on attempt {attempt}."})
                return True
            if self.proc.poll() is not None:
                self.emit({"event": "log", "msg": f"Hidden MT5 exited early with code {self.proc.returncode}."})
                return False
            time.sleep(0.75)

        self.emit({"event": "log", "msg": f"Timed out waiting for hidden MT5 IPC: {mt5.last_error()}"})
        return False

    def close(self, mt5):
        try:
            mt5.shutdown()
        finally:
            self.stop_hide.set()
            if self.proc is not None and self.proc.poll() is None:
                self.emit({"event": "log", "msg": f"Closing background MT5 helper (PID {self.proc.pid})."})
                try:
                    self.proc.terminate()
                    self.proc.wait(timeout=5)
                except Exception:
                    try:
                        self.proc.kill()
                    except Exception:
                        pass
"#;

/// Fetches the complete list of symbols offered by the broker on the selected MT5 terminal.
pub fn fetch_broker_symbols(
    terminal_exe: &Path,
    tx: &Sender<PullEvent>,
    cancel: Arc<AtomicBool>,
) {
    let _ = tx.send(PullEvent::Stage {
        stage: PullStage::Connecting,
        progress: 0.0,
        status: "1/3 Connecting to MT5...".to_string(),
    });
    let _ = tx.send(PullEvent::Log(format!(
        "[symbols] Starting silent Python MT5 bridge for {}",
        terminal_exe.display()
    )));

    let script = format!(
        r#"
import json, sys, traceback

def emit(obj):
    print(json.dumps(obj), flush=True)

{helper}

def main():
    term_path = sys.argv[1]
    emit({{"event": "stage", "stage": "connecting", "pct": 0.0, "msg": "1/3 Connecting to MT5..."}})
    import MetaTrader5 as mt5

    session = SilentMt5Session(term_path, emit)
    if not session.open(mt5):
        emit({{"event": "error", "msg": f"mt5.initialize failed: {{mt5.last_error()}}", "trace": f"path={{term_path}}\nlast_error={{mt5.last_error()}}"}})
        session.close(mt5)
        return

    try:
        emit({{"event": "stage", "stage": "authenticating", "pct": 0.0, "msg": "2/3 Authenticating account..."}})
        acct = mt5.account_info()
        if acct is None:
            emit({{"event": "log", "msg": f"account_info returned None: {{mt5.last_error()}}"}})
        else:
            emit({{"event": "log", "msg": f"Account login={{acct.login}} server={{acct.server}} leverage=1:{{acct.leverage}}"}})

        emit({{"event": "stage", "stage": "downloading", "pct": 0.3, "msg": "3/3 Loading broker symbols..."}})
        syms = mt5.symbols_get()
        if syms is None:
            emit({{"event": "error", "msg": f"symbols_get returned None: {{mt5.last_error()}}", "trace": traceback.format_exc()}})
            return
        names = sorted({{s.name for s in syms if getattr(s, "name", None)}})
        emit({{"event": "stage", "stage": "downloading", "pct": 1.0, "msg": f"Loaded {{len(names)}} symbols"}})
        emit({{"event": "log", "msg": f"Retrieved {{len(names)}} broker symbols."}})
        emit({{"event": "symbols", "symbols": names}})
    finally:
        session.close(mt5)

if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        emit({{"event": "error", "msg": str(exc), "trace": traceback.format_exc()}})
"#,
        helper = SILENT_MT5_HELPER
    );

    run_streaming_bridge(
        &script,
        &[terminal_exe.to_string_lossy().as_ref()],
        Timeframe::M1,
        terminal_exe,
        tx,
        cancel,
    );
}

/// Streams pure tick-by-tick data (no timeframe parameter) and full symbol specs
/// (including account leverage) for `[start_date, end_date]` from MT5.
pub fn pull_ticks_from_mt5_range(
    terminal_exe: &Path,
    symbol: &str,
    chart_timeframe: Timeframe,
    start_date: &str,
    end_date: &str,
    tx: &Sender<PullEvent>,
    cancel: Arc<AtomicBool>,
) {
    let dt_from = match NaiveDate::parse_from_str(start_date.trim(), "%Y-%m-%d") {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(PullEvent::Error {
                message: format!("Invalid From date '{}' (use YYYY-MM-DD)", start_date),
                trace: format!("Chrono parse error: {}\nInput: {}", e, start_date),
            });
            return;
        }
    };
    let dt_to = match NaiveDate::parse_from_str(end_date.trim(), "%Y-%m-%d") {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(PullEvent::Error {
                message: format!("Invalid To date '{}' (use YYYY-MM-DD)", end_date),
                trace: format!("Chrono parse error: {}\nInput: {}", e, end_date),
            });
            return;
        }
    };
    if dt_to < dt_from {
        let _ = tx.send(PullEvent::Error {
            message: "'To' date must be on or after 'From' date.".to_string(),
            trace: format!("from={} > to={}", dt_from, dt_to),
        });
        return;
    }

    let _ = tx.send(PullEvent::Stage {
        stage: PullStage::Connecting,
        progress: 0.0,
        status: "1/3 Connecting to MT5...".to_string(),
    });
    let _ = tx.send(PullEvent::Log(format!(
        "[ticks] terminal={} symbol={} from={} to={}",
        terminal_exe.display(),
        symbol,
        dt_from,
        dt_to
    )));

    let script = format!(
        r#"
import json, sys, traceback
from datetime import datetime, timedelta, timezone

def emit(obj):
    print(json.dumps(obj), flush=True)

{helper}

def main():
    term_path = sys.argv[1]
    symbol = sys.argv[2]
    y1, m1, d1 = map(int, sys.argv[3].split('-'))
    y2, m2, d2 = map(int, sys.argv[4].split('-'))

    emit({{"event": "stage", "stage": "connecting", "pct": 0.0, "msg": "1/3 Connecting to MT5..."}})
    import MetaTrader5 as mt5

    session = SilentMt5Session(term_path, emit)
    if not session.open(mt5):
        emit({{"event": "error", "msg": f"mt5.initialize failed: {{mt5.last_error()}}", "trace": f"path={{term_path}}\nlast_error={{mt5.last_error()}}"}})
        session.close(mt5)
        return

    try:
        emit({{"event": "stage", "stage": "authenticating", "pct": 0.0, "msg": "2/3 Authenticating & reading specs..."}})
        acct = mt5.account_info()
        leverage = int(acct.leverage) if acct is not None else 0
        broker = ""
        if acct is not None:
            broker = getattr(acct, "server", "") or getattr(acct, "company", "") or ""
            emit({{"event": "log", "msg": f"Account login={{acct.login}} server={{broker}} leverage=1:{{leverage}}"}})

        if not mt5.symbol_select(symbol, True):
            emit({{"event": "error", "msg": f"Symbol '{{symbol}}' could not be selected: {{mt5.last_error()}}", "trace": f"symbol_select({{symbol}}) failed: {{mt5.last_error()}}"}})
            return

        info = mt5.symbol_info(symbol)
        if info is None:
            emit({{"event": "error", "msg": f"symbol_info('{{symbol}}') returned None", "trace": f"last_error={{mt5.last_error()}}"}})
            return

        margin_per_lot = 0.0
        symbol_leverage = 0.0
        try:
            ref_price = float(info.ask) if float(info.ask) > 0 else float(info.bid)
            if ref_price <= 0:
                tick_now = mt5.symbol_info_tick(symbol)
                if tick_now is not None:
                    ref_price = float(tick_now.ask) if float(tick_now.ask) > 0 else float(tick_now.bid)
            if ref_price > 0 and float(info.trade_contract_size) > 0:
                calc_m = mt5.order_calc_margin(mt5.ORDER_TYPE_BUY, symbol, 1.0, ref_price)
                if calc_m is not None and float(calc_m) > 0:
                    margin_per_lot = float(calc_m)
                    notional = float(info.trade_contract_size) * ref_price
                    symbol_leverage = round(notional / margin_per_lot, 2)
                    emit({{"event": "log", "msg": f"order_calc_margin(1 lot @ {{ref_price}}) = {{margin_per_lot:.2f}} -> effective symbol leverage = 1:{{symbol_leverage:.0f}}"}})
                else:
                    emit({{"event": "log", "msg": f"order_calc_margin returned {{calc_m}}: {{mt5.last_error()}}"}})
        except Exception as m_exc:
            emit({{"event": "log", "msg": f"order_calc_margin error: {{m_exc}}"}})

        specs = {{
            "symbol": info.name,
            "description": info.description or info.name,
            "digits": int(info.digits),
            "point": float(info.point),
            "tick_size": float(info.trade_tick_size),
            "tick_value": float(info.trade_tick_value),
            "contract_size": float(info.trade_contract_size),
            "volume_min": float(info.volume_min),
            "volume_max": float(info.volume_max),
            "volume_step": float(info.volume_step),
            "spread_points": int(info.spread),
            "currency_profit": info.currency_profit or "USD",
            "currency_base": getattr(info, "currency_base", "") or "",
            "currency_margin": getattr(info, "currency_margin", "") or "",
            "leverage": leverage,
            "symbol_leverage": symbol_leverage,
            "margin_per_lot": margin_per_lot,
            "margin_initial": float(getattr(info, "margin_initial", 0.0) or 0.0),
            "margin_maintenance": float(getattr(info, "margin_maintenance", 0.0) or 0.0),
            "swap_long": float(getattr(info, "swap_long", 0.0) or 0.0),
            "swap_short": float(getattr(info, "swap_short", 0.0) or 0.0),
            "stops_level": int(getattr(info, "trade_stops_level", 0) or 0),
        }}
        emit({{"event": "log", "msg": f"Specs loaded: digits={{specs['digits']}} contract={{specs['contract_size']}} acct_lev=1:{{leverage}} sym_lev=1:{{symbol_leverage:.0f}}"}})

        start_dt = datetime(y1, m1, d1, 0, 0, 0, tzinfo=timezone.utc)
        end_dt = datetime(y2, m2, d2, 23, 59, 59, tzinfo=timezone.utc)
        total_secs = max(1.0, (end_dt - start_dt).total_seconds())
        window = timedelta(hours=12)

        collected = []
        cursor = start_dt
        last_msc = 0

        while cursor < end_dt:
            chunk_end = min(cursor + window, end_dt)
            pct = min(0.99, (cursor - start_dt).total_seconds() / total_secs)
            emit({{
                "event": "stage",
                "stage": "downloading",
                "pct": round(pct, 3),
                "msg": f"3/3 Downloading {{cursor.strftime('%Y-%m-%d %H:%M')}} ({{len(collected)}} ticks)"
            }})

            raw = mt5.copy_ticks_range(symbol, cursor, chunk_end, mt5.COPY_TICKS_ALL)
            if raw is not None and len(raw) > 0:
                has_real_vol = "volume_real" in raw.dtype.names
                for r in raw:
                    msc = int(r["time_msc"])
                    if msc < last_msc:
                        continue
                    last_msc = msc
                    bid = float(r["bid"])
                    ask = float(r["ask"])
                    if bid <= 0 and ask <= 0:
                        continue
                    if bid <= 0:
                        bid = ask
                    if ask <= 0:
                        ask = bid
                    vol = float(r["volume_real"]) if has_real_vol and r["volume_real"] > 0 else float(r["volume"])
                    collected.append({{"time_msc": msc, "bid": bid, "ask": ask, "volume": vol}})

            cursor = chunk_end

        if len(collected) == 0:
            emit({{"event": "error", "msg": f"No ticks returned for {{symbol}} from {{sys.argv[3]}} to {{sys.argv[4]}}", "trace": f"copy_ticks_range({{symbol}}, {{start_dt}}, {{end_dt}}) returned 0 ticks; last_error={{mt5.last_error()}}"}})
            return

        emit({{"event": "stage", "stage": "downloading", "pct": 1.0, "msg": f"3/3 Done ({{len(collected)}} ticks)"}})
        emit({{"event": "done", "specs": specs, "ticks": collected, "broker": broker}})
    finally:
        session.close(mt5)

if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        emit({{"event": "error", "msg": str(exc), "trace": traceback.format_exc()}})
"#,
        helper = SILENT_MT5_HELPER
    );

    let args = [
        terminal_exe.to_string_lossy().into_owned(),
        symbol.trim().to_string(),
        dt_from.format("%Y-%m-%d").to_string(),
        dt_to.format("%Y-%m-%d").to_string(),
    ];
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_streaming_bridge(&script, &arg_refs, chart_timeframe, terminal_exe, tx, cancel);
}

fn run_streaming_bridge(
    script: &str,
    args: &[&str],
    timeframe: Timeframe,
    terminal_exe: &Path,
    tx: &Sender<PullEvent>,
    cancel: Arc<AtomicBool>,
) {
    let mut cmd = Command::new("python");
    cmd.arg("-u")
        .arg("-c")
        .arg(script)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(PullEvent::Error {
                message: "Failed to spawn Python bridge".to_string(),
                trace: format!("Command::spawn('python') failed: {}", e),
            });
            return;
        }
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // Drain stderr concurrently so it can never block the pipe
    let stderr_tx = tx.clone();
    let stderr_handle = thread::spawn(move || {
        let mut collected = String::new();
        if let Some(err) = stderr {
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                if !collected.is_empty() {
                    collected.push('\n');
                }
                collected.push_str(&line);
                let _ = stderr_tx.send(PullEvent::Log(format!("[stderr] {}", line)));
            }
        }
        collected
    });

    let mut saw_terminal_event = false;
    let mut was_cancelled = false;

    if let Some(out) = stdout {
        let reader = BufReader::new(out);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                was_cancelled = true;
                let _ = child.kill();
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            match serde_json::from_str::<BridgeEvent>(trimmed) {
                Ok(BridgeEvent::Stage { stage, pct, msg }) => {
                    let _ = tx.send(PullEvent::Stage {
                        stage: PullStage::from_wire(&stage),
                        progress: pct.clamp(0.0, 1.0),
                        status: msg,
                    });
                }
                Ok(BridgeEvent::Log { msg }) => {
                    let _ = tx.send(PullEvent::Log(msg));
                }
                Ok(BridgeEvent::Symbols { symbols }) => {
                    saw_terminal_event = true;
                    let _ = tx.send(PullEvent::SymbolsReady(symbols));
                }
                Ok(BridgeEvent::Done {
                    specs,
                    ticks,
                    broker,
                }) => {
                    saw_terminal_event = true;
                    let bars = build_bars_from_ticks(&ticks, timeframe, specs.point);
                    let ds = Dataset {
                        specs,
                        timeframe,
                        ticks,
                        bars,
                        source: format!("MT5 Ticks: {}", terminal_exe.display()),
                        broker,
                    };
                    let _ = tx.send(PullEvent::DatasetReady(ds));
                }
                Ok(BridgeEvent::Error { msg, trace }) => {
                    saw_terminal_event = true;
                    let _ = tx.send(PullEvent::Error {
                        message: msg,
                        trace,
                    });
                }
                Err(_) => {
                    let _ = tx.send(PullEvent::Log(format!("[stdout] {}", trimmed)));
                }
            }
        }
    }

    if cancel.load(Ordering::Relaxed) && !saw_terminal_event {
        was_cancelled = true;
        let _ = child.kill();
    }

    let status = child.wait();
    let stderr_text = stderr_handle.join().unwrap_or_default();

    if was_cancelled {
        let _ = tx.send(PullEvent::Cancelled);
        return;
    }

    if !saw_terminal_event {
        let exit_desc = status
            .map(|s| format!("exit code {}", s))
            .unwrap_or_else(|e| format!("wait error: {}", e));
        let trace = if stderr_text.is_empty() {
            format!("Python bridge ended with {} without sending data.", exit_desc)
        } else {
            format!("Python bridge ended with {}.\n\n{}", exit_desc, stderr_text)
        };
        let _ = tx.send(PullEvent::Error {
            message: format!("MT5 bridge failed ({})", exit_desc),
            trace,
        });
    }
}

pub fn save_dataset_json(dataset: &Dataset, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(dataset)
        .map_err(|e| format!("Failed to serialize dataset: {}", e))?;
    fs::write(path, json).map_err(|e| format!("Failed to write file: {}", e))
}

pub fn load_dataset_json(path: &Path) -> Result<Dataset, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;
    let mut ds: Dataset =
        serde_json::from_str(&content).map_err(|e| format!("Invalid dataset JSON: {}", e))?;
    ds.ensure_ticks();
    Ok(ds)
}

/// Generates realistic deterministic XAUUSD tick-by-tick sample data starting from `start_date`.
pub fn generate_sample_ticks_dataset(
    symbol: &str,
    timeframe: Timeframe,
    start_date: &str,
    tick_count: usize,
) -> Dataset {
    let base_date = NaiveDate::parse_from_str(start_date.trim(), "%Y-%m-%d")
        .unwrap_or_else(|_| NaiveDate::from_ymd_opt(2025, 1, 2).unwrap());
    let mut ts_msc = Utc
        .from_utc_datetime(&base_date.and_hms_opt(0, 0, 0).unwrap())
        .timestamp_millis();

    let mut specs = SymbolSpecs::sample_xauusd();
    if !symbol.trim().is_empty() {
        specs.symbol = symbol.trim().to_uppercase();
        specs.description = format!("{} (Generated Sample Ticks)", specs.symbol);
    }

    let mut bid = 2642.50_f64;
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut ticks = Vec::with_capacity(tick_count);
    let avg_step_ms = ((timeframe.seconds() * 1000) / 30).max(500);

    for i in 0..tick_count {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let r1 = ((seed & 0xFFFF) as f64) / 65535.0;

        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let r2 = ((seed & 0xFFFF) as f64) / 65535.0;

        let wave = ((i as f64) * 0.015).sin() * 0.14 + ((i as f64) * 0.004).cos() * 0.09;
        let delta = (r1 - 0.495) * 1.15 + wave;
        bid = (bid + delta).max(1800.0);
        let spread = 0.15 + r2 * 0.15;
        let rounded_bid = (bid * 100.0).round() / 100.0;
        let rounded_ask = ((bid + spread) * 100.0).round() / 100.0;

        ticks.push(Tick {
            time_msc: ts_msc,
            bid: rounded_bid,
            ask: rounded_ask,
            volume: 1.0 + ((seed % 5) as f64),
        });

        ts_msc += avg_step_ms + ((seed % 400) as i64);
    }

    let bars = build_bars_from_ticks(&ticks, timeframe, specs.point);
    Dataset {
        specs,
        timeframe,
        ticks,
        bars,
        source: "Built-in Sample Ticks (offline preview)".to_string(),
        broker: "Built-in Sample".to_string(),
    }
}
