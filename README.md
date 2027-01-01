# mt5-simulator

A native **Rust desktop app** (`eframe` / `egui`) for **tick-by-tick MetaTrader 5 replay trading** with custom demo balance, real broker symbol specifications, effective per-symbol leverage/margin calculation, and MT5-style charting tools.

## Features

- **MT5 Terminal Scanner** — Automatically scans your Windows device (`%APPDATA%\MetaQuotes\Terminal\*\origin.txt`, `Program Files`, `Program Files (x86)`) for installed `terminal64.exe` / `terminal.exe`.
- **Silent Tick & Symbol Pulling** — Runs a hidden background MT5 bridge (attaching if already running, or launching hidden via Win32 `SW_HIDE` / `CREATE_NO_WINDOW` and shutting down cleanly afterward).
  - Load the full broker symbol list into a merged **searchable autocomplete dropdown**.
  - Pull pure **tick-by-tick data** (`copy_ticks_range`) by **From / To** dates (`YYYY-MM-DD`) — no timeframe needed during pull.
  - Sequential multi-stage lower-right progress bar:
    1. **Connecting** (scanning bar)
    2. **Authenticating & reading specs** (scanning bar)
    3. **Downloading ticks** (0–100% progress bar)
  - Full **Cancel** support and **Logs / Stack Trace** window on errors.
- **Persistent Local Storage & Sessions**
  - Pulled tick datasets are automatically saved to `%APPDATA%\mt5-simulator\data\`.
  - Manage saved datasets via **Tick Data (N)** (view Symbol, Broker/Source, From/To, Ticks, Load, Delete, Open Folder, Clear Active Chart).
  - Session state (`session.json`) restores automatically on startup: terminal, broker symbols, dates, timeframe, active dataset, exact replay tick, demo balance, open positions, and closed trade history.
- **Tick-by-Tick Replay Engine**
  - Aggregates ticks live into OHLC candles on `M1`, `M5`, `M15`, `M30`, `H1`, `H4`, or `D1`.
  - Play/Pause, `-1t`, `+1t`, `+25t`, speed selector (`1–500 t/f`), and timeline slider.
  - Executes **BUY at Ask** and **SELL at Bid**, evaluating SL/TP triggers and floating PnL on every tick.
- **Symbol Specs & Effective Leverage**
  - Pulls `digits`, `point`, `tick_size`, `tick_value`, `contract_size`, `spread_points`, `stops_level`, `swap_long`/`swap_short`, `volume_min`/`max`/`step`, and currencies.
  - Calculates **effective per-symbol leverage** and **Margin (1.0 lot)** using `mt5.order_calc_margin(...)` (e.g., `1:800` for `XAUUSD` on Deriv even when account leverage is `1:1000`).
  - Live **Used Margin**, **Free Margin**, and pre-trade **Margin (X.XX lot)** estimate.
- **Interactive Chart & Position Controls**
  - Drag the **right price axis** vertically to scale Y; drag the **bottom time axis** horizontally to scale visible bars; double-click an axis or click **Reset View** to reset.
  - Custom vector **MT5-style drawing toolbar**: Cursor, Crosshair, Vertical/Horizontal Lines, Trendline, Equidistant Channel, Fibonacci Retracement, Text Label, Shapes (`Rectangle`, `Triangle`, `Circle`), Long/Short TP/SL Risk-Reward box, Measure, Undo, Clear.
  - Hovering any position line shows a vertical-resize cursor; click the **`x`** button beside a position's PnL pill to close it immediately.
  - Dragging from a position's **Entry / SL / TP** line freezes the Y-axis and shows a **single live preview** (committed only on mouse release; dragging to the opposite side flips cleanly without leaving an orphaned SL/TP).

## Requirements

- **Windows** with **Rust** (`cargo`) installed.
- **Python** with the `MetaTrader5` package installed for live MT5 pulling:
  ```powershell
  pip install MetaTrader5
  ```
- You can also test offline using **Load Sample** or **Import** (JSON dataset).

## Running & Testing

```powershell
cargo run
cargo test
```

## Storage Locations

- **Session state:** `%APPDATA%\mt5-simulator\session.json`
- **Downloaded tick data:** `%APPDATA%\mt5-simulator\data\<SYMBOL>_<BROKER>_<FROM>_<TO>.json`

## Roadmap / Next Topics

- **Order flow** (footprint/delta, bid×ask volume, tick speed/imbalance, CVD)
- Pending orders (`Buy/Sell Limit`, `Buy/Sell Stop`), partial closes, and trailing stops
- Faster compact binary storage (e.g. SQLite / Parquet) for multi-month tick archives
