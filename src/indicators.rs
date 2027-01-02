use crate::model::{Bar, Timeframe};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndicatorKind {
    // 1. Central Tendency & Mean Reversion
    Sma,
    Ema,
    Wma,
    Vwma,
    Vwap,
    LinRegChannel,
    Lsma,
    ZScore,
    PercentileRank,
    // 2. Dispersion & Volatility
    StdDev,
    BollingerBands,
    BollingerPctB,
    BollingerBandwidth,
    Atr,
    KeltnerChannels,
    HistoricalVolatility,
    Iqr,
    VarianceRatio,
    // 3. Distribution & Shape
    VolumeProfile,
    Skewness,
    Kurtosis,
    Entropy,
    // 4. Correlation, Regime & Momentum
    PriceCvdCorr,
    RSquared,
    HurstExponent,
    Autocorrelation,
    // 5. Order Flow / Tick Statistics
    DeltaCvd,
    Footprint,
    DeltaZScore,
    TickIntensity,
    SpreadStats,
}

impl IndicatorKind {
    pub const ALL: [IndicatorKind; 31] = [
        Self::Sma,
        Self::Ema,
        Self::Wma,
        Self::Vwma,
        Self::Vwap,
        Self::LinRegChannel,
        Self::Lsma,
        Self::ZScore,
        Self::PercentileRank,
        Self::StdDev,
        Self::BollingerBands,
        Self::BollingerPctB,
        Self::BollingerBandwidth,
        Self::Atr,
        Self::KeltnerChannels,
        Self::HistoricalVolatility,
        Self::Iqr,
        Self::VarianceRatio,
        Self::VolumeProfile,
        Self::Skewness,
        Self::Kurtosis,
        Self::Entropy,
        Self::PriceCvdCorr,
        Self::RSquared,
        Self::HurstExponent,
        Self::Autocorrelation,
        Self::DeltaCvd,
        Self::Footprint,
        Self::DeltaZScore,
        Self::TickIntensity,
        Self::SpreadStats,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sma => "SMA (Simple MA)",
            Self::Ema => "EMA (Exponential MA)",
            Self::Wma => "WMA (Weighted MA)",
            Self::Vwma => "VWMA (Volume-Weighted MA)",
            Self::Vwap => "VWAP (±1σ / ±2σ)",
            Self::LinRegChannel => "Linear Regression Channel",
            Self::Lsma => "LSMA (Least Squares MA)",
            Self::ZScore => "Z-Score (Price)",
            Self::PercentileRank => "Percentile Rank",
            Self::StdDev => "Standard Deviation (σ)",
            Self::BollingerBands => "Bollinger Bands",
            Self::BollingerPctB => "Bollinger %B",
            Self::BollingerBandwidth => "Bollinger Bandwidth",
            Self::Atr => "ATR (Average True Range)",
            Self::KeltnerChannels => "Keltner Channels",
            Self::HistoricalVolatility => "Historical Volatility",
            Self::Iqr => "IQR (Interquartile Range)",
            Self::VarianceRatio => "Variance Ratio",
            Self::VolumeProfile => "Volume Profile (POC/VAH/VAL)",
            Self::Skewness => "Skewness",
            Self::Kurtosis => "Kurtosis",
            Self::Entropy => "Entropy (Return Disorder)",
            Self::PriceCvdCorr => "Price–CVD Correlation",
            Self::RSquared => "R² (Trend Fit)",
            Self::HurstExponent => "Hurst Exponent",
            Self::Autocorrelation => "Autocorrelation (Lag-1)",
            Self::DeltaCvd => "Tick Delta & CVD",
            Self::Footprint => "Footprint / Cluster",
            Self::DeltaZScore => "Delta Z-Score",
            Self::TickIntensity => "Tick Intensity (ticks/s)",
            Self::SpreadStats => "Spread (Mean / P90)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Sma => "SMA",
            Self::Ema => "EMA",
            Self::Wma => "WMA",
            Self::Vwma => "VWMA",
            Self::Vwap => "VWAP",
            Self::LinRegChannel => "LinRegCh",
            Self::Lsma => "LSMA",
            Self::ZScore => "Z-Score",
            Self::PercentileRank => "%Rank",
            Self::StdDev => "StdDev",
            Self::BollingerBands => "BB",
            Self::BollingerPctB => "BB %B",
            Self::BollingerBandwidth => "BB Width",
            Self::Atr => "ATR",
            Self::KeltnerChannels => "Keltner",
            Self::HistoricalVolatility => "HistVol",
            Self::Iqr => "IQR",
            Self::VarianceRatio => "VarRatio",
            Self::VolumeProfile => "Profile",
            Self::Skewness => "Skew",
            Self::Kurtosis => "Kurt",
            Self::Entropy => "Entropy",
            Self::PriceCvdCorr => "Px-CVD r",
            Self::RSquared => "R²",
            Self::HurstExponent => "Hurst",
            Self::Autocorrelation => "AutoCorr",
            Self::DeltaCvd => "Delta/CVD",
            Self::Footprint => "Footprint",
            Self::DeltaZScore => "Δ Z-Score",
            Self::TickIntensity => "Ticks/s",
            Self::SpreadStats => "Spread",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::Sma
            | Self::Ema
            | Self::Wma
            | Self::Vwma
            | Self::Vwap
            | Self::LinRegChannel
            | Self::Lsma
            | Self::ZScore
            | Self::PercentileRank => "Central Tendency & Mean Reversion",
            Self::StdDev
            | Self::BollingerBands
            | Self::BollingerPctB
            | Self::BollingerBandwidth
            | Self::Atr
            | Self::KeltnerChannels
            | Self::HistoricalVolatility
            | Self::Iqr
            | Self::VarianceRatio => "Dispersion & Volatility",
            Self::VolumeProfile | Self::Skewness | Self::Kurtosis | Self::Entropy => {
                "Distribution & Shape"
            }
            Self::PriceCvdCorr | Self::RSquared | Self::HurstExponent | Self::Autocorrelation => {
                "Correlation, Regime & Momentum"
            }
            Self::DeltaCvd
            | Self::Footprint
            | Self::DeltaZScore
            | Self::TickIntensity
            | Self::SpreadStats => "Order Flow & Tick Stats",
        }
    }

    pub fn is_oscillator(self) -> bool {
        matches!(
            self,
            Self::ZScore
                | Self::PercentileRank
                | Self::StdDev
                | Self::BollingerPctB
                | Self::BollingerBandwidth
                | Self::Atr
                | Self::HistoricalVolatility
                | Self::Iqr
                | Self::VarianceRatio
                | Self::Skewness
                | Self::Kurtosis
                | Self::Entropy
                | Self::PriceCvdCorr
                | Self::RSquared
                | Self::HurstExponent
                | Self::Autocorrelation
                | Self::DeltaZScore
                | Self::TickIntensity
                | Self::SpreadStats
        )
    }
}

pub const INSTANCE_PALETTE: [[u8; 4]; 8] = [
    [56, 189, 248, 255],  // cyan
    [250, 204, 21, 255],  // amber
    [74, 222, 128, 255],  // green
    [192, 132, 252, 255], // purple
    [251, 146, 60, 255],  // orange
    [244, 114, 182, 255], // pink
    [45, 212, 191, 255],  // teal
    [165, 180, 252, 255], // indigo
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicatorInstance {
    pub id: u64,
    pub kind: IndicatorKind,
    pub enabled: bool,
    pub period: usize,
    pub mult: f64,
    pub mult2: f64,
    pub lag: usize,
    pub color: [u8; 4],
}

impl IndicatorInstance {
    pub fn egui_color(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.color[0], self.color[1], self.color[2], self.color[3])
    }

    pub fn display_title(&self) -> String {
        match self.kind {
            IndicatorKind::Vwap => format!("VWAP (±{:.1}σ/±{:.1}σ)", self.mult, self.mult2),
            IndicatorKind::BollingerBands => format!("BB ({}, {:.1}σ)", self.period, self.mult),
            IndicatorKind::KeltnerChannels => format!("KC ({}, {:.1}×)", self.period, self.mult),
            IndicatorKind::LinRegChannel => format!("LinReg ({}, {:.1}σ)", self.period, self.mult),
            IndicatorKind::VarianceRatio => format!("VarRatio ({}, lag {})", self.period, self.lag),
            IndicatorKind::TickIntensity => "Ticks/sec".to_string(),
            IndicatorKind::SpreadStats => "Spread (pts)".to_string(),
            _ => format!("{} ({})", self.kind.short_label(), self.period),
        }
    }

    pub fn uses_mult(&self) -> bool {
        matches!(
            self.kind,
            IndicatorKind::Vwap
                | IndicatorKind::BollingerBands
                | IndicatorKind::BollingerPctB
                | IndicatorKind::BollingerBandwidth
                | IndicatorKind::KeltnerChannels
                | IndicatorKind::LinRegChannel
        )
    }

    pub fn uses_period(&self) -> bool {
        !matches!(
            self.kind,
            IndicatorKind::Vwap | IndicatorKind::TickIntensity | IndicatorKind::SpreadStats
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicatorSettings {
    #[serde(default)]
    pub instances: Vec<IndicatorInstance>,
    #[serde(default = "default_next_id")]
    next_id: u64,
}

fn default_next_id() -> u64 {
    1
}

impl Default for IndicatorSettings {
    fn default() -> Self {
        Self {
            instances: Vec::new(),
            next_id: 1,
        }
    }
}

impl IndicatorSettings {
    pub fn add(&mut self, kind: IndicatorKind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let same_count = self.instances.iter().filter(|i| i.kind == kind).count();
        let color = INSTANCE_PALETTE[(self.instances.len()) % INSTANCE_PALETTE.len()];

        // Helpful smart defaults when stacking duplicates of the same indicator
        let (period, mult, mult2, lag) = match kind {
            IndicatorKind::Ema | IndicatorKind::Sma | IndicatorKind::Wma | IndicatorKind::Vwma => {
                let p = match same_count {
                    0 => 20,
                    1 => 50,
                    2 => 100,
                    _ => 200,
                };
                (p, 2.0, 2.0, 5)
            }
            IndicatorKind::Vwap => (20, 1.0, 2.0, 5),
            IndicatorKind::BollingerBands
            | IndicatorKind::BollingerPctB
            | IndicatorKind::BollingerBandwidth => (20, 2.0 + same_count as f64 * 0.5, 2.0, 5),
            IndicatorKind::KeltnerChannels => (20, 1.5 + same_count as f64 * 0.5, 2.0, 5),
            IndicatorKind::Atr => (if same_count == 0 { 14 } else { 5 }, 1.5, 2.0, 5),
            IndicatorKind::LinRegChannel | IndicatorKind::Lsma => {
                (if same_count == 0 { 30 } else { 80 }, 2.0, 2.0, 5)
            }
            IndicatorKind::ZScore | IndicatorKind::DeltaZScore | IndicatorKind::PercentileRank => {
                (if same_count == 0 { 20 } else { 60 }, 2.0, 2.0, 5)
            }
            IndicatorKind::VarianceRatio => (20, 2.0, 2.0, if same_count == 0 { 5 } else { 10 }),
            _ => (20, 2.0, 2.0, 5),
        };

        self.instances.push(IndicatorInstance {
            id,
            kind,
            enabled: true,
            period,
            mult,
            mult2,
            lag,
            color,
        });
        id
    }

    pub fn remove(&mut self, id: u64) {
        self.instances.retain(|i| i.id != id);
    }

    pub fn has_any_overlay(&self) -> bool {
        self.instances
            .iter()
            .any(|i| i.enabled && !i.kind.is_oscillator())
    }

    pub fn active_oscillators(&self) -> Vec<&IndicatorInstance> {
        self.instances
            .iter()
            .filter(|i| i.enabled && i.kind.is_oscillator())
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Statistical Calculation Engine
// ---------------------------------------------------------------------------

pub fn calc_sma(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(1);
    let mut out = vec![None; bars.len()];
    let mut sum = 0.0;
    for i in 0..bars.len() {
        sum += bars[i].close;
        if i >= p {
            sum -= bars[i - p].close;
        }
        if i + 1 >= p {
            out[i] = Some(sum / p as f64);
        }
    }
    out
}

pub fn calc_ema(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(1);
    let mut out = vec![None; bars.len()];
    if bars.is_empty() {
        return out;
    }
    let k = 2.0 / (p as f64 + 1.0);
    let mut ema = bars[0].close;
    out[0] = Some(ema);
    for i in 1..bars.len() {
        ema = bars[i].close * k + ema * (1.0 - k);
        out[i] = Some(ema);
    }
    out
}

pub fn calc_wma(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(1);
    let denom = (p * (p + 1) / 2) as f64;
    let mut out = vec![None; bars.len()];
    if bars.len() < p {
        return out;
    }
    for i in (p - 1)..bars.len() {
        let mut num = 0.0;
        for j in 0..p {
            num += bars[i + 1 - p + j].close * (j + 1) as f64;
        }
        out[i] = Some(num / denom);
    }
    out
}

pub fn calc_vwma(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(1);
    let mut out = vec![None; bars.len()];
    if bars.len() < p {
        return out;
    }
    for i in (p - 1)..bars.len() {
        let mut pv = 0.0;
        let mut vol = 0.0;
        for b in &bars[(i + 1 - p)..=i] {
            let v = b.tick_volume.max(1) as f64;
            pv += b.close * v;
            vol += v;
        }
        out[i] = Some(pv / vol.max(1.0));
    }
    out
}

/// Session-resetting VWAP with standard deviation σ for bands.
pub fn calc_vwap_bands(bars: &[Bar]) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let mut vwap = vec![None; bars.len()];
    let mut sigma = vec![None; bars.len()];
    let mut cur_day: i64 = -1;
    let mut cum_pv = 0.0;
    let mut cum_p2v = 0.0;
    let mut cum_v = 0.0;
    for (i, b) in bars.iter().enumerate() {
        let day = b.time.div_euclid(86_400);
        if day != cur_day {
            cur_day = day;
            cum_pv = 0.0;
            cum_p2v = 0.0;
            cum_v = 0.0;
        }
        let tp = (b.high + b.low + b.close) / 3.0;
        let v = b.tick_volume.max(1) as f64;
        cum_pv += tp * v;
        cum_p2v += tp * tp * v;
        cum_v += v;
        let mean = cum_pv / cum_v;
        let var = ((cum_p2v / cum_v) - mean * mean).max(0.0);
        vwap[i] = Some(mean);
        sigma[i] = Some(var.sqrt());
    }
    (vwap, sigma)
}

fn mean_std(vals: &[f64]) -> (f64, f64) {
    if vals.is_empty() {
        return (0.0, 0.0);
    }
    let n = vals.len() as f64;
    let m = vals.iter().sum::<f64>() / n;
    let var = vals.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / n;
    (m, var.sqrt())
}

pub fn calc_bollinger(
    bars: &[Bar],
    period: usize,
    mult: f64,
) -> (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>) {
    let p = period.max(2);
    let mut mid = vec![None; bars.len()];
    let mut up = vec![None; bars.len()];
    let mut lo = vec![None; bars.len()];
    if bars.len() < p {
        return (mid, up, lo);
    }
    for i in (p - 1)..bars.len() {
        let win: Vec<f64> = bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
        let (m, s) = mean_std(&win);
        mid[i] = Some(m);
        up[i] = Some(m + mult * s);
        lo[i] = Some(m - mult * s);
    }
    (mid, up, lo)
}

pub fn calc_stddev(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(2);
    let mut out = vec![None; bars.len()];
    if bars.len() < p {
        return out;
    }
    for i in (p - 1)..bars.len() {
        let win: Vec<f64> = bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
        out[i] = Some(mean_std(&win).1);
    }
    out
}

pub fn calc_atr(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(1);
    let mut out = vec![None; bars.len()];
    if bars.is_empty() {
        return out;
    }
    let mut trs = Vec::with_capacity(bars.len());
    trs.push(bars[0].high - bars[0].low);
    for i in 1..bars.len() {
        let pc = bars[i - 1].close;
        let tr = (bars[i].high - bars[i].low)
            .max((bars[i].high - pc).abs())
            .max((bars[i].low - pc).abs());
        trs.push(tr);
    }
    let mut sum = 0.0;
    for i in 0..trs.len() {
        if i < p {
            sum += trs[i];
            if i + 1 == p {
                out[i] = Some(sum / p as f64);
            }
        } else {
            let prev = out[i - 1].unwrap_or(trs[i]);
            out[i] = Some((prev * (p - 1) as f64 + trs[i]) / p as f64);
        }
    }
    out
}

/// Returns `(slope, intercept, std_error)` of OLS line over `bars` indices `0..len`.
pub fn linreg_fit(vals: &[f64]) -> (f64, f64, f64) {
    let n = vals.len() as f64;
    if vals.len() < 2 {
        return (0.0, vals.first().copied().unwrap_or(0.0), 0.0);
    }
    let x_mean = (n - 1.0) * 0.5;
    let y_mean = vals.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (i, &y) in vals.iter().enumerate() {
        let dx = i as f64 - x_mean;
        num += dx * (y - y_mean);
        den += dx * dx;
    }
    let slope = if den > 1e-12 { num / den } else { 0.0 };
    let intercept = y_mean - slope * x_mean;
    let ss_res = vals
        .iter()
        .enumerate()
        .map(|(i, &y)| {
            let pred = intercept + slope * i as f64;
            (y - pred) * (y - pred)
        })
        .sum::<f64>();
    let std_err = (ss_res / n).sqrt();
    (slope, intercept, std_err)
}

pub fn calc_lsma(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(2);
    let mut out = vec![None; bars.len()];
    if bars.len() < p {
        return out;
    }
    for i in (p - 1)..bars.len() {
        let win: Vec<f64> = bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
        let (slope, intercept, _) = linreg_fit(&win);
        out[i] = Some(intercept + slope * (p - 1) as f64);
    }
    out
}

pub fn calc_zscore(vals: &[f64], period: usize) -> Vec<Option<f64>> {
    let p = period.max(2);
    let mut out = vec![None; vals.len()];
    if vals.len() < p {
        return out;
    }
    for i in (p - 1)..vals.len() {
        let win = &vals[(i + 1 - p)..=i];
        let (m, s) = mean_std(win);
        out[i] = if s > 1e-12 {
            Some((vals[i] - m) / s)
        } else {
            Some(0.0)
        };
    }
    out
}

pub fn calc_percentile_rank(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let p = period.max(2);
    let mut out = vec![None; bars.len()];
    if bars.len() < p {
        return out;
    }
    for i in (p - 1)..bars.len() {
        let cur = bars[i].close;
        let below = bars[(i + 1 - p)..=i]
            .iter()
            .filter(|b| b.close <= cur)
            .count();
        out[i] = Some((below as f64 / p as f64) * 100.0);
    }
    out
}

fn log_returns(bars: &[Bar]) -> Vec<f64> {
    let mut out = Vec::with_capacity(bars.len());
    out.push(0.0);
    for i in 1..bars.len() {
        let a = bars[i - 1].close.max(1e-9);
        let b = bars[i].close.max(1e-9);
        out.push((b / a).ln());
    }
    out
}

pub fn calc_oscillator(
    inst: &IndicatorInstance,
    bars: &[Bar],
    timeframe: Timeframe,
) -> (Vec<Option<f64>>, Vec<f64>, String) {
    let p = inst.period.max(3);
    let n = bars.len();
    let title = inst.display_title();
    match inst.kind {
        IndicatorKind::ZScore => {
            let closes: Vec<f64> = bars.iter().map(|b| b.close).collect();
            (calc_zscore(&closes, p), vec![-2.0, 0.0, 2.0], title)
        }
        IndicatorKind::DeltaZScore => {
            let deltas: Vec<f64> = bars.iter().map(|b| b.delta as f64).collect();
            (calc_zscore(&deltas, p), vec![-2.0, 0.0, 2.0], title)
        }
        IndicatorKind::PercentileRank => {
            (calc_percentile_rank(bars, p), vec![20.0, 50.0, 80.0], title)
        }
        IndicatorKind::StdDev => (calc_stddev(bars, p), vec![], title),
        IndicatorKind::Atr => (calc_atr(bars, inst.period), vec![], title),
        IndicatorKind::BollingerPctB => {
            let (_, up, lo) = calc_bollinger(bars, inst.period, inst.mult);
            let mut out = vec![None; n];
            for i in 0..n {
                if let (Some(u), Some(l)) = (up[i], lo[i]) {
                    let span = (u - l).max(1e-9);
                    out[i] = Some((bars[i].close - l) / span);
                }
            }
            (out, vec![0.0, 0.5, 1.0], title)
        }
        IndicatorKind::BollingerBandwidth => {
            let (mid, up, lo) = calc_bollinger(bars, inst.period, inst.mult);
            let mut out = vec![None; n];
            for i in 0..n {
                if let (Some(m), Some(u), Some(l)) = (mid[i], up[i], lo[i]) {
                    out[i] = Some(((u - l) / m.abs().max(1e-9)) * 100.0);
                }
            }
            (out, vec![], title)
        }
        IndicatorKind::HistoricalVolatility => {
            let rets = log_returns(bars);
            let ann = (365.0 * 86_400.0 / timeframe.seconds() as f64).sqrt();
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let (_, s) = mean_std(&rets[(i + 1 - p)..=i]);
                    out[i] = Some(s * ann * 100.0);
                }
            }
            (out, vec![], title)
        }
        IndicatorKind::Iqr => {
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let mut win: Vec<f64> =
                        bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
                    win.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let q1 = win[p / 4];
                    let q3 = win[(3 * p) / 4];
                    out[i] = Some(q3 - q1);
                }
            }
            (out, vec![], title)
        }
        IndicatorKind::VarianceRatio => {
            let lag = inst.lag.clamp(2, 16);
            let rets = log_returns(bars);
            let mut out = vec![None; n];
            let win_len = p.max(lag * 2 + 2);
            if n >= win_len {
                for i in (win_len - 1)..n {
                    let slice = &rets[(i + 1 - win_len)..=i];
                    let (_, s1) = mean_std(slice);
                    let var1 = s1 * s1;
                    if var1 <= 1e-18 {
                        out[i] = Some(1.0);
                        continue;
                    }
                    let mut k_rets = Vec::with_capacity(slice.len() - lag);
                    for j in lag..slice.len() {
                        let sum: f64 = slice[(j - lag + 1)..=j].iter().sum();
                        k_rets.push(sum);
                    }
                    let (_, sk) = mean_std(&k_rets);
                    out[i] = Some((sk * sk) / (lag as f64 * var1));
                }
            }
            (out, vec![1.0], title)
        }
        IndicatorKind::Skewness => {
            let rets = log_returns(bars);
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let win = &rets[(i + 1 - p)..=i];
                    let (m, s) = mean_std(win);
                    if s > 1e-12 {
                        let sk = win.iter().map(|v| ((v - m) / s).powi(3)).sum::<f64>() / p as f64;
                        out[i] = Some(sk);
                    } else {
                        out[i] = Some(0.0);
                    }
                }
            }
            (out, vec![0.0], title)
        }
        IndicatorKind::Kurtosis => {
            let rets = log_returns(bars);
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let win = &rets[(i + 1 - p)..=i];
                    let (m, s) = mean_std(win);
                    if s > 1e-12 {
                        let ku = win.iter().map(|v| ((v - m) / s).powi(4)).sum::<f64>() / p as f64;
                        out[i] = Some(ku);
                    } else {
                        out[i] = Some(3.0);
                    }
                }
            }
            (out, vec![3.0], title)
        }
        IndicatorKind::Entropy => {
            let rets = log_returns(bars);
            let mut out = vec![None; n];
            if n >= p {
                const BINS: usize = 6;
                for i in (p - 1)..n {
                    let win = &rets[(i + 1 - p)..=i];
                    let lo = win.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = win.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    if hi <= lo + 1e-12 {
                        out[i] = Some(0.0);
                        continue;
                    }
                    let mut counts = [0_usize; BINS];
                    for &v in win {
                        let idx = (((v - lo) / (hi - lo)) * BINS as f64)
                            .floor()
                            .clamp(0.0, (BINS - 1) as f64) as usize;
                        counts[idx] += 1;
                    }
                    let mut h = 0.0;
                    for c in counts {
                        if c > 0 {
                            let prob = c as f64 / p as f64;
                            h -= prob * prob.ln();
                        }
                    }
                    out[i] = Some(h / (BINS as f64).ln());
                }
            }
            (out, vec![0.5, 0.85], title)
        }
        IndicatorKind::PriceCvdCorr => {
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let px: Vec<f64> = bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
                    let cv: Vec<f64> =
                        bars[(i + 1 - p)..=i].iter().map(|b| b.cvd as f64).collect();
                    let (mx, sx) = mean_std(&px);
                    let (my, sy) = mean_std(&cv);
                    if sx > 1e-12 && sy > 1e-12 {
                        let cov = px
                            .iter()
                            .zip(cv.iter())
                            .map(|(x, y)| (x - mx) * (y - my))
                            .sum::<f64>()
                            / p as f64;
                        out[i] = Some((cov / (sx * sy)).clamp(-1.0, 1.0));
                    } else {
                        out[i] = Some(0.0);
                    }
                }
            }
            (out, vec![-0.5, 0.0, 0.5], title)
        }
        IndicatorKind::RSquared => {
            let mut out = vec![None; n];
            if n >= p {
                for i in (p - 1)..n {
                    let win: Vec<f64> = bars[(i + 1 - p)..=i].iter().map(|b| b.close).collect();
                    let (slope, intercept, _) = linreg_fit(&win);
                    let (_, sy) = mean_std(&win);
                    let ss_tot = sy * sy * p as f64;
                    if ss_tot <= 1e-12 {
                        out[i] = Some(0.0);
                        continue;
                    }
                    let ss_res: f64 = win
                        .iter()
                        .enumerate()
                        .map(|(j, &y)| {
                            let d = y - (intercept + slope * j as f64);
                            d * d
                        })
                        .sum();
                    out[i] = Some((1.0 - ss_res / ss_tot).clamp(0.0, 1.0));
                }
            }
            (out, vec![0.3, 0.7], title)
        }
        IndicatorKind::HurstExponent => {
            let mut out = vec![None; n];
            let w = p.max(16);
            let rets = log_returns(bars);
            if n >= w {
                for i in (w - 1)..n {
                    let slice = &rets[(i + 1 - w)..=i];
                    let (m, s) = mean_std(slice);
                    if s <= 1e-12 {
                        out[i] = Some(0.5);
                        continue;
                    }
                    let mut cum = 0.0;
                    let mut cmin = 0.0_f64;
                    let mut cmax = 0.0_f64;
                    for &r in slice {
                        cum += r - m;
                        cmin = cmin.min(cum);
                        cmax = cmax.max(cum);
                    }
                    let rs = (cmax - cmin) / s;
                    let h = if rs > 1e-9 {
                        rs.ln() / (w as f64).ln()
                    } else {
                        0.5
                    };
                    out[i] = Some(h.clamp(0.0, 1.0));
                }
            }
            (out, vec![0.4, 0.5, 0.6], title)
        }
        IndicatorKind::Autocorrelation => {
            let rets = log_returns(bars);
            let mut out = vec![None; n];
            if n > p {
                for i in p..n {
                    let x = &rets[(i - p)..i];
                    let y = &rets[(i + 1 - p)..=i];
                    let (mx, sx) = mean_std(x);
                    let (my, sy) = mean_std(y);
                    if sx > 1e-12 && sy > 1e-12 {
                        let cov = x
                            .iter()
                            .zip(y.iter())
                            .map(|(a, b)| (a - mx) * (b - my))
                            .sum::<f64>()
                            / p as f64;
                        out[i] = Some((cov / (sx * sy)).clamp(-1.0, 1.0));
                    } else {
                        out[i] = Some(0.0);
                    }
                }
            }
            (out, vec![0.0], title)
        }
        IndicatorKind::TickIntensity => {
            let tf_s = timeframe.seconds().max(1) as f64;
            let out: Vec<Option<f64>> = bars
                .iter()
                .map(|b| Some(b.tick_volume as f64 / tf_s))
                .collect();
            (out, vec![], title)
        }
        IndicatorKind::SpreadStats => {
            let out: Vec<Option<f64>> = bars.iter().map(|b| Some(b.spread as f64)).collect();
            (out, vec![], title)
        }
        _ => (vec![None; n], vec![], String::new()),
    }
}

// ---------------------------------------------------------------------------
// Indicator Wiki & Sample Entry Diagrams
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub enum DiagramKind {
    MeanReversionBand,
    TrendPullback,
    SqueezeBreakout,
    OscillatorExtreme,
    Divergence,
    RegimeLine,
    VolumeProfilePlay,
    FootprintAbsorption,
}

pub struct WikiEntry {
    pub summary: &'static str,
    pub formula: &'static str,
    pub entry_guide: &'static str,
    pub sl_tp_guide: &'static str,
    pub pitfall: &'static str,
    pub diagram: DiagramKind,
}

pub fn wiki_for(kind: IndicatorKind) -> WikiEntry {
    match kind {
        IndicatorKind::Sma => WikiEntry {
            summary: "Arithmetic average of the last N closing prices. Smooths noise to reveal trend direction.",
            formula: "SMA(N) = (C1 + C2 + ... + CN) / N",
            entry_guide: "Wait for price to trend above a rising SMA, then enter on a pullback candle rejecting the SMA line.",
            sl_tp_guide: "SL slightly below the pullback swing low; TP at the prior swing high or 2R.",
            pitfall: "In ranging markets price whipsaws back and forth across the SMA — avoid flat slopes.",
            diagram: DiagramKind::TrendPullback,
        },
        IndicatorKind::Ema => WikiEntry {
            summary: "Exponentially weighted moving average giving more weight to recent candles, reacting faster than SMA.",
            formula: "EMA_t = Close_t × k + EMA_(t-1) × (1 - k),  k = 2/(N+1)",
            entry_guide: "Buy pullbacks to a rising EMA (e.g. 20/50 EMA) confirmed by bullish rejection wick or positive delta.",
            sl_tp_guide: "SL below swing low / 1.5×ATR; TP at recent structure or trail under the EMA.",
            pitfall: "Too short an EMA creates constant false flips during gold volatility spikes.",
            diagram: DiagramKind::TrendPullback,
        },
        IndicatorKind::Wma => WikiEntry {
            summary: "Linearly weighted moving average emphasizing recent closes smoothly without exponential tail lag.",
            formula: "WMA(N) = Σ(i × Close_i) / (N(N+1)/2)",
            entry_guide: "Enter when WMA turns sharply upward and price retests it as dynamic support.",
            sl_tp_guide: "SL under retest low; TP at 1.5R–2R or next liquidity zone.",
            pitfall: "Reacts sharply to single news candles — confirm with structure.",
            diagram: DiagramKind::TrendPullback,
        },
        IndicatorKind::Vwma => WikiEntry {
            summary: "Moving average weighted by tick/trade activity so quiet consolidation carries less weight than active moves.",
            formula: "VWMA(N) = Σ(Close_i × Vol_i) / Σ(Vol_i)",
            entry_guide: "When VWMA pulls cleanly away from plain SMA in a trend, real participation supports the move — enter pullbacks.",
            sl_tp_guide: "SL behind the high-activity rejection bar; TP at next Value Area edge.",
            pitfall: "Uses tick volume proxy on Deriv CFDs rather than centralized exchange volume.",
            diagram: DiagramKind::TrendPullback,
        },
        IndicatorKind::Vwap => WikiEntry {
            summary: "Daily session Volume-Weighted Average Price with ±1σ and ±2σ dispersion bands — institutional fair value anchor.",
            formula: "VWAP = Σ(TP × V) / Σ(V),  TP = (H+L+C)/3",
            entry_guide: "Trend days: buy pullbacks to VWAP. Range days: fade rejections at +2σ/-2σ back toward VWAP.",
            sl_tp_guide: "Mean-reversion SL beyond ±2.5σ; TP at VWAP or opposite ±1σ band.",
            pitfall: "Never blindly fade ±2σ on strong trend days when CVD keeps expanding with price.",
            diagram: DiagramKind::MeanReversionBand,
        },
        IndicatorKind::LinRegChannel => WikiEntry {
            summary: "Best-fit straight trend line over the last N bars wrapped in parallel ±k standard error channels.",
            formula: "y = a + b·x  ±  k × StdError",
            entry_guide: "In a clear trend (R² > 0.6), buy touches of the lower channel line aligned with the upward slope.",
            sl_tp_guide: "SL outside the channel boundary; TP at midline or upper channel edge.",
            pitfall: "The channel repaints slightly as new bars arrive; always verify slope and R².",
            diagram: DiagramKind::MeanReversionBand,
        },
        IndicatorKind::Lsma => WikiEntry {
            summary: "Least Squares Moving Average plots the endpoint of a rolling linear regression line — low lag trend tracker.",
            formula: "LSMA_t = a + b × (N - 1)",
            entry_guide: "Enter long when price closes cleanly above an upward-tilting LSMA after a pullback.",
            sl_tp_guide: "SL below the pullback low; TP at next key structure or 2R.",
            pitfall: "Can overshoot around sharp V-reversals.",
            diagram: DiagramKind::TrendPullback,
        },
        IndicatorKind::ZScore => WikiEntry {
            summary: "Measures how many standard deviations current price sits away from its rolling mean.",
            formula: "Z = (Close - Mean(N)) / StdDev(N)",
            entry_guide: "Look for extremes (Z ≤ -2.0 or ≥ +2.0) that stall and hook back inward — confirm with Delta divergence.",
            sl_tp_guide: "SL beyond the extreme candle wick; TP at Z = 0 (mean).",
            pitfall: "During breakouts Z can stay pinned above +2.0 — wait for the hook back.",
            diagram: DiagramKind::OscillatorExtreme,
        },
        IndicatorKind::PercentileRank => WikiEntry {
            summary: "Shows what percentage (0–100%) of recent closes were below the current close.",
            formula: "%Rank = 100 × count(C_i ≤ C_now) / N",
            entry_guide: "Fade extremes (>95% or <5%) only when momentum stalls near a HTF level or VAH/VAL.",
            sl_tp_guide: "SL above/below rejection wick; TP at 50% median.",
            pitfall: "A strong trend hugs 90–100% for a long time; combine with Hurst or R².",
            diagram: DiagramKind::OscillatorExtreme,
        },
        IndicatorKind::StdDev => WikiEntry {
            summary: "Statistical dispersion of closing prices around their mean — direct measure of current volatility.",
            formula: "σ = sqrt( Σ(C_i - μ)² / N )",
            entry_guide: "Use low σ to spot quiet compression before breakouts, and high σ to avoid chasing exhausted spikes.",
            sl_tp_guide: "Size SL using 1.5–2.0× σ so normal noise doesn't stop you out.",
            pitfall: "Directionless — tells you HOW BIG moves are, not which way.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::BollingerBands => WikiEntry {
            summary: "Volatility envelope around an SMA: SMA ± k × σ (default 20, 2.0).",
            formula: "Upper/Lower = SMA(N) ± k × σ(N)",
            entry_guide: "Squeeze breakout: wait for narrow bands, then enter on a strong close outside with rising Delta.",
            sl_tp_guide: "SL back inside the middle band (SMA); TP at 2× band width or trail.",
            pitfall: "Walking the upper band in a trend is strength, NOT an automatic sell signal.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::BollingerPctB => WikiEntry {
            summary: "Normalized position of price inside the Bollinger Bands (0 = lower band, 1 = upper band).",
            formula: "%B = (Close - Lower) / (Upper - Lower)",
            entry_guide: "Spot divergences when price makes a lower low but %B prints a higher low above 0.0.",
            sl_tp_guide: "SL under the divergence low; TP at %B = 0.5 or 1.0.",
            pitfall: "Values >1.0 or <0.0 simply mean price is outside the bands during strong momentum.",
            diagram: DiagramKind::OscillatorExtreme,
        },
        IndicatorKind::BollingerBandwidth => WikiEntry {
            summary: "Percentage width between upper and lower Bollinger Bands — pure squeeze detector.",
            formula: "BW% = ((Upper - Lower) / Middle) × 100",
            entry_guide: "When BW% hits a local multi-bar low, prepare a breakout trade and enter when BW% hooks sharply upward.",
            sl_tp_guide: "SL on the opposite side of the tight compression box; TP at 2R+.",
            pitfall: "Low volatility can stay quiet through Asian session — wait for expansion.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::Atr => WikiEntry {
            summary: "Wilder's Average True Range — smoothed average of candle high-to-low range including gaps.",
            formula: "TR = max(H-L, |H-C_prev|, |L-C_prev|),  ATR = WilderMA(TR, N)",
            entry_guide: "Use ATR to filter dead sessions and calibrate stop-loss distance rather than as a standalone entry signal.",
            sl_tp_guide: "Standard SL = 1.5× ATR from entry; TP = 3× ATR (1:2 R:R).",
            pitfall: "Don't place tighter-than-1×ATR stops during London/NY overlaps on gold.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::KeltnerChannels => WikiEntry {
            summary: "ATR-based volatility channel around an EMA (EMA ± k × ATR) — smoother than Bollinger Bands.",
            formula: "Upper/Lower = EMA(N) ± k × ATR(N)",
            entry_guide: "BB-inside-KC is the classic 'TTM Squeeze'. Enter when price closes outside Keltner after squeezing.",
            sl_tp_guide: "SL at the EMA midline; TP at 2R or opposite channel trail.",
            pitfall: "Avoid taking channel fades when the midline is steeply sloped.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::HistoricalVolatility => WikiEntry {
            summary: "Annualized standard deviation of log returns — compares current turbulence across timeframes.",
            formula: "HV = std(ln(C_t / C_{t-1})) × sqrt(periods/year) × 100",
            entry_guide: "Trade breakout continuation when HV expands out of a depressed trough.",
            sl_tp_guide: "Widen SL and trim lot size when HV spikes sharply.",
            pitfall: "Spikes lag the initial news candle slightly.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::Iqr => WikiEntry {
            summary: "Interquartile Range (75th − 25th percentile) measures typical spread while ignoring outlier news wicks.",
            formula: "IQR = Q3(Closes, N) - Q1(Closes, N)",
            entry_guide: "Cleanly measures true range expansion/contraction without being distorted by one huge spike.",
            sl_tp_guide: "SL = 1.5×–2× IQR in choppy conditions.",
            pitfall: "Very small sample windows make Q1/Q3 jumpy.",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::VarianceRatio => WikiEntry {
            summary: "Tests whether returns follow a random walk (~1), trend (>1), or mean-revert (<1).",
            formula: "VR(q) = Var(q-period return) / (q × Var(1-period return))",
            entry_guide: "Use VR > 1.1 to favor breakout/trend entries; use VR < 0.9 to favor VWAP/Z-Score mean reversion.",
            sl_tp_guide: "Match TP style to regime: wide trailing TP in VR>1, mean target in VR<1.",
            pitfall: "Regime filter, not a timing trigger — pair with price action.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::VolumeProfile => WikiEntry {
            summary: "Horizontal histogram of tick activity by price showing POC (busiest level) and VAH/VAL (70% Value Area).",
            formula: "POC = argmax(ticks_by_price);  VA = central 70% around POC",
            entry_guide: "Buy failed breakdowns below VAL closing back inside value; target POC then VAH.",
            sl_tp_guide: "SL just beyond the rejection tail outside VAL/VAH; TP at POC / opposite VA edge.",
            pitfall: "Visible-range profile shifts as you scroll — double-check which session you are framing.",
            diagram: DiagramKind::VolumeProfilePlay,
        },
        IndicatorKind::Skewness => WikiEntry {
            summary: "Measures asymmetry of return distribution (positive = upside spike bias, negative = crash tail bias).",
            formula: "Skew = E[((r - μ)/σ)³]",
            entry_guide: "Strong positive skew with rising price favors upside continuations; sudden negative skew warns of sharp dumps.",
            sl_tp_guide: "Tighten SL when skew flips sharply against your open position.",
            pitfall: "Needs N ≥ 20 bars to avoid noise from a single candle.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::Kurtosis => WikiEntry {
            summary: "Measures 'fat tails' — normal distribution ≈ 3.0. High kurtosis (>4) signals stop-run / spike risk.",
            formula: "Kurt = E[((r - μ)/σ)⁴]",
            entry_guide: "When kurtosis is elevated, avoid tight breakout stops and wait for retests after the spike settles.",
            sl_tp_guide: "Reduce lot size or widen SL when kurtosis spikes above 5.",
            pitfall: "Measures tail risk, not direction.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::Entropy => WikiEntry {
            summary: "Shannon entropy of binned returns (0 = orderly/directional, 1 = noisy/random chop).",
            formula: "H = -Σ(p_i × ln(p_i)) / ln(bins)",
            entry_guide: "Prefer trend entries when entropy drops below ~0.65 (structured flow); stand aside near 0.9+.",
            sl_tp_guide: "Tighter trailing stops work better in low-entropy trends.",
            pitfall: "Sensitive to bin count and window size.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::PriceCvdCorr => WikiEntry {
            summary: "Rolling Pearson correlation (-1 to +1) between Price Close and Cumulative Volume Delta (CVD).",
            formula: "r = Cov(Price, CVD) / (σ_Price × σ_CVD)",
            entry_guide: "High +r confirms a healthy trend. A sudden drop below 0 signals divergence/absorption — watch for reversal!",
            sl_tp_guide: "SL above/below the absorption swing; TP at POC or prior structure.",
            pitfall: "In quiet chop correlation flips easily — check Tick Delta magnitude too.",
            diagram: DiagramKind::Divergence,
        },
        IndicatorKind::RSquared => WikiEntry {
            summary: "Coefficient of determination (0–1) measuring how tightly price hugs a linear trend line.",
            formula: "R² = 1 - (SS_res / SS_tot)",
            entry_guide: "R² > 0.7 = strong clean trend (buy pullbacks, don't fade). R² < 0.3 = range (mean reversion).",
            sl_tp_guide: "Let winners run while R² stays elevated; take profits quicker if R² rolls over.",
            pitfall: "Non-directional — combine with LinReg slope sign.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::HurstExponent => WikiEntry {
            summary: "Classic fractal regime detector: H < 0.5 mean-reverting, H ≈ 0.5 random walk, H > 0.5 trending.",
            formula: "H ≈ ln(R/S) / ln(N)",
            entry_guide: "H > 0.55 → trend/breakout setups. H < 0.45 → fade extremes at BB/VWAP/VAL/VAH.",
            sl_tp_guide: "Avoid holding mean-reversion trades when H crosses above 0.55.",
            pitfall: "Needs longer windows (20–50+ bars) for stability.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::Autocorrelation => WikiEntry {
            summary: "Lag-1 correlation of returns: positive = momentum/continuation, negative = snap-back/reversion.",
            formula: "ρ₁ = Corr(r_t, r_{t-1})",
            entry_guide: "When ρ₁ > +0.2, follow breakout closes; when ρ₁ < -0.2, fade stretched bars.",
            sl_tp_guide: "Keep TP tight in negative autocorrelation chop.",
            pitfall: "Noisy on very short windows.",
            diagram: DiagramKind::RegimeLine,
        },
        IndicatorKind::DeltaCvd => WikiEntry {
            summary: "Per-candle Buy−Sell tick proxy (Delta) and its running cumulative sum (CVD).",
            formula: "Delta = BuyTicks - SellTicks,  CVD_t = CVD_{t-1} + Delta_t",
            entry_guide: "Enter reversals on Price/CVD divergence: price sweeps a low while CVD refuses to make a new low.",
            sl_tp_guide: "SL under the swept low; TP at prior high or POC.",
            pitfall: "On CFDs (Deriv) this uses the tick-rule proxy rather than exchange aggressor prints.",
            diagram: DiagramKind::Divergence,
        },
        IndicatorKind::Footprint => WikiEntry {
            summary: "Splits each candle into Sell (left) × Buy (right) price rows centered around the candle spine, boxing the candle POC.",
            formula: "Buy Imbalance: Buy_row ≥ 3 × Sell_{row-1}  (diagonal)",
            entry_guide: "Spot absorption at support: heavy red Sell prints failing to break lower, followed by green Buy imbalance shifting up.",
            sl_tp_guide: "SL just below the absorbed cluster / POC; TP at opposing imbalance or VAH.",
            pitfall: "Zoom in (`col_w ≥ 26px`) to inspect exact numbers; don't trade imbalances in mid-range chop.",
            diagram: DiagramKind::FootprintAbsorption,
        },
        IndicatorKind::DeltaZScore => WikiEntry {
            summary: "Standardized Tick Delta highlighting unusually extreme buying/selling pressure spikes.",
            formula: "Z_Δ = (Delta - Mean(Delta, N)) / StdDev(Delta, N)",
            entry_guide: "When Z_Δ spikes past ±2.0 on a candle that closes back against the spike (rejection wick), someone absorbed it — fade with confirmation.",
            sl_tp_guide: "SL beyond the rejection wick; TP at VWAP / recent swing.",
            pitfall: "Extreme Z_Δ inside a clean breakout bar means real ignition, not exhaustion.",
            diagram: DiagramKind::OscillatorExtreme,
        },
        IndicatorKind::TickIntensity => WikiEntry {
            summary: "Average ticks arriving per second inside each candle — highlights session opens, news bursts, and stop-runs.",
            formula: "Intensity = TickCount / TimeframeSeconds",
            entry_guide: "Trust breakouts accompanied by surging tick intensity; skip low-activity fakeouts.",
            sl_tp_guide: "Allow extra SL buffer when intensity spikes violently.",
            pitfall: "Always relative to the time of day (NY vs Asian session).",
            diagram: DiagramKind::SqueezeBreakout,
        },
        IndicatorKind::SpreadStats => WikiEntry {
            summary: "Tracks bid–ask spread in points at the close of each candle to detect liquidity thinning.",
            formula: "Spread = (Ask - Bid) / Point",
            entry_guide: "Avoid market entries when spread balloons sharply (rollover / news) because slippage eats R:R.",
            sl_tp_guide: "Keep SL well wider than 3× normal spread.",
            pitfall: "Does not predict price direction — strictly an execution quality filter.",
            diagram: DiagramKind::RegimeLine,
        },
    }
}

/// Renders a crisp, annotated sample entry chart diagram inside the Indicator Wiki window.
pub fn draw_wiki_diagram(ui: &mut Ui, kind: IndicatorKind) {
    let wiki = wiki_for(kind);
    let size = Vec2::new(ui.available_width().max(260.0), 175.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);

    p.rect_filled(rect, 4.0, Color32::from_rgb(15, 18, 24));
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_rgb(48, 56, 70)));

    let pad = Vec2::new(14.0, 18.0);
    let plot = Rect::from_min_max(rect.min + pad, rect.max - Vec2::new(14.0, 16.0));
    let bull = Color32::from_rgb(38, 166, 154);
    let bear = Color32::from_rgb(239, 83, 80);
    let blue = Color32::from_rgb(66, 165, 245);
    let gold = Color32::from_rgb(241, 196, 15);
    let green = Color32::from_rgb(46, 204, 113);
    let red = Color32::from_rgb(231, 76, 60);

    let pt = |u: f32, v: f32| -> Pos2 {
        Pos2::new(
            plot.min.x + u * plot.width(),
            plot.max.y - v * plot.height(),
        )
    };

    // Subtle grid
    for k in 1..4 {
        let f = k as f32 / 4.0;
        p.line_segment(
            [pt(0.0, f), pt(1.0, f)],
            Stroke::new(1.0, Color32::from_rgb(26, 31, 40)),
        );
    }

    let draw_entry_box = |entry: Pos2, sl_v: f32, tp_v: f32| {
        let sl_y = plot.max.y - sl_v * plot.height();
        let tp_y = plot.max.y - tp_v * plot.height();
        let x2 = (entry.x + 88.0).min(plot.max.x);
        let tp_r = Rect::from_min_max(Pos2::new(entry.x, tp_y.min(entry.y)), Pos2::new(x2, tp_y.max(entry.y)));
        let sl_r = Rect::from_min_max(Pos2::new(entry.x, sl_y.min(entry.y)), Pos2::new(x2, sl_y.max(entry.y)));
        p.rect_filled(tp_r, 1.0, Color32::from_rgba_unmultiplied(46, 204, 113, 38));
        p.rect_filled(sl_r, 1.0, Color32::from_rgba_unmultiplied(231, 76, 60, 38));
        p.line_segment([entry, Pos2::new(x2, entry.y)], Stroke::new(1.2, Color32::WHITE));
        p.circle_filled(entry, 4.0, green);
        p.text(entry + Vec2::new(4.0, -9.0), Align2::LEFT_CENTER, "ENTRY", FontId::monospace(9.5), Color32::WHITE);
        p.text(Pos2::new(x2 - 4.0, tp_y + 9.0), Align2::RIGHT_CENTER, "TP", FontId::monospace(9.5), green);
        p.text(Pos2::new(x2 - 4.0, sl_y - 9.0), Align2::RIGHT_CENTER, "SL", FontId::monospace(9.5), red);
    };

    match wiki.diagram {
        DiagramKind::TrendPullback => {
            let ma: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let u = i as f32 / 10.0;
                    pt(u, 0.18 + u * 0.56)
                })
                .collect();
            p.add(Shape::line(ma, Stroke::new(1.8, blue)));
            let px: Vec<Pos2> = vec![
                pt(0.05, 0.25), pt(0.18, 0.42), pt(0.30, 0.36), pt(0.42, 0.56),
                pt(0.54, 0.48), pt(0.68, 0.72), pt(0.84, 0.86), pt(0.95, 0.90),
            ];
            p.add(Shape::line(px, Stroke::new(1.6, bull)));
            p.text(pt(0.02, 0.95), Align2::LEFT_TOP, "Pullback rejects rising MA", FontId::proportional(10.5), blue);
            draw_entry_box(pt(0.54, 0.48), 0.34, 0.84);
        }
        DiagramKind::MeanReversionBand => {
            for (off, col) in [(0.0, gold), (0.20, blue), (-0.20, blue)] {
                let line: Vec<Pos2> = (0..=10)
                    .map(|i| {
                        let u = i as f32 / 10.0;
                        pt(u, 0.50 + off)
                    })
                    .collect();
                p.add(Shape::line(line, Stroke::new(1.2, col)));
            }
            let px = vec![
                pt(0.04, 0.48), pt(0.16, 0.64), pt(0.28, 0.30), pt(0.40, 0.22),
                pt(0.50, 0.34), pt(0.64, 0.52), pt(0.78, 0.66), pt(0.92, 0.55),
            ];
            p.add(Shape::line(px, Stroke::new(1.6, bull)));
            p.text(pt(0.02, 0.95), Align2::LEFT_TOP, "Fade -2σ rejection back to Mean / VWAP", FontId::proportional(10.5), gold);
            draw_entry_box(pt(0.45, 0.28), 0.14, 0.52);
        }
        DiagramKind::SqueezeBreakout => {
            let top: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let u = i as f32 / 10.0;
                    let w = if u < 0.5 { 0.08 } else { 0.08 + (u - 0.5) * 0.45 };
                    pt(u, 0.45 + w)
                })
                .collect();
            let bot: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let u = i as f32 / 10.0;
                    let w = if u < 0.5 { 0.08 } else { 0.08 + (u - 0.5) * 0.45 };
                    pt(u, 0.45 - w)
                })
                .collect();
            p.add(Shape::line(top, Stroke::new(1.2, blue)));
            p.add(Shape::line(bot, Stroke::new(1.2, blue)));
            let px = vec![
                pt(0.05, 0.43), pt(0.16, 0.49), pt(0.28, 0.41), pt(0.40, 0.48),
                pt(0.52, 0.57), pt(0.66, 0.72), pt(0.82, 0.85), pt(0.94, 0.88),
            ];
            p.add(Shape::line(px, Stroke::new(1.7, bull)));
            p.text(pt(0.02, 0.95), Align2::LEFT_TOP, "Squeeze compression → breakout close", FontId::proportional(10.5), blue);
            draw_entry_box(pt(0.52, 0.57), 0.36, 0.86);
        }
        DiagramKind::OscillatorExtreme | DiagramKind::Divergence => {
            // Top half: price; bottom half: oscillator/CVD
            let sep_y = plot.min.y + plot.height() * 0.55;
            p.line_segment([Pos2::new(plot.min.x, sep_y), Pos2::new(plot.max.x, sep_y)], Stroke::new(1.0, Color32::from_rgb(50, 58, 72)));
            let px = vec![
                pt(0.05, 0.88), pt(0.22, 0.68), pt(0.36, 0.76), pt(0.52, 0.59),
                pt(0.66, 0.74), pt(0.82, 0.86), pt(0.94, 0.91),
            ];
            p.add(Shape::line(px, Stroke::new(1.6, bear)));
            let osc = vec![
                pt(0.05, 0.38), pt(0.22, 0.14), pt(0.36, 0.25), pt(0.52, 0.22),
                pt(0.66, 0.33), pt(0.82, 0.42), pt(0.94, 0.45),
            ];
            p.add(Shape::line(osc, Stroke::new(1.6, gold)));
            p.line_segment([pt(0.22, 0.14), pt(0.52, 0.22)], Stroke::new(1.4, green));
            p.text(pt(0.02, 0.98), Align2::LEFT_TOP, "Lower low in price, HIGHER low in indicator", FontId::proportional(10.5), gold);
            draw_entry_box(pt(0.56, 0.64), 0.56, 0.90);
        }
        DiagramKind::RegimeLine => {
            let line = vec![
                pt(0.05, 0.22), pt(0.20, 0.28), pt(0.35, 0.35), pt(0.50, 0.58),
                pt(0.65, 0.66), pt(0.80, 0.72), pt(0.95, 0.76),
            ];
            p.add(Shape::line(line, Stroke::new(1.7, gold)));
            p.line_segment([pt(0.0, 0.50), pt(1.0, 0.50)], Stroke::new(1.0, Color32::from_rgb(90, 100, 118)));
            p.text(pt(0.02, 0.95), Align2::LEFT_TOP, "Above threshold = Trend regime  |  Below = Range", FontId::proportional(10.5), gold);
            p.text(pt(0.54, 0.68), Align2::LEFT_BOTTOM, "Favor Trend Entries", FontId::monospace(9.5), green);
            p.text(pt(0.06, 0.16), Align2::LEFT_BOTTOM, "Favor Mean Reversion", FontId::monospace(9.5), blue);
        }
        DiagramKind::VolumeProfilePlay => {
            // Horizontal VP bars on right
            for i in 0..10 {
                let v = 0.1 + i as f32 * 0.08;
                let w = match i { 4 | 5 => 65.0, 3 | 6 => 42.0, _ => 18.0 };
                let y = plot.max.y - v * plot.height();
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(plot.max.x - w, y - 5.0), Vec2::new(w, 10.0)),
                    1.0,
                    Color32::from_rgba_unmultiplied(66, 165, 245, 95),
                );
            }
            p.line_segment([pt(0.0, 0.46), pt(1.0, 0.46)], Stroke::new(1.4, gold));
            p.text(pt(0.02, 0.49), Align2::LEFT_BOTTOM, "POC", FontId::monospace(9.0), gold);
            let px = vec![
                pt(0.05, 0.52), pt(0.20, 0.36), pt(0.32, 0.18), pt(0.46, 0.32),
                pt(0.62, 0.48), pt(0.76, 0.72), pt(0.88, 0.80),
            ];
            p.add(Shape::line(px, Stroke::new(1.6, bull)));
            p.text(pt(0.02, 0.95), Align2::LEFT_TOP, "Failed break below VAL → target POC / VAH", FontId::proportional(10.5), blue);
            draw_entry_box(pt(0.44, 0.30), 0.14, 0.72);
        }
        DiagramKind::FootprintAbsorption => {
            let cx = plot.center().x - 30.0;
            let row_h = 18.0;
            let rows = [(42, 12, false), (58, 15, false), (14, 48, true), (9, 36, true)];
            for (i, (s, b, bull_row)) in rows.iter().enumerate() {
                let y = plot.min.y + 34.0 + i as f32 * (row_h + 3.0);
                let sr = Rect::from_min_size(Pos2::new(cx - 46.0, y), Vec2::new(40.0, row_h));
                let br = Rect::from_min_size(Pos2::new(cx + 6.0, y), Vec2::new(40.0, row_h));
                p.rect_filled(sr, 2.0, Color32::from_rgba_unmultiplied(239, 83, 80, if *bull_row { 55 } else { 115 }));
                p.rect_filled(br, 2.0, Color32::from_rgba_unmultiplied(38, 166, 154, if *bull_row { 130 } else { 55 }));
                p.text(sr.center(), Align2::CENTER_CENTER, format!("{}", s), FontId::monospace(10.0), Color32::WHITE);
                p.text(br.center(), Align2::CENTER_CENTER, format!("{}", b), FontId::monospace(10.0), Color32::WHITE);
                if i == 1 {
                    p.rect_stroke(Rect::from_min_max(sr.min, br.max), 2.0, Stroke::new(1.2, gold));
                }
            }
            p.line_segment([Pos2::new(cx, plot.min.y + 24.0), Pos2::new(cx, plot.max.y - 16.0)], Stroke::new(3.0, bull));
            p.text(pt(0.02, 0.96), Align2::LEFT_TOP, "Heavy sell absorbed + buy 3:1 imbalance shift", FontId::proportional(10.5), gold);
            draw_entry_box(Pos2::new(cx + 50.0, plot.min.y + 72.0), 0.20, 0.85);
        }
    }
}
