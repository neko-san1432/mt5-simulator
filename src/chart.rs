use crate::indicators::{
    calc_atr, calc_bollinger, calc_ema, calc_lsma, calc_oscillator, calc_sma, calc_vwap_bands,
    calc_vwma, calc_wma, linreg_fit, IndicatorInstance, IndicatorKind, IndicatorSettings,
};
use crate::model::{
    classify_tick_dir, Bar, ClosedTrade, OrderSide, Position, RrPlan, SymbolSpecs, Tick, Timeframe,
};
use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};

mod color32_serde {
    use egui::Color32;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(color: &Color32, ser: S) -> Result<S::Ok, S::Error> {
        color.to_array().serialize(ser)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Color32, D::Error> {
        let [r, g, b, a] = <[u8; 4]>::deserialize(de)?;
        Ok(Color32::from_rgba_premultiplied(r, g, b, a))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    Rectangle,
    Triangle,
    Circle,
}

impl ShapeKind {
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rectangle => "Rectangle",
            ShapeKind::Triangle => "Triangle",
            ShapeKind::Circle => "Circle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartTool {
    Cursor,
    Crosshair,
    VerticalLine,
    HorizontalLine,
    Trendline,
    Channel,
    Fibonacci,
    Text,
    Shape(ShapeKind),
    LongRr,
    ShortRr,
    Measure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl LineStyle {
    pub fn label(self) -> &'static str {
        match self {
            LineStyle::Solid => "Solid",
            LineStyle::Dashed => "Dashed",
            LineStyle::Dotted => "Dotted",
        }
    }
}

fn default_line_width() -> f32 {
    1.6
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChartPoint {
    pub time: i64,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Drawing {
    VerticalLine {
        time: i64,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
    },
    HorizontalLine {
        price: f64,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
        #[serde(default)]
        label: String,
    },
    Trendline {
        a: ChartPoint,
        b: ChartPoint,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
        #[serde(default)]
        label: String,
    },
    Channel {
        a: ChartPoint,
        b: ChartPoint,
        offset_price: f64,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
    },
    Fibonacci {
        a: ChartPoint,
        b: ChartPoint,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
    },
    Text {
        at: ChartPoint,
        text: String,
        #[serde(with = "color32_serde")]
        color: Color32,
    },
    Shape {
        kind: ShapeKind,
        a: ChartPoint,
        b: ChartPoint,
        #[serde(with = "color32_serde")]
        color: Color32,
        #[serde(default = "default_line_width")]
        width: f32,
        #[serde(default)]
        style: LineStyle,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    PanPlot,
    ScalePriceAxis,
    ScaleTimeAxis,
    PositionEntry(u64),
    PositionSl(u64),
    PositionTp(u64),
    RrEntry,
    RrSl,
    RrTp,
    RrLeft,
    RrRight,
    MeasureEnd,
    DrawingB(usize),
    DrawingHandle(usize, u8),
    DrawingMove(usize),
}

pub struct ChartState {
    pub visible_bars: f32,
    /// Offset from the rightmost (current) bar. 0 = latest bar on right edge.
    pub pan_offset: f32,
    /// Vertical zoom factor (1.0 = auto fit). Dragging the price axis adjusts this.
    pub y_scale: f64,
    /// Vertical price pan offset in price units (active when user pans vertically).
    pub y_pan_offset: f64,
    pub auto_follow: bool,
    pub auto_scale_y: bool,
    pub show_grid: bool,
    pub show_delta_cvd: bool,
    pub show_volume_profile: bool,
    pub show_trade_history: bool,
    pub show_footprint: bool,
    pub tool: ChartTool,
    pub last_shape: ShapeKind,
    pub text_draft: String,
    pub drawings: Vec<Drawing>,
    pub rr_plan: Option<RrPlan>,
    pub selected_drawing: Option<usize>,
    /// Right-click context menu state: `(drawing_idx, popup_pos)`
    context_drawing: Option<(usize, Pos2)>,
    /// Last-used drawing defaults (automatically updated when user edits any drawing's properties).
    pub default_draw_color: Color32,
    pub default_line_width: f32,
    pub default_line_style: LineStyle,
    measure_start: Option<(usize, f64)>,
    measure_end: Option<(usize, f64)>,
    active_drag: Option<DragTarget>,
    drag_start_pos: Pos2,
    drag_start_pan_x: f32,
    drag_start_visible: f32,
    drag_start_y_scale: f64,
    drag_start_y_pan: f64,
    drag_price_span_snapshot: f64,
    drag_draw_last_time: i64,
    drag_draw_last_price: f64,
    /// Frozen Y-axis bounds while dragging a position's Entry/SL/TP so the chart doesn't rescale.
    frozen_y_bounds: Option<(f64, f64)>,
    /// Live preview price while dragging a position's Entry/SL/TP (committed only on release).
    pos_drag_price: Option<f64>,
}

impl Default for ChartState {
    fn default() -> Self {
        Self {
            visible_bars: 90.0,
            pan_offset: 0.0,
            y_scale: 1.0,
            y_pan_offset: 0.0,
            auto_follow: true,
            auto_scale_y: true,
            show_grid: true,
            show_delta_cvd: true,
            show_volume_profile: true,
            show_trade_history: true,
            show_footprint: false,
            tool: ChartTool::Cursor,
            last_shape: ShapeKind::Rectangle,
            text_draft: "Note".to_string(),
            drawings: Vec::new(),
            rr_plan: None,
            selected_drawing: None,
            context_drawing: None,
            default_draw_color: DRAW_COLOR,
            default_line_width: 1.6,
            default_line_style: LineStyle::Solid,
            measure_start: None,
            measure_end: None,
            active_drag: None,
            drag_start_pos: Pos2::ZERO,
            drag_start_pan_x: 0.0,
            drag_start_visible: 90.0,
            drag_start_y_scale: 1.0,
            drag_start_y_pan: 0.0,
            drag_price_span_snapshot: 10.0,
            drag_draw_last_time: 0,
            drag_draw_last_price: 0.0,
            frozen_y_bounds: None,
            pos_drag_price: None,
        }
    }
}

impl ChartState {
    pub fn clear_drawings(&mut self) {
        self.drawings.clear();
        self.rr_plan = None;
        self.measure_start = None;
        self.measure_end = None;
    }

    pub fn undo_drawing(&mut self) {
        self.drawings.pop();
    }

    pub fn zoom_in(&mut self) {
        self.visible_bars = (self.visible_bars * 0.85).max(12.0);
    }

    pub fn zoom_out(&mut self) {
        self.visible_bars = (self.visible_bars * 1.18).min(500.0);
    }

    pub fn reset_view(&mut self) {
        self.auto_scale_y = true;
        self.y_scale = 1.0;
        self.y_pan_offset = 0.0;
        self.auto_follow = true;
        self.pan_offset = 0.0;
    }
}

pub struct ChartOutput {
    pub sl_tp_modified: Option<(u64, Option<f64>, Option<f64>)>,
    pub close_position_id: Option<u64>,
    pub rr_plan_changed: bool,
    pub drawings_changed: bool,
}

const BG_COLOR: Color32 = Color32::from_rgb(16, 19, 25);
const GRID_COLOR: Color32 = Color32::from_rgb(30, 35, 45);
const AXIS_TEXT_COLOR: Color32 = Color32::from_rgb(150, 160, 175);
const BULL_COLOR: Color32 = Color32::from_rgb(38, 166, 154);
const BEAR_COLOR: Color32 = Color32::from_rgb(239, 83, 80);
const CROSSHAIR_COLOR: Color32 = Color32::from_rgba_premultiplied(180, 190, 210, 100);
const TP_COLOR: Color32 = Color32::from_rgb(46, 204, 113);
const SL_COLOR: Color32 = Color32::from_rgb(231, 76, 60);
const ENTRY_BUY_COLOR: Color32 = Color32::from_rgb(52, 152, 219);
const ENTRY_SELL_COLOR: Color32 = Color32::from_rgb(243, 156, 18);
const DRAW_COLOR: Color32 = Color32::from_rgb(66, 165, 245);
const FIB_LEVELS: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];

pub fn show_chart(
    ui: &mut Ui,
    state: &mut ChartState,
    bars: &[Bar],
    ticks: &[Tick],
    timeframe: Timeframe,
    specs: &SymbolSpecs,
    positions: &[Position],
    closed_trades: &[ClosedTrade],
    ind_settings: &IndicatorSettings,
    lots: f64,
    balance: f64,
    live_bid: f64,
    live_ask: f64,
) -> ChartOutput {
    let mut output = ChartOutput {
        sl_tp_modified: None,
        close_position_id: None,
        rr_plan_changed: false,
        drawings_changed: false,
    };

    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(available.x.max(200.0), available.y.max(200.0)),
        Sense::click_and_drag(),
    );

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, BG_COLOR);

    if bars.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No tick data loaded. Pull from MT5 or click 'Load Sample'.",
            FontId::proportional(15.0),
            AXIS_TEXT_COLOR,
        );
        return output;
    }

    let price_axis_w = 82.0;
    let time_axis_h = 28.0;
    let content_h = (rect.height() - time_axis_h - 10.0).max(80.0);
    let active_oscs: Vec<&IndicatorInstance> = ind_settings.active_oscillators();
    let max_oscs = if content_h >= 340.0 {
        3.min(active_oscs.len())
    } else if content_h >= 240.0 {
        1.min(active_oscs.len())
    } else {
        0
    };
    let delta_h = if state.show_delta_cvd && content_h >= 210.0 {
        (content_h * 0.19).clamp(58.0, 102.0)
    } else {
        0.0
    };
    let each_osc_h = if max_oscs > 0 {
        ((content_h * 0.40) / max_oscs as f32).clamp(56.0, 96.0)
    } else {
        0.0
    };
    let gap_delta = if delta_h > 0.0 { 4.0 } else { 0.0 };
    let total_osc_h = if max_oscs > 0 {
        max_oscs as f32 * each_osc_h + max_oscs as f32 * 4.0
    } else {
        0.0
    };
    let price_bottom = rect.max.y - time_axis_h - total_osc_h - delta_h - gap_delta;

    let plot_rect = Rect::from_min_max(
        rect.min + Vec2::new(6.0, 10.0),
        Pos2::new(rect.max.x - price_axis_w, price_bottom),
    );
    let delta_rect = if delta_h > 0.0 {
        Some(Rect::from_min_max(
            Pos2::new(plot_rect.min.x, plot_rect.max.y + gap_delta),
            Pos2::new(plot_rect.max.x, plot_rect.max.y + gap_delta + delta_h),
        ))
    } else {
        None
    };
    let mut osc_rects = Vec::with_capacity(max_oscs);
    let mut cur_osc_y = rect.max.y - time_axis_h - max_oscs as f32 * each_osc_h
        - (max_oscs.saturating_sub(1)) as f32 * 4.0;
    for _ in 0..max_oscs {
        osc_rects.push(Rect::from_min_max(
            Pos2::new(plot_rect.min.x, cur_osc_y),
            Pos2::new(plot_rect.max.x, cur_osc_y + each_osc_h),
        ));
        cur_osc_y += each_osc_h + 4.0;
    }
    let price_axis_rect = Rect::from_min_max(
        Pos2::new(plot_rect.max.x, rect.min.y),
        Pos2::new(rect.max.x, plot_rect.max.y),
    );
    let time_axis_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, rect.max.y - time_axis_h),
        Pos2::new(plot_rect.max.x, rect.max.y),
    );

    if plot_rect.width() < 50.0 || plot_rect.height() < 50.0 {
        return output;
    }

    // Cursor hints for axis drag-scaling
    if let Some(hover) = response.hover_pos() {
        if price_axis_rect.contains(hover) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if time_axis_rect.contains(hover) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if state.tool != ChartTool::Cursor {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    // Double-click price or time axis to reset scale
    if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if price_axis_rect.contains(pos) {
                state.auto_scale_y = true;
                state.y_scale = 1.0;
                state.y_pan_offset = 0.0;
            } else if time_axis_rect.contains(pos) {
                state.visible_bars = 90.0;
                state.auto_follow = true;
                state.pan_offset = 0.0;
            }
        }
    }

    // Scroll wheel zoom on plot
    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.5 {
            if scroll_y > 0.0 {
                state.zoom_in();
            } else {
                state.zoom_out();
            }
        }
    }

    if state.auto_follow {
        state.pan_offset = 0.0;
    }

    let visible = state.visible_bars.round().max(10.0) as usize;
    let max_offset = bars.len().saturating_sub(3) as f32;
    state.pan_offset = state.pan_offset.clamp(0.0, max_offset);

    let right_pad_bars = (visible as f32 * 0.14).round() as usize;
    let effective_end = bars
        .len()
        .saturating_sub(state.pan_offset.round() as usize)
        .max(1);
    let total_slots = visible + right_pad_bars;
    let start_idx = effective_end.saturating_sub(visible);
    // Right-align candles against the right-side margin even when bars.len() < visible.
    let lead_empty_slots = visible.saturating_sub(effective_end - start_idx);
    // Include bars extending into the right-side space so panning left never hides candles in blank space.
    let render_end = (effective_end + right_pad_bars).min(bars.len());
    let slice = &bars[start_idx..render_end];
    if slice.is_empty() {
        return output;
    }

    let bar_slot_w = plot_rect.width() / total_slots as f32;
    let body_w = (bar_slot_w * 0.65).clamp(2.0, 18.0);

    // Compute auto price bounds — or keep them frozen while placing/adjusting position SL/TP.
    let (mut min_p, mut max_p) = if let Some(bounds) = state.frozen_y_bounds {
        bounds
    } else {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for b in slice {
            lo = lo.min(b.low);
            hi = hi.max(b.high);
        }
        for pos in positions {
            lo = lo.min(pos.entry_price);
            hi = hi.max(pos.entry_price);
            if let Some(sl) = pos.sl {
                lo = lo.min(sl);
                hi = hi.max(sl);
            }
            if let Some(tp) = pos.tp {
                lo = lo.min(tp);
                hi = hi.max(tp);
            }
        }
        if let Some(rr) = &state.rr_plan {
            lo = lo.min(rr.entry).min(rr.sl).min(rr.tp);
            hi = hi.max(rr.entry).max(rr.sl).max(rr.tp);
        }
        if !lo.is_finite() || !hi.is_finite() {
            return output;
        }
        let base_span = (hi - lo).max(specs.point * 25.0);
        let mid_p = (lo + hi) * 0.5;
        let scaled_span = (base_span * 1.16) / state.y_scale.clamp(0.1, 20.0);
        (
            mid_p - scaled_span * 0.5 + state.y_pan_offset,
            mid_p + scaled_span * 0.5 + state.y_pan_offset,
        )
    };
    let price_span = (max_p - min_p).max(specs.point * 5.0);
    // Re-bind immutable copies for closures
    let _ = (&mut min_p, &mut max_p);
    let min_p = min_p;
    let max_p = max_p;

    let price_to_y = |price: f64| -> f32 {
        let t = ((price - min_p) / price_span) as f32;
        plot_rect.max.y - t * plot_rect.height()
    };
    let y_to_price = |y: f32| -> f64 {
        let t = ((plot_rect.max.y - y) / plot_rect.height()) as f64;
        min_p + t * price_span
    };
    let slot_to_x = |local_idx: usize| -> f32 {
        plot_rect.min.x + (lead_empty_slots as f32 + local_idx as f32 + 0.5) * bar_slot_w
    };
    let time_to_x = |time: i64| -> f32 {
        let first_t = slice[0].time;
        let last_t = slice[slice.len() - 1].time;
        if slice.len() == 1 || last_t == first_t {
            return slot_to_x(0);
        }
        // Binary search closest bar; extrapolate past edges using timeframe average spacing
        match slice.binary_search_by_key(&time, |b| b.time) {
            Ok(i) => slot_to_x(i),
            Err(i) => {
                let avg_dt = ((last_t - first_t) as f64 / (slice.len() - 1) as f64).max(1.0);
                if i == 0 {
                    let delta = (time - first_t) as f64 / avg_dt;
                    slot_to_x(0) + delta as f32 * bar_slot_w
                } else if i >= slice.len() {
                    let delta = (time - last_t) as f64 / avg_dt;
                    slot_to_x(slice.len() - 1) + delta as f32 * bar_slot_w
                } else {
                    let t0 = slice[i - 1].time;
                    let t1 = slice[i].time;
                    let frac = ((time - t0) as f64 / (t1 - t0).max(1) as f64) as f32;
                    slot_to_x(i - 1) + frac * bar_slot_w
                }
            }
        }
    };
    let x_to_abs_idx = |x: f32| -> usize {
        let raw_slot = ((x - plot_rect.min.x) / bar_slot_w).floor() - lead_empty_slots as f32;
        let slot = raw_slot.max(0.0) as usize;
        (start_idx + slot).min(bars.len().saturating_sub(1))
    };
    let x_to_time = |x: f32| -> i64 {
        let abs_i = x_to_abs_idx(x);
        bars[abs_i].time
    };
    let round_price = |p: f64| -> f64 {
        let factor = 10_f64.powi(specs.digits as i32);
        (p * factor).round() / factor
    };

    // Gridlines & price axis
    painter.rect_filled(price_axis_rect, 0.0, Color32::from_rgb(19, 23, 30));
    painter.rect_filled(time_axis_rect, 0.0, Color32::from_rgb(19, 23, 30));

    let h_steps = 7;
    for i in 0..=h_steps {
        let t = i as f32 / h_steps as f32;
        let y = plot_rect.min.y + t * plot_rect.height();
        let price = y_to_price(y);
        if state.show_grid {
            painter.line_segment(
                [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                Stroke::new(1.0, GRID_COLOR),
            );
        }
        painter.text(
            Pos2::new(plot_rect.max.x + 6.0, y),
            Align2::LEFT_CENTER,
            specs.format_price(price),
            FontId::monospace(11.0),
            AXIS_TEXT_COLOR,
        );
    }

    let min_label_px = 96.0;
    let step_idx = ((min_label_px / bar_slot_w).ceil() as usize).max(1);
    for (local_i, bar) in slice.iter().enumerate().step_by(step_idx) {
        let x = slot_to_x(local_i);
        if state.show_grid {
            painter.line_segment(
                [Pos2::new(x, plot_rect.min.y), Pos2::new(x, plot_rect.max.y)],
                Stroke::new(1.0, GRID_COLOR),
            );
            if let Some(dr) = delta_rect {
                painter.line_segment(
                    [Pos2::new(x, dr.min.y), Pos2::new(x, dr.max.y)],
                    Stroke::new(1.0, GRID_COLOR),
                );
            }
        }
        painter.text(
            Pos2::new(x, time_axis_rect.center().y),
            Align2::CENTER_CENTER,
            bar.format_short_time(),
            FontId::monospace(10.0),
            AXIS_TEXT_COLOR,
        );
    }

    painter.line_segment(
        [
            Pos2::new(plot_rect.max.x, rect.min.y),
            Pos2::new(plot_rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(50, 58, 72)),
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x, time_axis_rect.min.y),
            Pos2::new(rect.max.x, time_axis_rect.min.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(50, 58, 72)),
    );

    // Clip candlesticks & drawings to plot_rect
    let plot_painter = painter.with_clip_rect(plot_rect);

    // Visible-range Volume Profile (POC / VAH / VAL) drawn behind candles
    if state.show_volume_profile {
        draw_volume_profile(
            &plot_painter,
            &painter,
            plot_rect,
            slice,
            ticks,
            timeframe,
            specs,
            price_axis_w,
            &price_to_y,
        );
    }

    if state.show_footprint {
        draw_footprint_candles(
            &plot_painter,
            plot_rect,
            slice,
            ticks,
            timeframe,
            specs,
            bar_slot_w,
            price_span,
            &slot_to_x,
            &price_to_y,
        );
    } else {
        for (local_i, bar) in slice.iter().enumerate() {
            let x = slot_to_x(local_i);
            let color = if bar.close >= bar.open {
                BULL_COLOR
            } else {
                BEAR_COLOR
            };
            let y_high = price_to_y(bar.high);
            let y_low = price_to_y(bar.low);
            let y_open = price_to_y(bar.open);
            let y_close = price_to_y(bar.close);
            plot_painter.line_segment(
                [Pos2::new(x, y_high), Pos2::new(x, y_low)],
                Stroke::new(1.2, color),
            );
            let top = y_open.min(y_close);
            let bottom = y_open.max(y_close);
            let body_h = (bottom - top).max(1.5);
            plot_painter.rect_filled(
                Rect::from_min_size(Pos2::new(x - body_w * 0.5, top), Vec2::new(body_w, body_h)),
                0.5,
                color,
            );
        }
    }

    // Statistical price overlays (SMA, EMA, WMA, VWMA, VWAP, BB, Keltner, LSMA, LinRegChannel)
    if ind_settings.has_any_overlay() {
        draw_stat_overlays(
            &plot_painter,
            bars,
            start_idx,
            slice.len(),
            ind_settings,
            &slot_to_x,
            &price_to_y,
        );
    }

    // Live Bid/Ask lines
    let cur_bar = &bars[bars.len() - 1];
    let bid_y = price_to_y(live_bid);
    let ask_y = price_to_y(live_ask);
    draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, bid_y, BULL_COLOR, 1.0);
    draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, ask_y, BEAR_COLOR, 0.8);
    draw_price_badge(
        &painter,
        plot_rect.max.x + 2.0,
        bid_y,
        price_axis_w - 4.0,
        &specs.format_price(live_bid),
        BULL_COLOR,
        Color32::WHITE,
    );

    // Handle interactions
    let pointer_pos = response.interact_pointer_pos().or_else(|| response.hover_pos());

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            state.drag_start_pos = pos;
            state.drag_start_pan_x = state.pan_offset;
            state.drag_start_visible = state.visible_bars;
            state.drag_start_y_scale = state.y_scale;
            state.drag_start_y_pan = state.y_pan_offset;
            state.drag_price_span_snapshot = price_span;

            if price_axis_rect.contains(pos) {
                state.active_drag = Some(DragTarget::ScalePriceAxis);
                state.auto_scale_y = false;
            } else if time_axis_rect.contains(pos) {
                state.active_drag = Some(DragTarget::ScaleTimeAxis);
            } else if plot_rect.contains(pos) {
                match state.tool {
                    ChartTool::Measure => {
                        let anchor = (x_to_abs_idx(pos.x), round_price(y_to_price(pos.y)));
                        state.measure_start = Some(anchor);
                        state.measure_end = Some(anchor);
                        state.active_drag = Some(DragTarget::MeasureEnd);
                    }
                    ChartTool::Trendline => {
                        let pt = ChartPoint {
                            time: x_to_time(pos.x),
                            price: round_price(y_to_price(pos.y)),
                        };
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::Trendline {
                            a: pt.clone(),
                            b: pt,
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                            label: String::new(),
                        });
                        state.selected_drawing = Some(idx);
                        state.active_drag = Some(DragTarget::DrawingB(idx));
                    }
                    ChartTool::Channel => {
                        let pt = ChartPoint {
                            time: x_to_time(pos.x),
                            price: round_price(y_to_price(pos.y)),
                        };
                        let idx = state.drawings.len();
                        let offset = (price_span * 0.12).max(specs.point * 20.0);
                        state.drawings.push(Drawing::Channel {
                            a: pt.clone(),
                            b: pt,
                            offset_price: offset,
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                        });
                        state.selected_drawing = Some(idx);
                        state.active_drag = Some(DragTarget::DrawingB(idx));
                    }
                    ChartTool::Fibonacci => {
                        let pt = ChartPoint {
                            time: x_to_time(pos.x),
                            price: round_price(y_to_price(pos.y)),
                        };
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::Fibonacci {
                            a: pt.clone(),
                            b: pt,
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                        });
                        state.selected_drawing = Some(idx);
                        state.active_drag = Some(DragTarget::DrawingB(idx));
                    }
                    ChartTool::Shape(kind) => {
                        let pt = ChartPoint {
                            time: x_to_time(pos.x),
                            price: round_price(y_to_price(pos.y)),
                        };
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::Shape {
                            kind,
                            a: pt.clone(),
                            b: pt,
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                        });
                        state.selected_drawing = Some(idx);
                        state.active_drag = Some(DragTarget::DrawingB(idx));
                    }
                    _ => {
                        let target = hit_test_drag_target(
                            pos,
                            plot_rect,
                            positions,
                            &state.rr_plan,
                            &state.drawings,
                            &time_to_x,
                            &price_to_y,
                        );
                        match target {
                            Some(DragTarget::DrawingHandle(i, _))
                            | Some(DragTarget::DrawingMove(i)) => {
                                state.selected_drawing = Some(i);
                                state.drag_draw_last_time = x_to_time(pos.x);
                                state.drag_draw_last_price = round_price(y_to_price(pos.y));
                            }
                            Some(
                                DragTarget::PositionEntry(_)
                                | DragTarget::PositionSl(_)
                                | DragTarget::PositionTp(_)
                                | DragTarget::RrEntry
                                | DragTarget::RrSl
                                | DragTarget::RrTp,
                            ) => {
                                state.frozen_y_bounds = Some((min_p, max_p));
                                state.pos_drag_price = Some(round_price(y_to_price(pos.y)));
                            }
                            _ => {}
                        }
                        state.active_drag = target;
                    }
                }
            }
        }
    }

    if response.dragged() {
        if let (Some(drag), Some(pos)) = (state.active_drag, pointer_pos) {
            match drag {
                DragTarget::ScalePriceAxis => {
                    let dy = pos.y - state.drag_start_pos.y;
                    let factor = (1.0 - dy as f64 * 0.008).clamp(0.15, 6.0);
                    state.y_scale = (state.drag_start_y_scale * factor).clamp(0.1, 20.0);
                }
                DragTarget::ScaleTimeAxis => {
                    let dx = pos.x - state.drag_start_pos.x;
                    // Drag left zooms out (more bars); drag right zooms in (fewer bars)
                    let factor = (1.0 - dx * 0.006).clamp(0.25, 4.0);
                    state.visible_bars = (state.drag_start_visible * factor).clamp(12.0, 500.0);
                }
                DragTarget::PanPlot => {
                    let dx = pos.x - state.drag_start_pos.x;
                    let delta_bars = dx / bar_slot_w;
                    let new_offset = (state.drag_start_pan_x + delta_bars).clamp(0.0, max_offset);
                    state.pan_offset = new_offset;
                    state.auto_follow = new_offset < 0.5;

                    let dy = pos.y - state.drag_start_pos.y;
                    if !state.auto_scale_y || dy.abs() > 14.0 {
                        state.auto_scale_y = false;
                        let price_delta =
                            (dy as f64 / plot_rect.height() as f64) * state.drag_price_span_snapshot;
                        state.y_pan_offset = state.drag_start_y_pan + price_delta;
                    }
                }
                DragTarget::PositionEntry(_)
                | DragTarget::PositionSl(_)
                | DragTarget::PositionTp(_) => {
                    state.pos_drag_price = Some(round_price(y_to_price(pos.y)));
                }
                DragTarget::RrEntry => {
                    if let Some(rr) = state.rr_plan.as_mut() {
                        let new_entry = round_price(y_to_price(pos.y));
                        let diff = new_entry - rr.entry;
                        rr.entry = new_entry;
                        rr.sl = round_price(rr.sl + diff);
                        rr.tp = round_price(rr.tp + diff);
                        output.rr_plan_changed = true;
                    }
                }
                DragTarget::RrSl => {
                    if let Some(rr) = state.rr_plan.as_mut() {
                        rr.sl = round_price(y_to_price(pos.y));
                        output.rr_plan_changed = true;
                    }
                }
                DragTarget::RrTp => {
                    if let Some(rr) = state.rr_plan.as_mut() {
                        rr.tp = round_price(y_to_price(pos.y));
                        output.rr_plan_changed = true;
                    }
                }
                DragTarget::RrLeft => {
                    if let Some(rr) = state.rr_plan.as_mut() {
                        let t = x_to_time(pos.x);
                        if t < rr.end_time {
                            rr.start_time = t;
                        }
                    }
                }
                DragTarget::RrRight => {
                    if let Some(rr) = state.rr_plan.as_mut() {
                        let t = x_to_time(pos.x);
                        if t > rr.start_time {
                            rr.end_time = t;
                        }
                    }
                }
                DragTarget::MeasureEnd => {
                    state.measure_end = Some((x_to_abs_idx(pos.x), round_price(y_to_price(pos.y))));
                }
                DragTarget::DrawingB(idx) => {
                    let pt = ChartPoint {
                        time: x_to_time(pos.x),
                        price: round_price(y_to_price(pos.y)),
                    };
                    if let Some(d) = state.drawings.get_mut(idx) {
                        match d {
                            Drawing::Trendline { b, .. }
                            | Drawing::Channel { b, .. }
                            | Drawing::Fibonacci { b, .. }
                            | Drawing::Shape { b, .. } => *b = pt,
                            _ => {}
                        }
                    }
                }
                DragTarget::DrawingMove(idx) => {
                    let cur_t = x_to_time(pos.x);
                    let cur_p = round_price(y_to_price(pos.y));
                    let dt = cur_t - state.drag_draw_last_time;
                    let dp = cur_p - state.drag_draw_last_price;
                    if dt != 0 || dp.abs() > 0.0 {
                        if let Some(d) = state.drawings.get_mut(idx) {
                            match d {
                                Drawing::VerticalLine { time, .. } => *time += dt,
                                Drawing::HorizontalLine { price, .. } => {
                                    *price = round_price(*price + dp)
                                }
                                Drawing::Text { at, .. } => {
                                    at.time += dt;
                                    at.price = round_price(at.price + dp);
                                }
                                Drawing::Trendline { a, b, .. }
                                | Drawing::Channel { a, b, .. }
                                | Drawing::Fibonacci { a, b, .. }
                                | Drawing::Shape { a, b, .. } => {
                                    a.time += dt;
                                    a.price = round_price(a.price + dp);
                                    b.time += dt;
                                    b.price = round_price(b.price + dp);
                                }
                            }
                        }
                        state.drag_draw_last_time = cur_t;
                        state.drag_draw_last_price = cur_p;
                    }
                }
                DragTarget::DrawingHandle(idx, handle) => {
                    let pt = ChartPoint {
                        time: x_to_time(pos.x),
                        price: round_price(y_to_price(pos.y)),
                    };
                    if let Some(d) = state.drawings.get_mut(idx) {
                        match d {
                            Drawing::VerticalLine { time, .. } => *time = pt.time,
                            Drawing::HorizontalLine { price, .. } => *price = pt.price,
                            Drawing::Text { at, .. } => *at = pt,
                            Drawing::Trendline { a, b, .. }
                            | Drawing::Fibonacci { a, b, .. }
                            | Drawing::Shape { a, b, .. } => {
                                if handle == 0 {
                                    *a = pt;
                                } else {
                                    *b = pt;
                                }
                            }
                            Drawing::Channel {
                                a,
                                b,
                                offset_price,
                                ..
                            } => match handle {
                                0 => *a = pt,
                                1 => *b = pt,
                                _ => *offset_price = round_price(pt.price - a.price),
                            },
                        }
                    }
                }
            }
        }
    }

    if response.drag_stopped() {
        // Commit position SL/TP only once the user releases the mouse button.
        if let (Some(drag), Some(drop_px)) = (state.active_drag, state.pos_drag_price) {
            match drag {
                DragTarget::PositionEntry(id) => {
                    if let Some(p) = positions.iter().find(|p| p.id == id) {
                        let diff = drop_px - p.entry_price;
                        if diff.abs() > specs.point * 2.0 {
                            let is_tp = match p.side {
                                OrderSide::Buy => diff > 0.0,
                                OrderSide::Sell => diff < 0.0,
                            };
                            if is_tp {
                                output.sl_tp_modified = Some((id, p.sl, Some(drop_px)));
                            } else {
                                output.sl_tp_modified = Some((id, Some(drop_px), p.tp));
                            }
                        }
                    }
                }
                DragTarget::PositionSl(id) => {
                    if let Some(p) = positions.iter().find(|p| p.id == id) {
                        let diff = drop_px - p.entry_price;
                        if diff.abs() > specs.point * 2.0 {
                            let is_tp = match p.side {
                                OrderSide::Buy => diff > 0.0,
                                OrderSide::Sell => diff < 0.0,
                            };
                            if is_tp {
                                // Dragged existing SL to TP side -> replace TP, remove old SL
                                output.sl_tp_modified = Some((id, None, Some(drop_px)));
                            } else {
                                output.sl_tp_modified = Some((id, Some(drop_px), p.tp));
                            }
                        }
                    }
                }
                DragTarget::PositionTp(id) => {
                    if let Some(p) = positions.iter().find(|p| p.id == id) {
                        let diff = drop_px - p.entry_price;
                        if diff.abs() > specs.point * 2.0 {
                            let is_tp = match p.side {
                                OrderSide::Buy => diff > 0.0,
                                OrderSide::Sell => diff < 0.0,
                            };
                            if is_tp {
                                output.sl_tp_modified = Some((id, p.sl, Some(drop_px)));
                            } else {
                                // Dragged existing TP to SL side -> replace SL, remove old TP
                                output.sl_tp_modified = Some((id, Some(drop_px), None));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if matches!(
            state.active_drag,
            Some(
                DragTarget::DrawingB(_)
                    | DragTarget::DrawingHandle(_, _)
                    | DragTarget::DrawingMove(_)
                    | DragTarget::RrEntry
                    | DragTarget::RrSl
                    | DragTarget::RrTp
                    | DragTarget::RrLeft
                    | DragTarget::RrRight
            )
        ) {
            output.drawings_changed = true;
        }
        if matches!(state.active_drag, Some(DragTarget::DrawingB(_))) {
            state.tool = ChartTool::Cursor;
        }
        state.active_drag = None;
        state.frozen_y_bounds = None;
        state.pos_drag_price = None;
    }

    // Single-click placement tools
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if plot_rect.contains(pos) {
                let default_dist = (price_span * 0.14).max(specs.point * 100.0);
                match state.tool {
                    ChartTool::VerticalLine => {
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::VerticalLine {
                            time: x_to_time(pos.x),
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                        });
                        state.selected_drawing = Some(idx);
                        output.drawings_changed = true;
                        state.tool = ChartTool::Cursor;
                    }
                    ChartTool::HorizontalLine => {
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::HorizontalLine {
                            price: round_price(y_to_price(pos.y)),
                            color: state.default_draw_color,
                            width: state.default_line_width,
                            style: state.default_line_style,
                            label: String::new(),
                        });
                        state.selected_drawing = Some(idx);
                        output.drawings_changed = true;
                        state.tool = ChartTool::Cursor;
                    }
                    ChartTool::Text => {
                        let label = if state.text_draft.trim().is_empty() {
                            "Note".to_string()
                        } else {
                            state.text_draft.trim().to_string()
                        };
                        let idx = state.drawings.len();
                        state.drawings.push(Drawing::Text {
                            at: ChartPoint {
                                time: x_to_time(pos.x),
                                price: round_price(y_to_price(pos.y)),
                            },
                            text: label,
                            color: state.default_draw_color,
                        });
                        state.selected_drawing = Some(idx);
                        output.drawings_changed = true;
                        state.tool = ChartTool::Cursor;
                    }
                    ChartTool::LongRr => {
                        let entry = round_price(y_to_price(pos.y));
                        let start_time = x_to_time(pos.x);
                        let end_time = start_time + timeframe.seconds() * 14;
                        state.rr_plan = Some(RrPlan {
                            side: OrderSide::Buy,
                            start_time,
                            end_time,
                            entry,
                            sl: round_price(entry - default_dist),
                            tp: round_price(entry + default_dist * 2.0),
                        });
                        output.rr_plan_changed = true;
                        output.drawings_changed = true;
                        state.tool = ChartTool::Cursor;
                    }
                    ChartTool::ShortRr => {
                        let entry = round_price(y_to_price(pos.y));
                        let start_time = x_to_time(pos.x);
                        let end_time = start_time + timeframe.seconds() * 14;
                        state.rr_plan = Some(RrPlan {
                            side: OrderSide::Sell,
                            start_time,
                            end_time,
                            entry,
                            sl: round_price(entry + default_dist),
                            tp: round_price(entry - default_dist * 2.0),
                        });
                        output.rr_plan_changed = true;
                        output.drawings_changed = true;
                        state.tool = ChartTool::Cursor;
                    }
                    _ => {}
                }
            }
        }
    }

    // Right-click a drawing to open its Properties popup
    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(hit_idx) = state
                .drawings
                .iter()
                .enumerate()
                .rev()
                .find(|(_, d)| is_drawing_hovered(d, pos, plot_rect, &time_to_x, &price_to_y))
                .map(|(i, _)| i)
            {
                state.selected_drawing = Some(hit_idx);
                state.context_drawing = Some((hit_idx, pos));
            } else {
                state.context_drawing = None;
            }
        }
    }

    // Left-click selects a drawing (or clears selection when clicking empty plot)
    if response.clicked() && state.tool == ChartTool::Cursor {
        if let Some(pos) = response.interact_pointer_pos() {
            if plot_rect.contains(pos) {
                state.selected_drawing = state
                    .drawings
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, d)| is_drawing_hovered(d, pos, plot_rect, &time_to_x, &price_to_y))
                    .map(|(i, _)| i);
            }
        }
    }

    // Keyboard: Delete/Backspace deletes selected drawing; Arrow keys nudge it
    if state.context_drawing.is_none() && !ui.ctx().wants_keyboard_input() {
        if let Some(sel) = state.selected_drawing {
            if sel < state.drawings.len() {
                let delete_pressed = ui.input(|i| {
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)
                });
                if delete_pressed {
                    state.drawings.remove(sel);
                    state.selected_drawing = None;
                    output.drawings_changed = true;
                } else {
                    let dt = if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                        timeframe.seconds()
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                        -timeframe.seconds()
                    } else {
                        0
                    };
                    let step_p = (price_span * 0.015).max(specs.point * 5.0);
                    let dp = if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        step_p
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        -step_p
                    } else {
                        0.0
                    };
                    if dt != 0 || dp != 0.0 {
                        let d = &mut state.drawings[sel];
                        match d {
                            Drawing::VerticalLine { time, .. } => *time += dt,
                            Drawing::HorizontalLine { price, .. } => {
                                *price = round_price(*price + dp)
                            }
                            Drawing::Text { at, .. } => {
                                at.time += dt;
                                at.price = round_price(at.price + dp);
                            }
                            Drawing::Trendline { a, b, .. }
                            | Drawing::Channel { a, b, .. }
                            | Drawing::Fibonacci { a, b, .. }
                            | Drawing::Shape { a, b, .. } => {
                                a.time += dt;
                                a.price = round_price(a.price + dp);
                                b.time += dt;
                                b.price = round_price(b.price + dp);
                            }
                        }
                        output.drawings_changed = true;
                    }
                }
            } else {
                state.selected_drawing = None;
            }
        }
    }

    // Render user drawings (anchor dots appear ONLY while hovering/dragging; no dots on V/H lines)
    let hover_for_draw = response.hover_pos();
    for (idx, d) in state.drawings.iter().enumerate() {
        let is_dragged = matches!(
            state.active_drag,
            Some(DragTarget::DrawingB(i) | DragTarget::DrawingHandle(i, _) | DragTarget::DrawingMove(i))
                if i == idx
        );
        let is_selected = state.selected_drawing == Some(idx);
        let is_hovered = is_dragged
            || is_selected
            || hover_for_draw.is_some_and(|hp| {
                is_drawing_hovered(d, hp, plot_rect, &time_to_x, &price_to_y)
            });

        match d {
            Drawing::VerticalLine {
                time,
                color,
                width,
                style,
            } => {
                let x = time_to_x(*time);
                let w = if is_selected { *width + 0.8 } else { *width };
                draw_styled_segment(
                    &plot_painter,
                    Pos2::new(x, plot_rect.min.y),
                    Pos2::new(x, plot_rect.max.y),
                    *color,
                    w,
                    *style,
                );
            }
            Drawing::HorizontalLine {
                price,
                color,
                width,
                style,
                label,
            } => {
                let y = price_to_y(*price);
                let w = if is_selected { *width + 0.8 } else { *width };
                draw_styled_segment(
                    &plot_painter,
                    Pos2::new(plot_rect.min.x, y),
                    Pos2::new(plot_rect.max.x, y),
                    *color,
                    w,
                    *style,
                );
                if !label.is_empty() {
                    plot_painter.text(
                        Pos2::new(plot_rect.min.x + 8.0, y - 3.0),
                        Align2::LEFT_BOTTOM,
                        label,
                        FontId::proportional(11.5),
                        *color,
                    );
                }
                draw_price_badge(
                    &painter,
                    plot_rect.max.x + 2.0,
                    y,
                    price_axis_w - 4.0,
                    &specs.format_price(*price),
                    *color,
                    Color32::WHITE,
                );
            }
            Drawing::Trendline {
                a,
                b,
                color,
                width,
                style,
                label,
            } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                let w = if is_selected { *width + 0.8 } else { *width };
                draw_styled_segment(&plot_painter, p1, p2, *color, w, *style);
                if !label.is_empty() {
                    let mid = Pos2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5 - 8.0);
                    plot_painter.text(
                        mid,
                        Align2::CENTER_BOTTOM,
                        label,
                        FontId::proportional(11.5),
                        *color,
                    );
                }
                if is_hovered {
                    plot_painter.circle(p1, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                    plot_painter.circle(p2, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                }
            }
            Drawing::Channel {
                a,
                b,
                offset_price,
                color,
                width,
                style,
            } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                let p1o = Pos2::new(p1.x, price_to_y(a.price + offset_price));
                let p2o = Pos2::new(p2.x, price_to_y(b.price + offset_price));
                let w = if is_selected { *width + 0.8 } else { *width };
                plot_painter.add(Shape::convex_polygon(
                    vec![p1, p2, p2o, p1o],
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22),
                    Stroke::NONE,
                ));
                draw_styled_segment(&plot_painter, p1, p2, *color, w, *style);
                draw_styled_segment(&plot_painter, p1o, p2o, *color, w, *style);
                if is_hovered {
                    plot_painter.circle(p1, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                    plot_painter.circle(p2, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                    plot_painter.circle(p1o, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                }
            }
            Drawing::Fibonacci {
                a,
                b,
                color,
                width,
                style,
            } => {
                let x1 = time_to_x(a.time);
                let x2 = time_to_x(b.time).max(x1 + 60.0);
                let range = b.price - a.price;
                for &lvl in &FIB_LEVELS {
                    let price = b.price - range * lvl;
                    let y = price_to_y(price);
                    let alpha = if (lvl - 0.5).abs() < 0.01 || (lvl - 0.618).abs() < 0.01 {
                        220
                    } else {
                        145
                    };
                    let col =
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
                    draw_styled_segment(
                        &plot_painter,
                        Pos2::new(x1.min(x2), y),
                        Pos2::new(x1.max(x2), y),
                        col,
                        if is_selected { *width } else { (*width * 0.75).max(1.0) },
                        *style,
                    );
                    plot_painter.text(
                        Pos2::new(x1.min(x2) + 4.0, y - 2.0),
                        Align2::LEFT_BOTTOM,
                        format!("{:.1}%  {}", lvl * 100.0, specs.format_price(price)),
                        FontId::monospace(10.0),
                        col,
                    );
                }
                if is_hovered {
                    let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                    let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                    plot_painter.circle(p1, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                    plot_painter.circle(p2, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                }
            }
            Drawing::Text { at, text, color } => {
                let p = Pos2::new(time_to_x(at.time), price_to_y(at.price));
                plot_painter.text(
                    p,
                    Align2::LEFT_CENTER,
                    text,
                    FontId::proportional(13.0),
                    *color,
                );
                if is_hovered {
                    plot_painter.circle(
                        p + Vec2::new(-7.0, 0.0),
                        3.5,
                        BG_COLOR,
                        Stroke::new(1.4, *color),
                    );
                }
            }
            Drawing::Shape {
                kind,
                a,
                b,
                color,
                width,
                style: _,
            } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                let s_rect = Rect::from_two_pos(p1, p2);
                let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30);
                let w = if is_selected { *width + 0.8 } else { *width };
                let stroke = Stroke::new(w, *color);
                match kind {
                    ShapeKind::Rectangle => {
                        plot_painter.rect_filled(s_rect, 1.0, fill);
                        plot_painter.rect_stroke(s_rect, 1.0, stroke);
                    }
                    ShapeKind::Triangle => {
                        let pts = vec![
                            Pos2::new(s_rect.center().x, s_rect.top()),
                            s_rect.right_bottom(),
                            s_rect.left_bottom(),
                        ];
                        plot_painter.add(Shape::convex_polygon(pts, fill, stroke));
                    }
                    ShapeKind::Circle => {
                        let r = (s_rect.width().max(s_rect.height()) * 0.5).max(4.0);
                        plot_painter.circle(s_rect.center(), r, fill, stroke);
                    }
                }
                if is_hovered {
                    plot_painter.circle(p1, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                    plot_painter.circle(p2, 4.0, BG_COLOR, Stroke::new(1.5, *color));
                }
            }
        }
    }

    // Right-click Drawing Properties popup (last edited values become new defaults)
    if let Some((ctx_idx, ctx_pos)) = state.context_drawing {
        if ctx_idx < state.drawings.len() {
            let popup_id = ui.make_persistent_id("drawing_props_popup");
            let mut close_popup = false;
            let mut delete_it = false;
            let area_resp = egui::Area::new(popup_id)
                .order(egui::Order::Foreground)
                .fixed_pos(ctx_pos)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(190.0);
                        ui.strong("Drawing Properties");
                        ui.separator();
                        let d = &mut state.drawings[ctx_idx];
                        let mut changed = false;

                        // Color presets
                        let palette = [
                            Color32::from_rgb(66, 165, 245),
                            Color32::from_rgb(241, 196, 15),
                            Color32::from_rgb(46, 204, 113),
                            Color32::from_rgb(231, 76, 60),
                            Color32::from_rgb(186, 104, 200),
                            Color32::WHITE,
                        ];
                        ui.horizontal(|ui| {
                            ui.label("Color:");
                            for c in palette {
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                ui.painter().rect_filled(r, 3.0, c);
                                if resp.clicked() {
                                    match d {
                                        Drawing::VerticalLine { color, .. }
                                        | Drawing::HorizontalLine { color, .. }
                                        | Drawing::Trendline { color, .. }
                                        | Drawing::Channel { color, .. }
                                        | Drawing::Fibonacci { color, .. }
                                        | Drawing::Text { color, .. }
                                        | Drawing::Shape { color, .. } => *color = c,
                                    }
                                    state.default_draw_color = c;
                                    changed = true;
                                }
                            }
                        });

                        // Line width & style (for non-Text drawings)
                        match d {
                            Drawing::VerticalLine { width, style, .. }
                            | Drawing::HorizontalLine { width, style, .. }
                            | Drawing::Trendline { width, style, .. }
                            | Drawing::Channel { width, style, .. }
                            | Drawing::Fibonacci { width, style, .. }
                            | Drawing::Shape { width, style, .. } => {
                                ui.horizontal(|ui| {
                                    ui.label("Width:");
                                    if ui
                                        .add(egui::Slider::new(width, 0.8..=5.0).step_by(0.2))
                                        .changed()
                                    {
                                        state.default_line_width = *width;
                                        changed = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Style:");
                                    for st in [
                                        LineStyle::Solid,
                                        LineStyle::Dashed,
                                        LineStyle::Dotted,
                                    ] {
                                        if ui.selectable_label(*style == st, st.label()).clicked() {
                                            *style = st;
                                            state.default_line_style = st;
                                            changed = true;
                                        }
                                    }
                                });
                            }
                            Drawing::Text { text, .. } => {
                                ui.horizontal(|ui| {
                                    ui.label("Text:");
                                    if ui.text_edit_singleline(text).changed() {
                                        changed = true;
                                    }
                                });
                            }
                        }

                        // Optional label text for Trendline / HorizontalLine
                        match d {
                            Drawing::Trendline { label, .. }
                            | Drawing::HorizontalLine { label, .. } => {
                                ui.horizontal(|ui| {
                                    ui.label("Label:");
                                    if ui.text_edit_singleline(label).changed() {
                                        changed = true;
                                    }
                                });
                            }
                            _ => {}
                        }

                        if changed {
                            output.drawings_changed = true;
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new("Delete").color(SL_COLOR))
                                .clicked()
                            {
                                delete_it = true;
                                close_popup = true;
                            }
                            if ui.small_button("Close").clicked() {
                                close_popup = true;
                            }
                        });
                    });
                });

            if delete_it {
                state.drawings.remove(ctx_idx);
                state.selected_drawing = None;
                output.drawings_changed = true;
            }
            if close_popup
                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                || (ui.input(|i| i.pointer.any_click())
                    && !area_resp.response.hovered()
                    && !response.secondary_clicked())
            {
                state.context_drawing = None;
            }
        } else {
            state.context_drawing = None;
        }
    }

    // Active RR planning tool — anchored strictly to (start_time..end_time, entry/sl/tp)
    if let Some(rr) = &state.rr_plan {
        let box_left = time_to_x(rr.start_time);
        let box_right = time_to_x(rr.end_time).max(box_left + 24.0);
        let y_entry = price_to_y(rr.entry);
        let y_sl = price_to_y(rr.sl);
        let y_tp = price_to_y(rr.tp);

        let tp_rect = Rect::from_min_max(
            Pos2::new(box_left, y_entry.min(y_tp)),
            Pos2::new(box_right, y_entry.max(y_tp)),
        );
        let sl_rect = Rect::from_min_max(
            Pos2::new(box_left, y_entry.min(y_sl)),
            Pos2::new(box_right, y_entry.max(y_sl)),
        );
        let full_rr_rect = tp_rect.union(sl_rect).expand(8.0);
        let rr_hovered = matches!(
            state.active_drag,
            Some(
                DragTarget::RrEntry
                    | DragTarget::RrSl
                    | DragTarget::RrTp
                    | DragTarget::RrLeft
                    | DragTarget::RrRight
            )
        ) || hover_for_draw.is_some_and(|hp| full_rr_rect.contains(hp));

        plot_painter.rect_filled(tp_rect, 2.0, Color32::from_rgba_unmultiplied(46, 204, 113, 42));
        plot_painter.rect_stroke(tp_rect, 2.0, Stroke::new(1.0, TP_COLOR));
        plot_painter.rect_filled(sl_rect, 2.0, Color32::from_rgba_unmultiplied(231, 76, 60, 42));
        plot_painter.rect_stroke(sl_rect, 2.0, Stroke::new(1.0, SL_COLOR));
        plot_painter.line_segment(
            [Pos2::new(box_left, y_entry), Pos2::new(box_right, y_entry)],
            Stroke::new(1.6, Color32::from_rgb(220, 230, 245)),
        );

        let risk_usd = rr.risk_amount(specs, lots);
        let reward_usd = rr.reward_amount(specs, lots);
        let risk_pct = if balance > 0.0 {
            risk_usd / balance * 100.0
        } else {
            0.0
        };
        let rr_ratio = rr
            .risk_reward()
            .map(|r| format!("1:{:.2}", r))
            .unwrap_or_else(|| "n/a".to_string());

        plot_painter.text(
            Pos2::new(box_left + 8.0, y_tp + if y_tp < y_entry { 12.0 } else { -12.0 }),
            Align2::LEFT_CENTER,
            format!("TP {} (+${:.2})", specs.format_price(rr.tp), reward_usd),
            FontId::monospace(11.0),
            TP_COLOR,
        );
        plot_painter.text(
            Pos2::new(box_left + 8.0, y_sl + if y_sl > y_entry { -12.0 } else { 12.0 }),
            Align2::LEFT_CENTER,
            format!(
                "SL {} (-${:.2} / {:.2}%)",
                specs.format_price(rr.sl),
                risk_usd,
                risk_pct
            ),
            FontId::monospace(11.0),
            SL_COLOR,
        );
        plot_painter.text(
            Pos2::new(box_left + 8.0, y_entry - 10.0),
            Align2::LEFT_CENTER,
            format!(
                "{} PLAN  {}  R:R {}",
                rr.side.label(),
                specs.format_price(rr.entry),
                rr_ratio
            ),
            FontId::monospace(11.0),
            Color32::WHITE,
        );

        if rr_hovered {
            for (y, col) in [(y_tp, TP_COLOR), (y_entry, Color32::WHITE), (y_sl, SL_COLOR)] {
                plot_painter.circle(Pos2::new(box_left, y), 4.5, BG_COLOR, Stroke::new(1.5, col));
            }
            plot_painter.circle(Pos2::new(box_right, y_entry), 4.5, BG_COLOR, Stroke::new(1.5, Color32::WHITE));
        }
    }

    // Open positions (Entry, close 'x' button, draggable SL, draggable TP)
    let mut hovering_close_btn = false;
    let mut hovering_pos_line = false;
    let hover_pos = response.hover_pos();
    let click_pos = if response.clicked() {
        response.interact_pointer_pos()
    } else {
        None
    };

    for pos in positions {
        let entry_color = match pos.side {
            OrderSide::Buy => ENTRY_BUY_COLOR,
            OrderSide::Sell => ENTRY_SELL_COLOR,
        };
        let exit_px = match pos.side {
            OrderSide::Buy => live_bid,
            OrderSide::Sell => live_ask,
        };
        let y_entry = price_to_y(pos.entry_price);
        let float_pnl = specs.pnl(pos.side, pos.lots, pos.entry_price, exit_px);
        plot_painter.line_segment(
            [Pos2::new(plot_rect.min.x, y_entry), Pos2::new(plot_rect.max.x, y_entry)],
            Stroke::new(1.5, entry_color),
        );
        let label = format!("#{} {} {:.2}  {:+.2}", pos.id, pos.side.label(), pos.lots, float_pnl);
        let pill_rect = draw_tag_pill(
            &plot_painter,
            Pos2::new(plot_rect.min.x + 8.0, y_entry - 10.0),
            &label,
            entry_color,
        );

        let close_rect = Rect::from_min_size(
            Pos2::new(pill_rect.max.x + 2.0, pill_rect.min.y),
            Vec2::new(18.0, pill_rect.height()),
        );
        let is_close_hovered = hover_pos.is_some_and(|p| close_rect.contains(p));
        if is_close_hovered {
            hovering_close_btn = true;
        }
        let close_bg = if is_close_hovered {
            SL_COLOR
        } else {
            Color32::from_rgba_unmultiplied(16, 19, 25, 225)
        };
        let close_fg = if is_close_hovered {
            Color32::WHITE
        } else {
            entry_color
        };
        plot_painter.rect_filled(close_rect, 3.0, close_bg);
        plot_painter.rect_stroke(close_rect, 3.0, Stroke::new(1.0, if is_close_hovered { SL_COLOR } else { entry_color }));
        let xc = close_rect.center();
        let xr = 3.5;
        plot_painter.line_segment(
            [Pos2::new(xc.x - xr, xc.y - xr), Pos2::new(xc.x + xr, xc.y + xr)],
            Stroke::new(1.4, close_fg),
        );
        plot_painter.line_segment(
            [Pos2::new(xc.x + xr, xc.y - xr), Pos2::new(xc.x - xr, xc.y + xr)],
            Stroke::new(1.4, close_fg),
        );

        if let Some(cp) = click_pos {
            if close_rect.contains(cp) {
                output.close_position_id = Some(pos.id);
            }
        }

        if let Some(hp) = hover_pos {
            if plot_rect.contains(hp) && !is_close_hovered {
                if (hp.y - y_entry).abs() <= 7.0 {
                    hovering_pos_line = true;
                }
            }
        }

        let hide_sl = matches!(state.active_drag, Some(DragTarget::PositionSl(id)) if id == pos.id);
        let hide_tp = matches!(state.active_drag, Some(DragTarget::PositionTp(id)) if id == pos.id);

        if let Some(sl) = pos.sl.filter(|_| !hide_sl) {
            let y_sl = price_to_y(sl);
            let sl_pnl = specs.pnl(pos.side, pos.lots, pos.entry_price, sl);
            draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, y_sl, SL_COLOR, 1.3);
            draw_tag_pill(
                &plot_painter,
                Pos2::new(plot_rect.min.x + 8.0, y_sl - 10.0),
                &format!("SL #{} ({:+.2})", pos.id, sl_pnl),
                SL_COLOR,
            );
            draw_price_badge(
                &painter,
                plot_rect.max.x + 2.0,
                y_sl,
                price_axis_w - 4.0,
                &specs.format_price(sl),
                SL_COLOR,
                Color32::WHITE,
            );
            if let Some(hp) = hover_pos {
                if plot_rect.contains(hp) && (hp.y - y_sl).abs() <= 7.0 {
                    hovering_pos_line = true;
                }
            }
        }

        if let Some(tp) = pos.tp.filter(|_| !hide_tp) {
            let y_tp = price_to_y(tp);
            let tp_pnl = specs.pnl(pos.side, pos.lots, pos.entry_price, tp);
            draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, y_tp, TP_COLOR, 1.3);
            draw_tag_pill(
                &plot_painter,
                Pos2::new(plot_rect.min.x + 8.0, y_tp - 10.0),
                &format!("TP #{} ({:+.2})", pos.id, tp_pnl),
                TP_COLOR,
            );
            draw_price_badge(
                &painter,
                plot_rect.max.x + 2.0,
                y_tp,
                price_axis_w - 4.0,
                &specs.format_price(tp),
                TP_COLOR,
                Color32::BLACK,
            );
            if let Some(hp) = hover_pos {
                if plot_rect.contains(hp) && (hp.y - y_tp).abs() <= 7.0 {
                    hovering_pos_line = true;
                }
            }
        }

        // Single live preview line while dragging Entry / SL / TP (committed only on release).
        let is_dragging_this = matches!(
            state.active_drag,
            Some(DragTarget::PositionEntry(id) | DragTarget::PositionSl(id) | DragTarget::PositionTp(id))
                if id == pos.id
        );
        if is_dragging_this {
            if let Some(preview_px) = state.pos_drag_price {
                let diff = preview_px - pos.entry_price;
                if diff.abs() > specs.point * 2.0 {
                    let is_tp = match pos.side {
                        OrderSide::Buy => diff > 0.0,
                        OrderSide::Sell => diff < 0.0,
                    };
                    let (col, fg, kind) = if is_tp {
                        (TP_COLOR, Color32::BLACK, "TP")
                    } else {
                        (SL_COLOR, Color32::WHITE, "SL")
                    };
                    let py = price_to_y(preview_px);
                    let est_pnl = specs.pnl(pos.side, pos.lots, pos.entry_price, preview_px);
                    draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, py, col, 1.6);
                    draw_tag_pill(
                        &plot_painter,
                        Pos2::new(plot_rect.min.x + 8.0, py - 10.0),
                        &format!("{} #{} ({:+.2})", kind, pos.id, est_pnl),
                        col,
                    );
                    draw_price_badge(
                        &painter,
                        plot_rect.max.x + 2.0,
                        py,
                        price_axis_w - 4.0,
                        &specs.format_price(preview_px),
                        col,
                        fg,
                    );
                }
            }
        }
    }

    if hovering_close_btn {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    } else if hovering_pos_line
        || matches!(
            state.active_drag,
            Some(DragTarget::PositionEntry(_) | DragTarget::PositionSl(_) | DragTarget::PositionTp(_))
        )
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }

    // Closed trade history markers directly on the chart (toggleable via 'Trades')
    if state.show_trade_history && !closed_trades.is_empty() {
        let first_t = slice[0].time;
        let last_t = slice[slice.len() - 1].time + timeframe.seconds();
        for tr in closed_trades {
            // Skip trades completely outside the visible time span
            if tr.close_time < first_t || tr.open_time > last_t {
                continue;
            }
            let p_open = Pos2::new(time_to_x(tr.open_time), price_to_y(tr.entry_price));
            let p_close = Pos2::new(time_to_x(tr.close_time), price_to_y(tr.exit_price));
            let pnl_col = if tr.pnl >= 0.0 { TP_COLOR } else { SL_COLOR };
            let entry_col = match tr.side {
                OrderSide::Buy => ENTRY_BUY_COLOR,
                OrderSide::Sell => ENTRY_SELL_COLOR,
            };

            // Dashed connector between entry and exit
            draw_dashed_segment(&plot_painter, p_open, p_close, Color32::from_rgba_unmultiplied(pnl_col.r(), pnl_col.g(), pnl_col.b(), 170), 1.3);

            // Entry triangle (up for BUY, down for SELL)
            let tri = match tr.side {
                OrderSide::Buy => vec![
                    Pos2::new(p_open.x, p_open.y - 6.0),
                    Pos2::new(p_open.x - 5.0, p_open.y + 4.0),
                    Pos2::new(p_open.x + 5.0, p_open.y + 4.0),
                ],
                OrderSide::Sell => vec![
                    Pos2::new(p_open.x, p_open.y + 6.0),
                    Pos2::new(p_open.x - 5.0, p_open.y - 4.0),
                    Pos2::new(p_open.x + 5.0, p_open.y - 4.0),
                ],
            };
            plot_painter.add(Shape::convex_polygon(
                tri,
                entry_col,
                Stroke::new(1.0, Color32::WHITE),
            ));

            // Exit dot & compact PnL tag
            plot_painter.circle(
                p_close,
                4.2,
                pnl_col,
                Stroke::new(1.0, Color32::from_rgb(16, 19, 25)),
            );
            let label = format!("#{} {:+.2} {}", tr.id, tr.pnl, tr.reason.label());
            let tag_y = if tr.pnl >= 0.0 {
                p_close.y - 19.0
            } else {
                p_close.y + 6.0
            };
            draw_tag_pill(&plot_painter, Pos2::new(p_close.x + 6.0, tag_y), &label, pnl_col);
        }
    }

    // Measure overlay
    if let (Some((i1, p1)), Some((i2, p2))) = (state.measure_start, state.measure_end) {
        let local1 = i1 as isize - start_idx as isize;
        let local2 = i2 as isize - start_idx as isize;
        let x1 = (plot_rect.min.x + (lead_empty_slots as f32 + local1 as f32 + 0.5) * bar_slot_w)
            .clamp(plot_rect.min.x, plot_rect.max.x);
        let x2 = (plot_rect.min.x + (lead_empty_slots as f32 + local2 as f32 + 0.5) * bar_slot_w)
            .clamp(plot_rect.min.x, plot_rect.max.x);
        let y1 = price_to_y(p1);
        let y2 = price_to_y(p2);
        let m_rect = Rect::from_two_pos(Pos2::new(x1, y1), Pos2::new(x2, y2));
        let col = if p2 >= p1 { BULL_COLOR } else { BEAR_COLOR };
        plot_painter.rect_filled(
            m_rect,
            2.0,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 35),
        );
        plot_painter.rect_stroke(m_rect, 2.0, Stroke::new(1.0, col));
        let diff = p2 - p1;
        let points = (diff / specs.point).round();
        let bars_count = i1.abs_diff(i2);
        let pct = if p1.abs() > f64::EPSILON {
            diff / p1 * 100.0
        } else {
            0.0
        };
        draw_tag_pill(
            &plot_painter,
            Pos2::new(m_rect.center().x - 65.0, m_rect.top() - 16.0),
            &format!(
                "{:+.*} ({:+.0} pts, {:.2}%, {} bars)",
                specs.digits as usize, diff, points, pct, bars_count
            ),
            col,
        );
    }

    // Crosshair & legend
    let mut legend_bar = cur_bar;
    let mut hover_x_line: Option<f32> = None;
    if let Some(hover) = response.hover_pos() {
        if plot_rect.contains(hover) {
            let abs_i = x_to_abs_idx(hover.x);
            legend_bar = &bars[abs_i];
            hover_x_line = Some(hover.x);
            let hover_price = y_to_price(hover.y);
            let show_cross = state.tool == ChartTool::Crosshair
                || state.tool == ChartTool::Cursor
                || state.tool == ChartTool::HorizontalLine
                || state.tool == ChartTool::VerticalLine;
            if show_cross {
                plot_painter.line_segment(
                    [Pos2::new(plot_rect.min.x, hover.y), Pos2::new(plot_rect.max.x, hover.y)],
                    Stroke::new(1.0, CROSSHAIR_COLOR),
                );
                plot_painter.line_segment(
                    [Pos2::new(hover.x, plot_rect.min.y), Pos2::new(hover.x, plot_rect.max.y)],
                    Stroke::new(1.0, CROSSHAIR_COLOR),
                );
                draw_price_badge(
                    &painter,
                    plot_rect.max.x + 2.0,
                    hover.y,
                    price_axis_w - 4.0,
                    &specs.format_price(hover_price),
                    Color32::from_rgb(70, 80, 98),
                    Color32::WHITE,
                );
            }
        }
    }

    // Order Flow sub-panel: Tick Delta histogram + CVD line
    if let Some(dr) = delta_rect {
        draw_delta_cvd_panel(
            &painter,
            dr,
            price_axis_w,
            slice,
            legend_bar,
            bar_slot_w,
            lead_empty_slots,
            body_w,
            hover_x_line,
        );
    }

    for (or, inst) in osc_rects.iter().zip(active_oscs.iter()) {
        draw_stat_oscillator_panel(
            &painter,
            *or,
            price_axis_w,
            bars,
            start_idx,
            slice.len(),
            timeframe,
            inst,
            bar_slot_w,
            lead_empty_slots,
            hover_x_line,
        );
    }

    painter.text(
        plot_rect.min + Vec2::new(8.0, 2.0),
        Align2::LEFT_TOP,
        format!(
            "{}  {}  O:{}  H:{}  L:{}  C:{}  Ticks:{}  Bid:{} Ask:{}",
            specs.symbol,
            legend_bar.format_time(),
            specs.format_price(legend_bar.open),
            specs.format_price(legend_bar.high),
            specs.format_price(legend_bar.low),
            specs.format_price(legend_bar.close),
            legend_bar.tick_volume,
            specs.format_price(live_bid),
            specs.format_price(live_ask),
        ),
        FontId::monospace(11.0),
        Color32::from_rgb(205, 214, 228),
    );

    output
}

fn draw_overlay_series(
    painter: &egui::Painter,
    series: &[Option<f64>],
    start_idx: usize,
    len: usize,
    color: Color32,
    width: f32,
    slot_to_x: &impl Fn(usize) -> f32,
    price_to_y: &impl Fn(f64) -> f32,
) {
    let mut pts = Vec::new();
    for local_i in 0..len {
        let abs_i = start_idx + local_i;
        if let Some(Some(v)) = series.get(abs_i) {
            pts.push(Pos2::new(slot_to_x(local_i), price_to_y(*v)));
        } else if pts.len() >= 2 {
            painter.add(Shape::line(std::mem::take(&mut pts), Stroke::new(width, color)));
        } else {
            pts.clear();
        }
    }
    if pts.len() >= 2 {
        painter.add(Shape::line(pts, Stroke::new(width, color)));
    }
}

fn draw_stat_overlays(
    plot_painter: &egui::Painter,
    bars: &[Bar],
    start_idx: usize,
    len: usize,
    s: &IndicatorSettings,
    slot_to_x: &impl Fn(usize) -> f32,
    price_to_y: &impl Fn(f64) -> f32,
) {
    for inst in &s.instances {
        if !inst.enabled || inst.kind.is_oscillator() {
            continue;
        }
        let col = inst.egui_color();
        match inst.kind {
            IndicatorKind::Sma => {
                let vals = calc_sma(bars, inst.period);
                draw_overlay_series(plot_painter, &vals, start_idx, len, col, 1.4, slot_to_x, price_to_y);
            }
            IndicatorKind::Ema => {
                let vals = calc_ema(bars, inst.period);
                draw_overlay_series(plot_painter, &vals, start_idx, len, col, 1.4, slot_to_x, price_to_y);
            }
            IndicatorKind::Wma => {
                let vals = calc_wma(bars, inst.period);
                draw_overlay_series(plot_painter, &vals, start_idx, len, col, 1.3, slot_to_x, price_to_y);
            }
            IndicatorKind::Vwma => {
                let vals = calc_vwma(bars, inst.period);
                draw_overlay_series(plot_painter, &vals, start_idx, len, col, 1.4, slot_to_x, price_to_y);
            }
            IndicatorKind::Lsma => {
                let vals = calc_lsma(bars, inst.period);
                draw_overlay_series(plot_painter, &vals, start_idx, len, col, 1.4, slot_to_x, price_to_y);
            }
            IndicatorKind::Vwap => {
                let (vwap, sigma) = calc_vwap_bands(bars);
                draw_overlay_series(plot_painter, &vwap, start_idx, len, col, 1.7, slot_to_x, price_to_y);
                for (mult, alpha) in [(inst.mult, 130_u8), (inst.mult2, 80_u8)] {
                    let up: Vec<Option<f64>> = vwap
                        .iter()
                        .zip(sigma.iter())
                        .map(|(m, sd)| match (m, sd) {
                            (Some(a), Some(b)) => Some(a + mult * b),
                            _ => None,
                        })
                        .collect();
                    let lo: Vec<Option<f64>> = vwap
                        .iter()
                        .zip(sigma.iter())
                        .map(|(m, sd)| match (m, sd) {
                            (Some(a), Some(b)) => Some(a - mult * b),
                            _ => None,
                        })
                        .collect();
                    let bcol = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
                    draw_overlay_series(plot_painter, &up, start_idx, len, bcol, 1.0, slot_to_x, price_to_y);
                    draw_overlay_series(plot_painter, &lo, start_idx, len, bcol, 1.0, slot_to_x, price_to_y);
                }
            }
            IndicatorKind::BollingerBands => {
                let (mid, up, lo) = calc_bollinger(bars, inst.period, inst.mult);
                let bcol = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 185);
                draw_overlay_series(plot_painter, &mid, start_idx, len, bcol, 1.1, slot_to_x, price_to_y);
                draw_overlay_series(plot_painter, &up, start_idx, len, bcol, 1.2, slot_to_x, price_to_y);
                draw_overlay_series(plot_painter, &lo, start_idx, len, bcol, 1.2, slot_to_x, price_to_y);
            }
            IndicatorKind::KeltnerChannels => {
                let ema = calc_ema(bars, inst.period);
                let atr = calc_atr(bars, inst.period);
                let up: Vec<Option<f64>> = ema
                    .iter()
                    .zip(atr.iter())
                    .map(|(m, a)| match (m, a) {
                        (Some(x), Some(y)) => Some(x + inst.mult * y),
                        _ => None,
                    })
                    .collect();
                let lo: Vec<Option<f64>> = ema
                    .iter()
                    .zip(atr.iter())
                    .map(|(m, a)| match (m, a) {
                        (Some(x), Some(y)) => Some(x - inst.mult * y),
                        _ => None,
                    })
                    .collect();
                let bcol = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 175);
                draw_overlay_series(plot_painter, &up, start_idx, len, bcol, 1.2, slot_to_x, price_to_y);
                draw_overlay_series(plot_painter, &lo, start_idx, len, bcol, 1.2, slot_to_x, price_to_y);
            }
            IndicatorKind::LinRegChannel if bars.len() >= 2 => {
                let end_abs = (start_idx + len).min(bars.len());
                let win_len = inst.period.max(5).min(end_abs);
                let win_start = end_abs - win_len;
                let closes: Vec<f64> = bars[win_start..end_abs].iter().map(|b| b.close).collect();
                let (slope, intercept, std_err) = linreg_fit(&closes);
                let x0_local = win_start as isize - start_idx as isize;
                let x1_local = (end_abs - 1) as isize - start_idx as isize;
                let lx0 = slot_to_x(x0_local.max(0) as usize);
                let lx1 = slot_to_x(x1_local.max(0) as usize);
                let y0 = intercept;
                let y1 = intercept + slope * (win_len - 1) as f64;
                let off = inst.mult * std_err;
                let bcol = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 155);
                plot_painter.line_segment(
                    [Pos2::new(lx0, price_to_y(y0)), Pos2::new(lx1, price_to_y(y1))],
                    Stroke::new(1.5, col),
                );
                plot_painter.line_segment(
                    [Pos2::new(lx0, price_to_y(y0 + off)), Pos2::new(lx1, price_to_y(y1 + off))],
                    Stroke::new(1.1, bcol),
                );
                plot_painter.line_segment(
                    [Pos2::new(lx0, price_to_y(y0 - off)), Pos2::new(lx1, price_to_y(y1 - off))],
                    Stroke::new(1.1, bcol),
                );
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_stat_oscillator_panel(
    painter: &egui::Painter,
    rect: Rect,
    price_axis_w: f32,
    bars: &[Bar],
    start_idx: usize,
    len: usize,
    timeframe: Timeframe,
    inst: &IndicatorInstance,
    bar_slot_w: f32,
    lead_empty_slots: usize,
    hover_x: Option<f32>,
) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(13, 16, 22));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_rgb(42, 49, 62)));
    let axis_rect = Rect::from_min_max(
        Pos2::new(rect.max.x, rect.min.y),
        Pos2::new(rect.max.x + price_axis_w, rect.max.y),
    );
    painter.rect_filled(axis_rect, 0.0, Color32::from_rgb(19, 23, 30));

    let line_col = inst.egui_color();
    let (series, guides, label) = calc_oscillator(inst, bars, timeframe);
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut latest = None;
    for local_i in 0..len {
        if let Some(Some(v)) = series.get(start_idx + local_i) {
            if v.is_finite() {
                lo = lo.min(*v);
                hi = hi.max(*v);
                latest = Some(*v);
            }
        }
    }
    for &g in &guides {
        lo = lo.min(g);
        hi = hi.max(g);
    }
    if !lo.is_finite() || !hi.is_finite() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{}: collecting more bars…", label),
            FontId::monospace(10.5),
            AXIS_TEXT_COLOR,
        );
        return;
    }

    let span = (hi - lo).max(1e-6);
    lo -= span * 0.12;
    hi += span * 0.12;
    let full_span = hi - lo;
    let val_to_y = |v: f64| -> f32 {
        let t = ((v - lo) / full_span) as f32;
        rect.max.y - t * rect.height()
    };

    let sub = painter.with_clip_rect(rect);
    for &g in &guides {
        let gy = val_to_y(g);
        draw_dashed_hline(
            &sub,
            rect.min.x,
            rect.max.x,
            gy,
            Color32::from_rgba_unmultiplied(120, 132, 152, 120),
            1.0,
        );
    }

    let mut pts = Vec::new();
    for local_i in 0..len {
        if let Some(Some(v)) = series.get(start_idx + local_i) {
            if v.is_finite() {
                pts.push(Pos2::new(
                    rect.min.x + (lead_empty_slots as f32 + local_i as f32 + 0.5) * bar_slot_w,
                    val_to_y(*v),
                ));
            }
        } else if pts.len() >= 2 {
            sub.add(Shape::line(std::mem::take(&mut pts), Stroke::new(1.5, line_col)));
        } else {
            pts.clear();
        }
    }
    if pts.len() >= 2 {
        sub.add(Shape::line(pts, Stroke::new(1.5, line_col)));
    }

    if let Some(hx) = hover_x {
        sub.line_segment(
            [Pos2::new(hx, rect.min.y), Pos2::new(hx, rect.max.y)],
            Stroke::new(1.0, CROSSHAIR_COLOR),
        );
    }

    painter.text(
        Pos2::new(rect.max.x + 6.0, rect.min.y + 10.0),
        Align2::LEFT_CENTER,
        format!("{:.3}", hi),
        FontId::monospace(10.0),
        AXIS_TEXT_COLOR,
    );
    painter.text(
        Pos2::new(rect.max.x + 6.0, rect.max.y - 10.0),
        Align2::LEFT_CENTER,
        format!("{:.3}", lo),
        FontId::monospace(10.0),
        AXIS_TEXT_COLOR,
    );
    let val_str = latest.map(|v| format!("{:.3}", v)).unwrap_or_else(|| "—".to_string());
    painter.text(
        rect.min + Vec2::new(8.0, 2.0),
        Align2::LEFT_TOP,
        format!("{}: {}", label, val_str),
        FontId::monospace(10.5),
        line_col,
    );
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn is_drawing_hovered(
    d: &Drawing,
    pos: Pos2,
    plot_rect: Rect,
    time_to_x: &impl Fn(i64) -> f32,
    price_to_y: &impl Fn(f64) -> f32,
) -> bool {
    let tol = 8.0;
    match d {
        Drawing::VerticalLine { time, .. } => (pos.x - time_to_x(*time)).abs() <= tol,
        Drawing::HorizontalLine { price, .. } => (pos.y - price_to_y(*price)).abs() <= tol,
        Drawing::Text { at, .. } => {
            let p = Pos2::new(time_to_x(at.time), price_to_y(at.price));
            Rect::from_min_size(p + Vec2::new(-12.0, -10.0), Vec2::new(90.0, 20.0)).contains(pos)
        }
        Drawing::Trendline { a, b, .. } => {
            let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
            let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
            dist_to_segment(pos, p1, p2) <= tol
        }
        Drawing::Channel {
            a,
            b,
            offset_price,
            ..
        } => {
            let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
            let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
            let p1o = Pos2::new(p1.x, price_to_y(a.price + offset_price));
            let p2o = Pos2::new(p2.x, price_to_y(b.price + offset_price));
            dist_to_segment(pos, p1, p2) <= tol || dist_to_segment(pos, p1o, p2o) <= tol
        }
        Drawing::Fibonacci { a, b, .. } | Drawing::Shape { a, b, .. } => {
            let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
            let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
            Rect::from_two_pos(p1, p2).expand(tol).contains(pos) && plot_rect.contains(pos)
        }
    }
}

fn hit_test_drag_target(
    pos: Pos2,
    plot_rect: Rect,
    positions: &[Position],
    rr_plan: &Option<RrPlan>,
    drawings: &[Drawing],
    time_to_x: &impl Fn(i64) -> f32,
    price_to_y: &impl Fn(f64) -> f32,
) -> Option<DragTarget> {
    if !plot_rect.contains(pos) {
        return None;
    }
    let tol = 8.0;

    // 1. Drawing anchor handles first, then whole-drawing body drag fallback
    for (idx, d) in drawings.iter().enumerate().rev() {
        match d {
            Drawing::VerticalLine { time, .. } => {
                let x = time_to_x(*time);
                if (pos.x - x).abs() <= tol {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
            Drawing::HorizontalLine { price, .. } => {
                let y = price_to_y(*price);
                if (pos.y - y).abs() <= tol {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
            Drawing::Text { at, .. } => {
                let p = Pos2::new(time_to_x(at.time), price_to_y(at.price));
                if Rect::from_min_size(p + Vec2::new(-12.0, -10.0), Vec2::new(90.0, 20.0))
                    .contains(pos)
                {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
            Drawing::Trendline { a, b, .. } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                if pos.distance(p1) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 0));
                }
                if pos.distance(p2) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 1));
                }
                if dist_to_segment(pos, p1, p2) <= tol {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
            Drawing::Fibonacci { a, b, .. } | Drawing::Shape { a, b, .. } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                if pos.distance(p1) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 0));
                }
                if pos.distance(p2) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 1));
                }
                if Rect::from_two_pos(p1, p2).expand(tol).contains(pos) {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
            Drawing::Channel {
                a,
                b,
                offset_price,
                ..
            } => {
                let p1 = Pos2::new(time_to_x(a.time), price_to_y(a.price));
                let p2 = Pos2::new(time_to_x(b.time), price_to_y(b.price));
                let p1o = Pos2::new(p1.x, price_to_y(a.price + offset_price));
                let p2o = Pos2::new(p2.x, price_to_y(b.price + offset_price));
                if pos.distance(p1) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 0));
                }
                if pos.distance(p2) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 1));
                }
                if pos.distance(p1o) <= tol {
                    return Some(DragTarget::DrawingHandle(idx, 2));
                }
                if dist_to_segment(pos, p1, p2) <= tol || dist_to_segment(pos, p1o, p2o) <= tol {
                    return Some(DragTarget::DrawingMove(idx));
                }
            }
        }
    }

    // 2. Time-anchored RR planning box handles
    if let Some(rr) = rr_plan {
        let box_left = time_to_x(rr.start_time);
        let box_right = time_to_x(rr.end_time).max(box_left + 24.0);
        if pos.x >= box_left - tol && pos.x <= box_right + tol {
            let y_tp = price_to_y(rr.tp);
            let y_sl = price_to_y(rr.sl);
            let y_entry = price_to_y(rr.entry);
            if pos.distance(Pos2::new(box_left, y_entry)) <= tol {
                return Some(DragTarget::RrLeft);
            }
            if pos.distance(Pos2::new(box_right, y_entry)) <= tol {
                return Some(DragTarget::RrRight);
            }
            if (pos.y - y_tp).abs() <= tol {
                return Some(DragTarget::RrTp);
            }
            if (pos.y - y_sl).abs() <= tol {
                return Some(DragTarget::RrSl);
            }
            if (pos.y - y_entry).abs() <= tol {
                return Some(DragTarget::RrEntry);
            }
        }
    }

    // 3. Open position SL/TP/Entry lines
    for p in positions {
        if let Some(sl) = p.sl {
            if (pos.y - price_to_y(sl)).abs() <= tol {
                return Some(DragTarget::PositionSl(p.id));
            }
        }
        if let Some(tp) = p.tp {
            if (pos.y - price_to_y(tp)).abs() <= tol {
                return Some(DragTarget::PositionTp(p.id));
            }
        }
        if (pos.y - price_to_y(p.entry_price)).abs() <= tol {
            return Some(DragTarget::PositionEntry(p.id));
        }
    }

    Some(DragTarget::PanPlot)
}

fn draw_dashed_hline(
    painter: &egui::Painter,
    x_start: f32,
    x_end: f32,
    y: f32,
    color: Color32,
    width: f32,
) {
    let dash = 6.0;
    let gap = 4.0;
    let mut x = x_start;
    while x < x_end {
        let seg_end = (x + dash).min(x_end);
        painter.line_segment(
            [Pos2::new(x, y), Pos2::new(seg_end, y)],
            Stroke::new(width, color),
        );
        x += dash + gap;
    }
}

fn draw_styled_segment(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    color: Color32,
    width: f32,
    style: LineStyle,
) {
    let (dash, gap) = match style {
        LineStyle::Solid => {
            painter.line_segment([a, b], Stroke::new(width, color));
            return;
        }
        LineStyle::Dashed => (7.0, 5.0),
        LineStyle::Dotted => (2.0, 4.0),
    };
    let diff = b - a;
    let len = diff.length();
    if len <= 1.0 {
        return;
    }
    let dir = diff / len;
    let mut dist = 0.0;
    while dist < len {
        let seg_end = (dist + dash).min(len);
        painter.line_segment([a + dir * dist, a + dir * seg_end], Stroke::new(width, color));
        dist += dash + gap;
    }
}

fn draw_dashed_segment(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    color: Color32,
    width: f32,
) {
    draw_styled_segment(painter, a, b, color, width, LineStyle::Dashed);
}

fn draw_price_badge(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    width: f32,
    text: &str,
    bg: Color32,
    fg: Color32,
) {
    let rect = Rect::from_min_size(Pos2::new(x, y - 9.0), Vec2::new(width, 18.0));
    painter.rect_filled(rect, 3.0, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(11.0),
        fg,
    );
}

fn draw_tag_pill(painter: &egui::Painter, top_left: Pos2, text: &str, color: Color32) -> Rect {
    let approx_w = (text.len() as f32 * 6.8 + 10.0).max(40.0);
    let rect = Rect::from_min_size(top_left, Vec2::new(approx_w, 16.0));
    painter.rect_filled(
        rect,
        3.0,
        Color32::from_rgba_unmultiplied(16, 19, 25, 220),
    );
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, color));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(10.0),
        color,
    );
    rect
}

/// Renders an MT5-style vector icon button so it never shows missing Unicode boxes (`□`).
pub fn tool_icon_button(ui: &mut Ui, tool: ChartTool, selected: bool, tooltip: &str) -> bool {
    let size = Vec2::new(28.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_text(tooltip);

    let bg = if selected {
        Color32::from_rgb(35, 85, 130)
    } else if resp.hovered() {
        Color32::from_rgb(44, 50, 62)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        Color32::WHITE
    } else {
        Color32::from_rgb(76, 154, 255)
    };
    let stroke = Stroke::new(1.6, fg);

    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, bg);
    if selected {
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, Color32::from_rgb(130, 190, 255)));
    }

    let c = rect.center();
    let r = 6.5;
    match tool {
        ChartTool::Cursor => {
            let pts = vec![
                Pos2::new(c.x - 4.0, c.y - 6.0),
                Pos2::new(c.x - 4.0, c.y + 5.5),
                Pos2::new(c.x - 0.5, c.y + 2.5),
                Pos2::new(c.x + 2.5, c.y + 6.5),
                Pos2::new(c.x + 4.0, c.y + 5.5),
                Pos2::new(c.x + 1.0, c.y + 1.5),
                Pos2::new(c.x + 5.0, c.y + 1.0),
            ];
            p.add(Shape::convex_polygon(pts, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 80), stroke));
        }
        ChartTool::Crosshair => {
            p.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
            p.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], stroke);
            p.circle(c, 2.5, BG_COLOR, stroke);
        }
        ChartTool::VerticalLine => {
            p.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], stroke);
            p.circle(c, 2.3, BG_COLOR, stroke);
        }
        ChartTool::HorizontalLine => {
            p.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
            p.circle(c, 2.3, BG_COLOR, stroke);
        }
        ChartTool::Trendline => {
            let a = Pos2::new(c.x - 5.5, c.y + 5.0);
            let b = Pos2::new(c.x + 5.5, c.y - 5.0);
            p.line_segment([a, b], stroke);
            p.circle(a, 2.0, BG_COLOR, stroke);
            p.circle(b, 2.0, BG_COLOR, stroke);
        }
        ChartTool::Channel => {
            let a1 = Pos2::new(c.x - 6.0, c.y + 2.5);
            let b1 = Pos2::new(c.x + 2.0, c.y - 5.5);
            let a2 = Pos2::new(c.x - 2.0, c.y + 5.5);
            let b2 = Pos2::new(c.x + 6.0, c.y - 2.5);
            p.line_segment([a1, b1], stroke);
            p.line_segment([a2, b2], stroke);
            p.circle(a1, 1.8, BG_COLOR, stroke);
            p.circle(b1, 1.8, BG_COLOR, stroke);
            p.circle(a2, 1.8, BG_COLOR, stroke);
        }
        ChartTool::Fibonacci => {
            for (dy, dot_x) in [(-5.0, Some(3.0)), (-1.5, None), (2.0, None), (5.5, Some(-4.0))] {
                let y = c.y + dy;
                p.line_segment([Pos2::new(c.x - 6.5, y), Pos2::new(c.x + 6.5, y)], stroke);
                if let Some(dx) = dot_x {
                    p.circle(Pos2::new(c.x + dx, y), 1.9, BG_COLOR, stroke);
                }
            }
        }
        ChartTool::Text => {
            p.text(c, Align2::CENTER_CENTER, "T", FontId::proportional(15.0), fg);
        }
        _ => {}
    }

    resp.clicked()
}

/// Renders the Visible-Range Volume Profile (buy/sell tick counts) along the right side of the plot,
/// highlighting **POC** (Point of Control) and the 70% Value Area (**VAH** / **VAL**).
#[allow(clippy::too_many_arguments)]
fn draw_volume_profile(
    plot_painter: &egui::Painter,
    axis_painter: &egui::Painter,
    plot_rect: Rect,
    slice: &[Bar],
    ticks: &[Tick],
    timeframe: Timeframe,
    specs: &SymbolSpecs,
    price_axis_w: f32,
    price_to_y: &impl Fn(f64) -> f32,
) {
    if slice.is_empty() || ticks.is_empty() {
        return;
    }

    let t_start_ms = slice[0].time * 1000;
    let t_end_ms = (slice[slice.len() - 1].time + timeframe.seconds()) * 1000;

    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for b in slice {
        lo = lo.min(b.low);
        hi = hi.max(b.high);
    }
    if !lo.is_finite() || !hi.is_finite() || hi <= lo {
        return;
    }

    const BINS: usize = 48;
    let range = hi - lo;
    let step = range / BINS as f64;
    let mut buy_bins = [0_u64; BINS];
    let mut sell_bins = [0_u64; BINS];

    // Binary search visible tick range so even 400k+ tick datasets stay instant
    let start_i = ticks.partition_point(|t| t.time_msc < t_start_ms);
    let end_i = ticks.partition_point(|t| t.time_msc < t_end_ms);
    if start_i >= end_i {
        return;
    }

    let mut prev_price = if start_i > 0 {
        Some(ticks[start_i - 1].bid)
    } else {
        None
    };
    let mut last_dir = 1_i64;
    let mut total_ticks = 0_u64;

    for &t in &ticks[start_i..end_i] {
        let p = t.bid;
        let dir = classify_tick_dir(p, prev_price, last_dir);
        prev_price = Some(p);
        last_dir = dir;

        let idx = (((p - lo) / step).floor() as isize).clamp(0, (BINS - 1) as isize) as usize;
        if dir > 0 {
            buy_bins[idx] += 1;
        } else {
            sell_bins[idx] += 1;
        }
        total_ticks += 1;
    }

    if total_ticks == 0 {
        return;
    }

    let mut poc_idx = 0_usize;
    let mut max_bin = 0_u64;
    for i in 0..BINS {
        let sum = buy_bins[i] + sell_bins[i];
        if sum > max_bin {
            max_bin = sum;
            poc_idx = i;
        }
    }
    if max_bin == 0 {
        return;
    }

    // Expand 70% Value Area outward from POC
    let target = (total_ticks as f64 * 0.70).round() as u64;
    let mut va_lo = poc_idx;
    let mut va_hi = poc_idx;
    let mut acc = buy_bins[poc_idx] + sell_bins[poc_idx];
    while acc < target && (va_lo > 0 || va_hi + 1 < BINS) {
        let next_lo = if va_lo > 0 {
            buy_bins[va_lo - 1] + sell_bins[va_lo - 1]
        } else {
            0
        };
        let next_hi = if va_hi + 1 < BINS {
            buy_bins[va_hi + 1] + sell_bins[va_hi + 1]
        } else {
            0
        };
        if next_hi >= next_lo && va_hi + 1 < BINS {
            va_hi += 1;
            acc += next_hi;
        } else if va_lo > 0 {
            va_lo -= 1;
            acc += next_lo;
        } else {
            break;
        }
    }

    let max_bar_w = (plot_rect.width() * 0.22).clamp(40.0, 180.0);
    let poc_color = Color32::from_rgb(241, 196, 15);
    let va_color = Color32::from_rgb(100, 149, 237);

    for i in 0..BINS {
        let total = buy_bins[i] + sell_bins[i];
        if total == 0 {
            continue;
        }
        let p_bot = lo + i as f64 * step;
        let p_top = p_bot + step;
        let y_top = price_to_y(p_top);
        let y_bot = price_to_y(p_bot);
        let h = (y_bot - y_top - 1.0).max(1.0);
        let total_w = (total as f32 / max_bin as f32) * max_bar_w;
        let buy_w = total_w * (buy_bins[i] as f32 / total as f32);
        let sell_w = total_w - buy_w;

        let in_va = i >= va_lo && i <= va_hi;
        let alpha = if in_va { 68 } else { 32 };
        let sell_rect = Rect::from_min_size(
            Pos2::new(plot_rect.max.x - sell_w, y_top),
            Vec2::new(sell_w, h),
        );
        let buy_rect = Rect::from_min_size(
            Pos2::new(plot_rect.max.x - sell_w - buy_w, y_top),
            Vec2::new(buy_w, h),
        );
        plot_painter.rect_filled(
            sell_rect,
            0.0,
            Color32::from_rgba_unmultiplied(239, 83, 80, alpha),
        );
        plot_painter.rect_filled(
            buy_rect,
            0.0,
            Color32::from_rgba_unmultiplied(38, 166, 154, alpha),
        );
    }

    // POC line & badge
    let poc_price = lo + (poc_idx as f64 + 0.5) * step;
    let poc_y = price_to_y(poc_price);
    plot_painter.line_segment(
        [Pos2::new(plot_rect.min.x, poc_y), Pos2::new(plot_rect.max.x, poc_y)],
        Stroke::new(1.3, Color32::from_rgba_unmultiplied(241, 196, 15, 190)),
    );
    draw_price_badge(
        axis_painter,
        plot_rect.max.x + 2.0,
        poc_y,
        price_axis_w - 4.0,
        &format!("POC {}", specs.format_price(poc_price)),
        poc_color,
        Color32::BLACK,
    );

    // VAH / VAL dashed lines
    let vah_price = lo + (va_hi as f64 + 1.0) * step;
    let val_price = lo + va_lo as f64 * step;
    let vah_y = price_to_y(vah_price);
    let val_y = price_to_y(val_price);
    draw_dashed_hline(
        plot_painter,
        plot_rect.min.x,
        plot_rect.max.x,
        vah_y,
        Color32::from_rgba_unmultiplied(va_color.r(), va_color.g(), va_color.b(), 145),
        1.0,
    );
    draw_dashed_hline(
        plot_painter,
        plot_rect.min.x,
        plot_rect.max.x,
        val_y,
        Color32::from_rgba_unmultiplied(va_color.r(), va_color.g(), va_color.b(), 145),
        1.0,
    );
    plot_painter.text(
        Pos2::new(plot_rect.max.x - 6.0, vah_y - 2.0),
        Align2::RIGHT_BOTTOM,
        format!("VAH {}", specs.format_price(vah_price)),
        FontId::monospace(9.5),
        va_color,
    );
    plot_painter.text(
        Pos2::new(plot_rect.max.x - 6.0, val_y + 2.0),
        Align2::RIGHT_TOP,
        format!("VAL {}", specs.format_price(val_price)),
        FontId::monospace(9.5),
        va_color,
    );
}

/// Renders the Tick Delta histogram (per-bar `buy_ticks - sell_ticks`) and Cumulative Volume Delta (CVD) line.
#[allow(clippy::too_many_arguments)]
fn draw_delta_cvd_panel(
    painter: &egui::Painter,
    rect: Rect,
    price_axis_w: f32,
    slice: &[Bar],
    legend_bar: &Bar,
    bar_slot_w: f32,
    lead_empty_slots: usize,
    body_w: f32,
    hover_x: Option<f32>,
) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(13, 16, 22));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_rgb(42, 49, 62)));
    let axis_rect = Rect::from_min_max(
        Pos2::new(rect.max.x, rect.min.y),
        Pos2::new(rect.max.x + price_axis_w, rect.max.y),
    );
    painter.rect_filled(axis_rect, 0.0, Color32::from_rgb(19, 23, 30));

    if slice.is_empty() {
        return;
    }

    let sub = painter.with_clip_rect(rect);

    // 1. Zero line & per-bar Tick Delta histogram
    let max_abs_delta = slice
        .iter()
        .map(|b| b.delta.abs())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let zero_y = rect.center().y + 4.0;
    let half_h = (rect.height() * 0.42).max(10.0);

    sub.line_segment(
        [Pos2::new(rect.min.x, zero_y), Pos2::new(rect.max.x, zero_y)],
        Stroke::new(1.0, Color32::from_rgb(52, 60, 74)),
    );

    let bar_w = (body_w * 0.85).clamp(2.0, 14.0);
    for (local_i, b) in slice.iter().enumerate() {
        let x = rect.min.x + (lead_empty_slots as f32 + local_i as f32 + 0.5) * bar_slot_w;
        let ratio = (b.delta.abs() as f32 / max_abs_delta).min(1.0);
        let h = (ratio * half_h).max(1.0);
        let (y_top, col) = if b.delta >= 0 {
            (zero_y - h, Color32::from_rgba_unmultiplied(38, 166, 154, 155))
        } else {
            (zero_y, Color32::from_rgba_unmultiplied(239, 83, 80, 155))
        };
        sub.rect_filled(
            Rect::from_min_size(Pos2::new(x - bar_w * 0.5, y_top), Vec2::new(bar_w, h)),
            0.5,
            col,
        );
    }

    // 2. Cumulative Volume Delta (CVD) polyline scaled to visible slice
    let mut cvd_min = i64::MAX;
    let mut cvd_max = i64::MIN;
    for b in slice {
        cvd_min = cvd_min.min(b.cvd);
        cvd_max = cvd_max.max(b.cvd);
    }
    let cvd_span = (cvd_max - cvd_min).max(1) as f32;
    let pad_y = 14.0;
    let usable_h = (rect.height() - pad_y * 2.0).max(10.0);
    let cvd_to_y = |v: i64| -> f32 {
        let t = (v - cvd_min) as f32 / cvd_span;
        rect.max.y - pad_y - t * usable_h
    };

    let cvd_points: Vec<Pos2> = slice
        .iter()
        .enumerate()
        .map(|(i, b)| {
            Pos2::new(
                rect.min.x + (lead_empty_slots as f32 + i as f32 + 0.5) * bar_slot_w,
                cvd_to_y(b.cvd),
            )
        })
        .collect();
    let cvd_color = Color32::from_rgb(250, 204, 21);
    if cvd_points.len() >= 2 {
        sub.add(Shape::line(cvd_points, Stroke::new(1.5, cvd_color)));
    }

    if let Some(hx) = hover_x {
        sub.line_segment(
            [Pos2::new(hx, rect.min.y), Pos2::new(hx, rect.max.y)],
            Stroke::new(1.0, CROSSHAIR_COLOR),
        );
    }

    // Right-axis labels (CVD min/max)
    painter.text(
        Pos2::new(rect.max.x + 6.0, rect.min.y + 10.0),
        Align2::LEFT_CENTER,
        format!("{:+}", cvd_max),
        FontId::monospace(10.0),
        cvd_color,
    );
    painter.text(
        Pos2::new(rect.max.x + 6.0, rect.max.y - 10.0),
        Align2::LEFT_CENTER,
        format!("{:+}", cvd_min),
        FontId::monospace(10.0),
        cvd_color,
    );

    // Sub-panel legend
    let delta_col = if legend_bar.delta >= 0 {
        BULL_COLOR
    } else {
        BEAR_COLOR
    };
    painter.text(
        rect.min + Vec2::new(8.0, 2.0),
        Align2::LEFT_TOP,
        format!(
            "Tick Delta: {:+}  (B:{} / S:{})   CVD: {:+}",
            legend_bar.delta, legend_bar.buy_ticks, legend_bar.sell_ticks, legend_bar.cvd
        ),
        FontId::monospace(10.5),
        delta_col,
    );
}

/// Renders Footprint / Cluster candles strictly bounded inside each candle's own column
/// so labels, imbalance highlights, POC boxes, and delta tags never overlap neighboring candles.
#[allow(clippy::too_many_arguments)]
fn draw_footprint_candles(
    plot_painter: &egui::Painter,
    plot_rect: Rect,
    slice: &[Bar],
    ticks: &[Tick],
    timeframe: Timeframe,
    specs: &SymbolSpecs,
    bar_slot_w: f32,
    price_span: f64,
    slot_to_x: &impl Fn(usize) -> f32,
    price_to_y: &impl Fn(f64) -> f32,
) {
    use std::collections::BTreeMap;

    let tf_ms = timeframe.seconds() * 1000;
    // Leave clear gap between adjacent candle columns so nothing ever touches or overlaps.
    let gap = if bar_slot_w >= 20.0 { 3.0 } else { 1.0 };
    let col_w = (bar_slot_w - gap).max(2.0);
    let show_numbers = col_w >= 26.0;
    let show_delta_tag = col_w >= 26.0;

    // Choose a uniform price row step so rows line up neatly across all candles (~14 px tall).
    let target_rows = (plot_rect.height() / 14.0).clamp(10.0, 48.0) as f64;
    let raw_step = (price_span / target_rows).max(specs.point);
    // Snap step to a clean multiple of point (1, 2, 5 × 10^k)
    let pow10 = 10_f64.powf(raw_step.log10().floor());
    let norm = raw_step / pow10;
    let nice = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    let row_step = (nice * pow10).max(specs.point);

    let poc_border = Color32::from_rgb(241, 196, 15);
    let buy_imb_col = Color32::from_rgb(72, 239, 178);
    let sell_imb_col = Color32::from_rgb(255, 110, 102);

    for (local_i, bar) in slice.iter().enumerate() {
        let cx = slot_to_x(local_i);
        let col_left = cx - col_w * 0.5;
        let col_right = cx + col_w * 0.5;
        let col_clip = Rect::from_min_max(
            Pos2::new(col_left, plot_rect.min.y),
            Pos2::new(col_right, plot_rect.max.y),
        );
        let cp = plot_painter.with_clip_rect(col_clip);

        let bar_col = if bar.close >= bar.open {
            BULL_COLOR
        } else {
            BEAR_COLOR
        };

        // Centered OHLC candle spine RIGHT BETWEEN the left Sell block and right Buy block
        let y_high = price_to_y(bar.high);
        let y_low = price_to_y(bar.low);
        let y_open = price_to_y(bar.open);
        let y_close = price_to_y(bar.close);
        let spine_w = 3.0;
        let half_col_w = ((col_w - spine_w - 2.0) * 0.5).max(1.0);
        let sell_left = cx - spine_w * 0.5 - 1.0 - half_col_w;
        let buy_left = cx + spine_w * 0.5 + 1.0;

        cp.line_segment(
            [Pos2::new(cx, y_high), Pos2::new(cx, y_low)],
            Stroke::new(1.0, bar_col),
        );
        let body_top = y_open.min(y_close);
        let body_h = (y_open.max(y_close) - body_top).max(1.5);
        cp.rect_filled(
            Rect::from_min_size(Pos2::new(cx - spine_w * 0.5, body_top), Vec2::new(spine_w, body_h)),
            0.0,
            bar_col,
        );

        let t_start_ms = bar.time * 1000;
        let t_end_ms = t_start_ms + tf_ms;
        let s_i = ticks.partition_point(|t| t.time_msc < t_start_ms);
        let e_i = ticks.partition_point(|t| t.time_msc < t_end_ms);
        if s_i >= e_i {
            continue;
        }

        // Group ticks inside this candle by row index: (sell_ticks, buy_ticks)
        let mut levels: BTreeMap<i64, (u64, u64)> = BTreeMap::new();
        let mut prev_price = if s_i > 0 {
            Some(ticks[s_i - 1].bid)
        } else {
            None
        };
        let mut last_dir = 1_i64;
        for &t in &ticks[s_i..e_i] {
            let p = t.bid;
            let dir = classify_tick_dir(p, prev_price, last_dir);
            prev_price = Some(p);
            last_dir = dir;
            let key = (p / row_step).floor() as i64;
            let entry = levels.entry(key).or_insert((0, 0));
            if dir > 0 {
                entry.1 += 1; // buy
            } else {
                entry.0 += 1; // sell
            }
        }

        let mut poc_key = None;
        let mut max_total = 0_u64;
        for (&k, &(sell, buy)) in &levels {
            let tot = sell + buy;
            if tot > max_total {
                max_total = tot;
                poc_key = Some(k);
            }
        }
        if max_total == 0 {
            continue;
        }

        for (&k, &(sell, buy)) in &levels {
            let p_bot = k as f64 * row_step;
            let p_top = p_bot + row_step;
            let y_top = price_to_y(p_top);
            let y_bot = price_to_y(p_bot);
            let row_h = (y_bot - y_top - 1.0).max(1.5);
            let row_cy = y_top + row_h * 0.5;

            let tot = sell + buy;
            let intensity = (tot as f32 / max_total as f32).clamp(0.15, 1.0);
            let alpha = (28.0 + intensity * 92.0) as u8;

            // Left side = Sell (Bid), center = OHLC candle, Right side = Buy (Ask)
            let sell_ratio = sell as f32 / tot as f32;
            let buy_ratio = buy as f32 / tot as f32;
            let sell_rect = Rect::from_min_size(
                Pos2::new(sell_left, y_top),
                Vec2::new(half_col_w, row_h),
            );
            let buy_rect = Rect::from_min_size(
                Pos2::new(buy_left, y_top),
                Vec2::new(half_col_w, row_h),
            );

            cp.rect_filled(
                sell_rect,
                1.0,
                Color32::from_rgba_unmultiplied(
                    239,
                    83,
                    80,
                    (alpha as f32 * (0.45 + 0.55 * sell_ratio)) as u8,
                ),
            );
            cp.rect_filled(
                buy_rect,
                1.0,
                Color32::from_rgba_unmultiplied(
                    38,
                    166,
                    154,
                    (alpha as f32 * (0.45 + 0.55 * buy_ratio)) as u8,
                ),
            );

            // Candle POC border
            if poc_key == Some(k) {
                let row_rect = Rect::from_min_size(
                    Pos2::new(sell_left, y_top),
                    Vec2::new(half_col_w * 2.0 + spine_w + 2.0, row_h),
                );
                cp.rect_stroke(row_rect, 1.0, Stroke::new(1.0, poc_border));
            }

            // Text counts (strictly when column & row are large enough to avoid overlap)
            if show_numbers && row_h >= 9.0 {
                // Standard diagonal 3:1 imbalance check
                let prev_sell = levels.get(&(k - 1)).map(|v| v.0).unwrap_or(0);
                let next_buy = levels.get(&(k + 1)).map(|v| v.1).unwrap_or(0);
                let is_buy_imb = buy >= 3 && buy >= prev_sell.saturating_mul(3);
                let is_sell_imb = sell >= 3 && sell >= next_buy.saturating_mul(3);

                let font = FontId::monospace((row_h * 0.72).clamp(7.5, 10.0));
                cp.text(
                    Pos2::new(sell_rect.max.x - 1.5, row_cy),
                    Align2::RIGHT_CENTER,
                    format!("{}", sell),
                    font.clone(),
                    if is_sell_imb {
                        sell_imb_col
                    } else {
                        Color32::from_rgb(235, 215, 215)
                    },
                );
                cp.text(
                    Pos2::new(buy_rect.min.x + 1.5, row_cy),
                    Align2::LEFT_CENTER,
                    format!("{}", buy),
                    font,
                    if is_buy_imb {
                        buy_imb_col
                    } else {
                        Color32::from_rgb(210, 238, 234)
                    },
                );
            }
        }

        // Per-candle delta label tucked cleanly below the candle low (clipped to this column)
        if show_delta_tag {
            let d_col = if bar.delta >= 0 {
                BULL_COLOR
            } else {
                BEAR_COLOR
            };
            cp.text(
                Pos2::new(cx, (y_low + 3.0).min(plot_rect.max.y - 11.0)),
                Align2::CENTER_TOP,
                format!("Δ{:+}", bar.delta),
                FontId::monospace(9.0),
                d_col,
            );
        }
    }
}
