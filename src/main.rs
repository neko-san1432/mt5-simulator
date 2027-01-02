mod app;
mod chart;
mod indicators;
mod model;
mod mt5;
mod picker;
mod storage;

use app::SimulatorApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MT5 Tick Replay Simulator")
            .with_inner_size([1380.0, 840.0])
            .with_min_inner_size([960.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "MT5 Tick Replay Simulator",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(SimulatorApp::new(cc)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::model::{
        build_bars_from_ticks, AccountState, CloseReason, OrderSide, SymbolSpecs, Tick, Timeframe,
    };

    #[test]
    fn xauusd_pnl_uses_specs() {
        let specs = SymbolSpecs::sample_xauusd();
        let profit = specs.pnl(OrderSide::Buy, 0.10, 2650.00, 2655.00);
        assert!((profit - 50.0).abs() < 1e-6);

        let loss = specs.pnl(OrderSide::Sell, 0.20, 2650.00, 2652.50);
        assert!((loss - (-50.0)).abs() < 1e-6);
    }

    #[test]
    fn tick_sl_tp_trigger_closes_position_and_updates_balance() {
        let specs = SymbolSpecs::sample_xauusd();
        let mut acc = AccountState::new(10_000.0);
        acc.open_position(OrderSide::Buy, 0.10, 2650.0, Some(2645.0), Some(2660.0), 100);

        let tp_tick = Tick {
            time_msc: 200_500,
            bid: 2660.20,
            ask: 2660.40,
            volume: 1.0,
        };
        let closed = acc.process_tick_sl_tp(&specs, tp_tick);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].1, CloseReason::TakeProfit);
        assert!((acc.balance - 10_102.0).abs() < 1e-6);
        assert!(acc.positions.is_empty());
    }

    #[test]
    fn builds_bars_from_ticks() {
        let ticks = vec![
            Tick { time_msc: 60_000, bid: 2650.0, ask: 2650.2, volume: 1.0 },
            Tick { time_msc: 61_000, bid: 2652.0, ask: 2652.2, volume: 1.0 },
            Tick { time_msc: 62_000, bid: 2649.0, ask: 2649.2, volume: 1.0 },
            Tick { time_msc: 120_000, bid: 2651.0, ask: 2651.2, volume: 1.0 },
        ];
        let bars = build_bars_from_ticks(&ticks, Timeframe::M1, 0.01);
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].open, 2650.0);
        assert_eq!(bars[0].high, 2652.0);
        assert_eq!(bars[0].low, 2649.0);
        assert_eq!(bars[0].close, 2649.0);
        assert_eq!(bars[0].tick_volume, 3);
    }

    #[test]
    fn margin_and_free_margin_use_symbol_effective_leverage() {
        let specs = SymbolSpecs::sample_xauusd(); // contract_size=100, symbol_leverage=100
        let m = specs.margin_for(0.10, 2650.0);
        // (0.10 * 100 * 2650) / 100 = 265.0
        assert!((m - 265.0).abs() < 1e-6);

        let mut acc = AccountState::new(10_000.0);
        acc.open_position(OrderSide::Buy, 0.10, 2650.0, None, None, 100);
        let tick = Tick { time_msc: 100_000, bid: 2650.0, ask: 2650.2, volume: 1.0 };
        assert!((acc.used_margin(&specs) - 265.0).abs() < 1e-6);
        assert!((acc.free_margin(&specs, tick) - 9_735.0).abs() < 1e-6);
    }

    #[test]
    fn tick_delta_and_cvd_follow_tick_rule() {
        let ticks = vec![
            Tick { time_msc: 60_000, bid: 2650.0, ask: 2650.2, volume: 0.0 }, // first tick -> +1
            Tick { time_msc: 61_000, bid: 2651.0, ask: 2651.2, volume: 0.0 }, // up -> +1
            Tick { time_msc: 62_000, bid: 2651.0, ask: 2651.2, volume: 0.0 }, // flat -> +1
            Tick { time_msc: 120_000, bid: 2650.5, ask: 2650.7, volume: 0.0 }, // down -> -1
        ];
        let bars = build_bars_from_ticks(&ticks, Timeframe::M1, 0.01);
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].buy_ticks, 3);
        assert_eq!(bars[0].sell_ticks, 0);
        assert_eq!(bars[0].delta, 3);
        assert_eq!(bars[0].cvd, 3);
        assert_eq!(bars[1].buy_ticks, 0);
        assert_eq!(bars[1].sell_ticks, 1);
        assert_eq!(bars[1].delta, -1);
        assert_eq!(bars[1].cvd, 2);
    }

    #[test]
    fn missing_ranges_handles_prefix_suffix_and_covered() {
        use super::storage::compute_missing_ranges;
        use chrono::NaiveDate;
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();

        // Dec 1..31 exists; user asks Nov 1..Dec 31 -> only Nov 1..30 missing
        let m1 = compute_missing_ranges(d(2026, 11, 1), d(2026, 12, 31), &[(d(2026, 12, 1), d(2026, 12, 31))]);
        assert_eq!(m1, vec![(d(2026, 11, 1), d(2026, 11, 30))]);

        // Dec 1..31 exists; user asks Nov 1..Jan 15 -> prefix + suffix missing
        let m2 = compute_missing_ranges(d(2026, 11, 1), d(2027, 1, 15), &[(d(2026, 12, 1), d(2026, 12, 31))]);
        assert_eq!(
            m2,
            vec![(d(2026, 11, 1), d(2026, 11, 30)), (d(2027, 1, 1), d(2027, 1, 15))]
        );

        // Dec 1..31 exists; user asks Dec 5..20 -> nothing missing
        let m3 = compute_missing_ranges(d(2026, 12, 5), d(2026, 12, 20), &[(d(2026, 12, 1), d(2026, 12, 31))]);
        assert!(m3.is_empty());
    }

    #[test]
    fn merge_ticks_sorts_and_deduplicates_boundaries() {
        use super::storage::merge_ticks;
        let a = vec![
            Tick { time_msc: 2000, bid: 10.0, ask: 10.2, volume: 0.0 },
            Tick { time_msc: 3000, bid: 10.5, ask: 10.7, volume: 0.0 },
        ];
        let b = vec![
            Tick { time_msc: 1000, bid: 9.8, ask: 10.0, volume: 0.0 },
            Tick { time_msc: 2000, bid: 10.0, ask: 10.2, volume: 0.0 }, // duplicate boundary
        ];
        let merged = merge_ticks(&a, &b);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].time_msc, 1000);
        assert_eq!(merged[1].time_msc, 2000);
        assert_eq!(merged[2].time_msc, 3000);
    }
}
