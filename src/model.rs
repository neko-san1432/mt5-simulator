use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timeframe {
    M1,
    M5,
    M15,
    M30,
    H1,
    H4,
    D1,
}

impl Timeframe {
    pub const ALL: [Timeframe; 7] = [
        Timeframe::M1,
        Timeframe::M5,
        Timeframe::M15,
        Timeframe::M30,
        Timeframe::H1,
        Timeframe::H4,
        Timeframe::D1,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Timeframe::M1 => "M1",
            Timeframe::M5 => "M5",
            Timeframe::M15 => "M15",
            Timeframe::M30 => "M30",
            Timeframe::H1 => "H1",
            Timeframe::H4 => "H4",
            Timeframe::D1 => "D1",
        }
    }

    pub fn seconds(self) -> i64 {
        match self {
            Timeframe::M1 => 60,
            Timeframe::M5 => 300,
            Timeframe::M15 => 900,
            Timeframe::M30 => 1800,
            Timeframe::H1 => 3600,
            Timeframe::H4 => 14400,
            Timeframe::D1 => 86400,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolSpecs {
    pub symbol: String,
    pub description: String,
    pub digits: u32,
    pub point: f64,
    pub tick_size: f64,
    pub tick_value: f64,
    pub contract_size: f64,
    pub volume_min: f64,
    pub volume_max: f64,
    pub volume_step: f64,
    pub spread_points: i32,
    pub currency_profit: String,
    #[serde(default)]
    pub currency_base: String,
    #[serde(default)]
    pub currency_margin: String,
    #[serde(default)]
    pub leverage: u32,
    #[serde(default)]
    pub symbol_leverage: f64,
    #[serde(default)]
    pub margin_per_lot: f64,
    #[serde(default)]
    pub margin_initial: f64,
    #[serde(default)]
    pub margin_maintenance: f64,
    #[serde(default)]
    pub swap_long: f64,
    #[serde(default)]
    pub swap_short: f64,
    #[serde(default)]
    pub stops_level: i32,
}

impl SymbolSpecs {
    pub fn sample_xauusd() -> Self {
        Self {
            symbol: "XAUUSD".to_string(),
            description: "Gold vs US Dollar (Sample)".to_string(),
            digits: 2,
            point: 0.01,
            tick_size: 0.01,
            tick_value: 1.0,
            contract_size: 100.0,
            volume_min: 0.01,
            volume_max: 100.0,
            volume_step: 0.01,
            spread_points: 20,
            currency_profit: "USD".to_string(),
            currency_base: "XAU".to_string(),
            currency_margin: "USD".to_string(),
            leverage: 500,
            symbol_leverage: 100.0,
            margin_per_lot: 2642.50,
            margin_initial: 0.0,
            margin_maintenance: 0.0,
            swap_long: -24.5,
            swap_short: 8.2,
            stops_level: 0,
        }
    }

    pub fn pnl(&self, side: OrderSide, lots: f64, entry: f64, exit: f64) -> f64 {
        let diff = match side {
            OrderSide::Buy => exit - entry,
            OrderSide::Sell => entry - exit,
        };
        if self.tick_size > 0.0 && self.tick_value > 0.0 {
            (diff / self.tick_size) * self.tick_value * lots
        } else {
            diff * self.contract_size * lots
        }
    }

    pub fn format_price(&self, price: f64) -> String {
        format!("{:.*}", self.digits as usize, price)
    }

    pub fn effective_leverage(&self) -> f64 {
        if self.symbol_leverage > 0.0 {
            self.symbol_leverage
        } else if self.leverage > 0 {
            self.leverage as f64
        } else {
            1.0
        }
    }

    pub fn margin_for(&self, lots: f64, price: f64) -> f64 {
        let lev = self.effective_leverage();
        if self.contract_size > 0.0 && price > 0.0 && lev > 0.0 {
            (lots * self.contract_size * price) / lev
        } else if self.margin_per_lot > 0.0 {
            lots * self.margin_per_lot
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Tick {
    /// Unix timestamp in milliseconds
    pub time_msc: i64,
    pub bid: f64,
    pub ask: f64,
    pub volume: f64,
}

impl Tick {
    pub fn time_sec(self) -> i64 {
        self.time_msc.div_euclid(1000)
    }

    pub fn spread_points(self, point: f64) -> i32 {
        if point <= 0.0 {
            0
        } else {
            ((self.ask - self.bid) / point).round() as i32
        }
    }

    pub fn format_time_msc(self) -> String {
        DateTime::<Utc>::from_timestamp_millis(self.time_msc)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S%.3f").to_string())
            .unwrap_or_else(|| self.time_msc.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bar {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub tick_volume: u64,
    pub spread: i32,
    #[serde(default)]
    pub buy_ticks: u64,
    #[serde(default)]
    pub sell_ticks: u64,
    /// Per-bar tick delta (`buy_ticks - sell_ticks`)
    #[serde(default)]
    pub delta: i64,
    /// Cumulative tick delta through the close of this bar
    #[serde(default)]
    pub cvd: i64,
}

impl Bar {
    pub fn format_time(&self) -> String {
        DateTime::<Utc>::from_timestamp(self.time, 0)
            .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| self.time.to_string())
    }

    pub fn format_short_time(&self) -> String {
        DateTime::<Utc>::from_timestamp(self.time, 0)
            .map(|dt| dt.format("%m-%d %H:%M").to_string())
            .unwrap_or_else(|| self.time.to_string())
    }
}

/// Classifies a tick using the standard tick rule on bid price.
/// Returns `+1` (buy aggressor proxy) or `-1` (sell aggressor proxy).
pub fn classify_tick_dir(price: f64, prev_price: Option<f64>, last_dir: i64) -> i64 {
    match prev_price {
        Some(prev) if price > prev => 1,
        Some(prev) if price < prev => -1,
        _ => {
            if last_dir == 0 {
                1
            } else {
                last_dir
            }
        }
    }
}

/// Appends a single tick into `bars` using the tick rule to track delta & CVD.
pub fn push_tick_to_bars(
    bars: &mut Vec<Bar>,
    tick: Tick,
    tf_sec: i64,
    point: f64,
    prev_price: &mut Option<f64>,
    last_dir: &mut i64,
    cvd: &mut i64,
) {
    let price = tick.bid;
    let dir = classify_tick_dir(price, *prev_price, *last_dir);
    *prev_price = Some(price);
    *last_dir = dir;
    *cvd += dir;

    let buy_inc = if dir > 0 { 1 } else { 0 };
    let sell_inc = if dir < 0 { 1 } else { 0 };
    let bucket = tick.time_sec().div_euclid(tf_sec) * tf_sec;
    let spr = tick.spread_points(point);

    if let Some(last) = bars.last_mut().filter(|b| b.time == bucket) {
        if price > last.high {
            last.high = price;
        }
        if price < last.low {
            last.low = price;
        }
        last.close = price;
        last.tick_volume += 1;
        last.spread = spr;
        last.buy_ticks += buy_inc;
        last.sell_ticks += sell_inc;
        last.delta += dir;
        last.cvd = *cvd;
    } else {
        bars.push(Bar {
            time: bucket,
            open: price,
            high: price,
            low: price,
            close: price,
            tick_volume: 1,
            spread: spr,
            buy_ticks: buy_inc,
            sell_ticks: sell_inc,
            delta: dir,
            cvd: *cvd,
        });
    }
}

/// Aggregates a slice of ticks (up to the current replay tick) into OHLC bars on `timeframe`.
pub fn build_bars_from_ticks(ticks: &[Tick], timeframe: Timeframe, point: f64) -> Vec<Bar> {
    let tf_sec = timeframe.seconds();
    let mut bars: Vec<Bar> = Vec::new();
    let mut prev_price = None;
    let mut last_dir = 1_i64;
    let mut cvd = 0_i64;
    for &t in ticks {
        push_tick_to_bars(&mut bars, t, tf_sec, point, &mut prev_price, &mut last_dir, &mut cvd);
    }
    bars
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dataset {
    pub specs: SymbolSpecs,
    pub timeframe: Timeframe,
    #[serde(default)]
    pub ticks: Vec<Tick>,
    #[serde(default)]
    pub bars: Vec<Bar>,
    pub source: String,
    #[serde(default)]
    pub broker: String,
}

impl Dataset {
    /// Ensures `ticks` is populated; if loaded from an older bar-only JSON, expands each bar into 4 OHLC ticks.
    pub fn ensure_ticks(&mut self) {
        if !self.ticks.is_empty() {
            return;
        }
        let half_spr = (self.specs.spread_points.max(0) as f64 * self.specs.point) * 0.5;
        let step_ms = (self.timeframe.seconds() * 1000 / 4).max(250);
        for b in &self.bars {
            let base = b.time * 1000;
            let prices = [b.open, b.high, b.low, b.close];
            for (i, p) in prices.into_iter().enumerate() {
                self.ticks.push(Tick {
                    time_msc: base + (i as i64) * step_ms,
                    bid: p - half_spr,
                    ask: p + half_spr,
                    volume: (b.tick_volume as f64 / 4.0).max(1.0),
                });
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderSide {
    Buy,
    Sell,
}

impl OrderSide {
    pub fn label(self) -> &'static str {
        match self {
            OrderSide::Buy => "BUY",
            OrderSide::Sell => "SELL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub id: u64,
    pub side: OrderSide,
    pub lots: f64,
    pub entry_price: f64,
    pub sl: Option<f64>,
    pub tp: Option<f64>,
    pub open_time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloseReason {
    Manual,
    StopLoss,
    TakeProfit,
}

impl CloseReason {
    pub fn label(self) -> &'static str {
        match self {
            CloseReason::Manual => "Manual",
            CloseReason::StopLoss => "SL",
            CloseReason::TakeProfit => "TP",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosedTrade {
    pub id: u64,
    pub side: OrderSide,
    pub lots: f64,
    pub entry_price: f64,
    pub exit_price: f64,
    pub sl: Option<f64>,
    pub tp: Option<f64>,
    pub open_time: i64,
    pub close_time: i64,
    pub pnl: f64,
    pub reason: CloseReason,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountState {
    pub initial_balance: f64,
    pub balance: f64,
    pub positions: Vec<Position>,
    pub closed_trades: Vec<ClosedTrade>,
    next_id: u64,
}

impl AccountState {
    pub fn new(initial_balance: f64) -> Self {
        Self {
            initial_balance,
            balance: initial_balance,
            positions: Vec::new(),
            closed_trades: Vec::new(),
            next_id: 1,
        }
    }

    pub fn reset(&mut self, initial_balance: f64) {
        self.initial_balance = initial_balance;
        self.balance = initial_balance;
        self.positions.clear();
        self.closed_trades.clear();
        self.next_id = 1;
    }

    pub fn exit_price_for(side: OrderSide, tick: Tick) -> f64 {
        match side {
            OrderSide::Buy => tick.bid,
            OrderSide::Sell => tick.ask,
        }
    }

    pub fn floating_pnl(&self, specs: &SymbolSpecs, tick: Tick) -> f64 {
        self.positions
            .iter()
            .map(|p| {
                let exit = Self::exit_price_for(p.side, tick);
                specs.pnl(p.side, p.lots, p.entry_price, exit)
            })
            .sum()
    }

    pub fn equity(&self, specs: &SymbolSpecs, tick: Tick) -> f64 {
        self.balance + self.floating_pnl(specs, tick)
    }

    pub fn used_margin(&self, specs: &SymbolSpecs) -> f64 {
        self.positions
            .iter()
            .map(|p| specs.margin_for(p.lots, p.entry_price))
            .sum()
    }

    pub fn free_margin(&self, specs: &SymbolSpecs, tick: Tick) -> f64 {
        self.equity(specs, tick) - self.used_margin(specs)
    }

    pub fn realized_pnl(&self) -> f64 {
        self.closed_trades.iter().map(|t| t.pnl).sum()
    }

    pub fn win_rate(&self) -> Option<f64> {
        if self.closed_trades.is_empty() {
            return None;
        }
        let wins = self.closed_trades.iter().filter(|t| t.pnl > 0.0).count();
        Some((wins as f64 / self.closed_trades.len() as f64) * 100.0)
    }

    pub fn open_position(
        &mut self,
        side: OrderSide,
        lots: f64,
        entry_price: f64,
        sl: Option<f64>,
        tp: Option<f64>,
        open_time: i64,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.positions.push(Position {
            id,
            side,
            lots,
            entry_price,
            sl,
            tp,
            open_time,
        });
        id
    }

    pub fn close_position(
        &mut self,
        id: u64,
        specs: &SymbolSpecs,
        exit_price: f64,
        close_time: i64,
        reason: CloseReason,
    ) -> Option<f64> {
        let idx = self.positions.iter().position(|p| p.id == id)?;
        let pos = self.positions.remove(idx);
        let pnl = specs.pnl(pos.side, pos.lots, pos.entry_price, exit_price);
        self.balance += pnl;
        self.closed_trades.push(ClosedTrade {
            id: pos.id,
            side: pos.side,
            lots: pos.lots,
            entry_price: pos.entry_price,
            exit_price,
            sl: pos.sl,
            tp: pos.tp,
            open_time: pos.open_time,
            close_time,
            pnl,
            reason,
        });
        Some(pnl)
    }

    pub fn close_all(&mut self, specs: &SymbolSpecs, tick: Tick) {
        let list: Vec<(u64, OrderSide)> =
            self.positions.iter().map(|p| (p.id, p.side)).collect();
        for (id, side) in list {
            let exit = Self::exit_price_for(side, tick);
            self.close_position(id, specs, exit, tick.time_sec(), CloseReason::Manual);
        }
    }

    /// Evaluates SL/TP triggers on a single live tick.
    pub fn process_tick_sl_tp(
        &mut self,
        specs: &SymbolSpecs,
        tick: Tick,
    ) -> Vec<(u64, CloseReason, f64)> {
        let mut to_close = Vec::new();
        for pos in &self.positions {
            let exit_price = Self::exit_price_for(pos.side, tick);
            let hit = match pos.side {
                OrderSide::Buy => {
                    if pos.sl.is_some_and(|sl| exit_price <= sl) {
                        Some((CloseReason::StopLoss, exit_price))
                    } else if pos.tp.is_some_and(|tp| exit_price >= tp) {
                        Some((CloseReason::TakeProfit, exit_price))
                    } else {
                        None
                    }
                }
                OrderSide::Sell => {
                    if pos.sl.is_some_and(|sl| exit_price >= sl) {
                        Some((CloseReason::StopLoss, exit_price))
                    } else if pos.tp.is_some_and(|tp| exit_price <= tp) {
                        Some((CloseReason::TakeProfit, exit_price))
                    } else {
                        None
                    }
                }
            };
            if let Some((reason, px)) = hit {
                to_close.push((pos.id, reason, px));
            }
        }

        let mut closed = Vec::new();
        for (id, reason, exit_price) in to_close {
            if let Some(pnl) =
                self.close_position(id, specs, exit_price, tick.time_sec(), reason)
            {
                closed.push((id, reason, pnl));
            }
        }
        closed
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RrPlan {
    pub side: OrderSide,
    pub start_time: i64,
    pub end_time: i64,
    pub entry: f64,
    pub sl: f64,
    pub tp: f64,
}

impl RrPlan {
    pub fn risk_reward(&self) -> Option<f64> {
        let risk = (self.entry - self.sl).abs();
        let reward = (self.tp - self.entry).abs();
        if risk <= f64::EPSILON {
            None
        } else {
            Some(reward / risk)
        }
    }

    pub fn risk_amount(&self, specs: &SymbolSpecs, lots: f64) -> f64 {
        specs.pnl(self.side, lots, self.entry, self.sl).abs()
    }

    pub fn reward_amount(&self, specs: &SymbolSpecs, lots: f64) -> f64 {
        specs.pnl(self.side, lots, self.entry, self.tp).abs()
    }
}
