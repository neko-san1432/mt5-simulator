use chrono::{Datelike, NaiveDate, Utc};
use egui::{Align2, Color32, FontId, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockMode {
    Hour,
    Minute,
}

#[derive(Debug, Clone)]
pub struct DateTimePickerState {
    pub view_year: i32,
    pub view_month: u32,
    pub selected_date: NaiveDate,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub clock_mode: ClockMode,
}

impl Default for DateTimePickerState {
    fn default() -> Self {
        let today = Utc::now().date_naive();
        Self {
            view_year: today.year(),
            view_month: today.month(),
            selected_date: today,
            hour: 0,
            minute: 0,
            second: 0,
            clock_mode: ClockMode::Hour,
        }
    }
}

impl DateTimePickerState {
    pub fn set_from_timestamp_ms(&mut self, ts_ms: i64) {
        if let Some(dt) = chrono::DateTime::<Utc>::from_timestamp_millis(ts_ms) {
            self.selected_date = dt.date_naive();
            self.view_year = self.selected_date.year();
            self.view_month = self.selected_date.month();
            self.hour = chrono::Timelike::hour(&dt);
            self.minute = chrono::Timelike::minute(&dt);
            self.second = chrono::Timelike::second(&dt);
        }
    }

    pub fn format_datetime(&self) -> String {
        format!(
            "{} {:02}:{:02}:{:02}",
            self.selected_date.format("%Y-%m-%d"),
            self.hour.min(23),
            self.minute.min(59),
            self.second.min(59)
        )
    }
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

/// Renders an interactive monthly calendar grid and returns `Some(date)` when the user clicks a day.
pub fn calendar_grid(
    ui: &mut Ui,
    view_year: &mut i32,
    view_month: &mut u32,
    selected: NaiveDate,
    min_date: Option<NaiveDate>,
    max_date: Option<NaiveDate>,
) -> Option<NaiveDate> {
    let mut picked = None;

    ui.horizontal(|ui| {
        if ui.small_button("<<").on_hover_text("Prev year").clicked() {
            *view_year -= 1;
        }
        if ui.small_button("<").on_hover_text("Prev month").clicked() {
            if *view_month == 1 {
                *view_month = 12;
                *view_year -= 1;
            } else {
                *view_month -= 1;
            }
        }
        ui.add_sized(
            [92.0, 20.0],
            egui::Label::new(egui::RichText::new(format!("{} {}", month_name(*view_month), *view_year)).strong()),
        );
        if ui.small_button(">").on_hover_text("Next month").clicked() {
            if *view_month == 12 {
                *view_month = 1;
                *view_year += 1;
            } else {
                *view_month += 1;
            }
        }
        if ui.small_button(">>").on_hover_text("Next year").clicked() {
            *view_year += 1;
        }
    });

    ui.add_space(3.0);

    let first = NaiveDate::from_ymd_opt(*view_year, *view_month, 1).unwrap_or(selected);
    let lead_blanks = first.weekday().num_days_from_monday() as usize;
    let total_days = days_in_month(*view_year, *view_month);

    egui::Grid::new(ui.make_persistent_id(("cal_grid", *view_year, *view_month)))
        .spacing([2.0, 2.0])
        .show(ui, |ui| {
            for wd in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                ui.add_sized(
                    [26.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(wd)
                            .small()
                            .color(Color32::from_rgb(150, 160, 175)),
                    ),
                );
            }
            ui.end_row();

            let mut col = 0;
            for _ in 0..lead_blanks {
                ui.add_sized([26.0, 22.0], egui::Label::new(""));
                col += 1;
            }
            for day in 1..=total_days {
                let Some(d) = NaiveDate::from_ymd_opt(*view_year, *view_month, day) else {
                    continue;
                };
                let in_range = min_date.is_none_or(|lo| d >= lo)
                    && max_date.is_none_or(|hi| d <= hi);
                let is_sel = d == selected;
                let text = if is_sel {
                    egui::RichText::new(format!("{}", day))
                        .color(Color32::WHITE)
                        .strong()
                } else {
                    egui::RichText::new(format!("{}", day))
                };
                let btn = egui::Button::new(text).fill(if is_sel {
                    Color32::from_rgb(35, 110, 180)
                } else {
                    Color32::TRANSPARENT
                });
                let resp = ui.add_enabled_ui(in_range, |ui| {
                    ui.add_sized([26.0, 22.0], btn)
                });
                if resp.inner.clicked() {
                    picked = Some(d);
                }
                col += 1;
                if col == 7 {
                    ui.end_row();
                    col = 0;
                }
            }
        });

    picked
}

/// Compact clickable date picker button bound to a `YYYY-MM-DD` string.
pub fn date_picker_button(
    ui: &mut Ui,
    id_salt: &str,
    date_str: &mut String,
    width: f32,
) -> bool {
    let popup_id = ui.make_persistent_id(("date_picker_popup", id_salt));
    let view_id = ui.make_persistent_id(("date_picker_view", id_salt));
    let mut changed = false;

    let current = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());

    let btn_resp = ui.add_sized(
        [width, 20.0],
        egui::Button::new(egui::RichText::new(current.format("%Y-%m-%d").to_string()).monospace()),
    );
    if btn_resp.clicked() {
        let was_open = ui.memory(|m| m.is_popup_open(popup_id));
        if was_open {
            ui.memory_mut(|m| m.close_popup());
        } else {
            ui.memory_mut(|m| {
                m.data.insert_temp(view_id, (current.year(), current.month()));
                m.open_popup(popup_id);
            });
        }
    }

    if ui.memory(|m| m.is_popup_open(popup_id)) {
        let (mut vy, mut vm) = ui
            .memory(|m| m.data.get_temp::<(i32, u32)>(view_id))
            .unwrap_or((current.year(), current.month()));

        let pos = btn_resp.rect.left_bottom() + Vec2::new(0.0, 2.0);
        let mut picked = None;
        let area_resp = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    picked = calendar_grid(ui, &mut vy, &mut vm, current, None, None);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.small_button("Today").clicked() {
                            picked = Some(Utc::now().date_naive());
                        }
                        if ui.small_button("Close").clicked() {
                            ui.memory_mut(|m| m.close_popup());
                        }
                    });
                });
            });

        ui.memory_mut(|m| m.data.insert_temp(view_id, (vy, vm)));

        if let Some(d) = picked {
            *date_str = d.format("%Y-%m-%d").to_string();
            changed = true;
            ui.memory_mut(|m| m.close_popup());
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
            || (ui.input(|i| i.pointer.any_click())
                && !btn_resp.hovered()
                && !area_resp.response.hovered())
        {
            ui.memory_mut(|m| m.close_popup());
        }
    }

    changed
}

/// Interactive analog clock linked bidirectionally with `HH : MM : SS` inputs below it.
pub fn analog_clock_picker(
    ui: &mut Ui,
    hour: &mut u32,
    minute: &mut u32,
    second: &mut u32,
    mode: &mut ClockMode,
) {
    let is_pm = *hour >= 12;

    // Mode & AM/PM header
    ui.horizontal(|ui| {
        ui.selectable_value(mode, ClockMode::Hour, "Hour");
        ui.selectable_value(mode, ClockMode::Minute, "Min");
        ui.separator();
        if ui.selectable_label(!is_pm, "AM").clicked() && is_pm {
            *hour -= 12;
        }
        if ui.selectable_label(is_pm, "PM").clicked() && !is_pm {
            *hour = (*hour + 12) % 24;
        }
    });

    ui.add_space(4.0);

    // Analog clock dial
    let size = Vec2::splat(146.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let center = rect.center();
    let radius = size.x * 0.45;
    let p = ui.painter_at(rect);

    p.circle_filled(center, radius + 4.0, Color32::from_rgb(24, 29, 38));
    p.circle_stroke(
        center,
        radius + 4.0,
        Stroke::new(1.2, Color32::from_rgb(65, 76, 96)),
    );

    // Handle pointer click/drag to set hour or minute
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let v = pos - center;
            if v.length() > 8.0 {
                // Angle clockwise from 12 o'clock in [0, TAU)
                let mut ang = v.y.atan2(v.x) + FRAC_PI_2;
                if ang < 0.0 {
                    ang += TAU;
                }
                match *mode {
                    ClockMode::Hour => {
                        let h12 = ((ang / TAU) * 12.0).round() as u32 % 12;
                        *hour = if is_pm { h12 + 12 } else { h12 };
                    }
                    ClockMode::Minute => {
                        let m = ((ang / TAU) * 60.0).round() as u32 % 60;
                        *minute = m;
                    }
                }
            }
        }
    }

    // Hour numbers around dial
    for h in 1..=12_u32 {
        let ang = (h as f32 / 12.0) * TAU - FRAC_PI_2;
        let num_pos = center + Vec2::new(ang.cos(), ang.sin()) * (radius - 13.0);
        let active = *mode == ClockMode::Hour && ((*hour % 12) == (h % 12));
        if active {
            p.circle_filled(num_pos, 10.0, Color32::from_rgb(35, 110, 180));
        }
        p.text(
            num_pos,
            Align2::CENTER_CENTER,
            format!("{}", h),
            FontId::monospace(10.5),
            if active {
                Color32::WHITE
            } else {
                Color32::from_rgb(190, 200, 215)
            },
        );
    }

    // Subtle minute tick marks
    for m in 0..60_u32 {
        if m % 5 == 0 {
            continue;
        }
        let ang = (m as f32 / 60.0) * TAU - FRAC_PI_2;
        let a = center + Vec2::new(ang.cos(), ang.sin()) * (radius - 1.0);
        let b = center + Vec2::new(ang.cos(), ang.sin()) * (radius + 2.0);
        p.line_segment([a, b], Stroke::new(1.0, Color32::from_rgb(75, 85, 102)));
    }

    // Hour & Minute hands
    let hour_frac = ((*hour % 12) as f32) + (*minute as f32 / 60.0);
    let h_ang = (hour_frac / 12.0) * TAU - FRAC_PI_2;
    let m_ang = (*minute as f32 / 60.0) * TAU - FRAC_PI_2;
    let h_col = if *mode == ClockMode::Hour {
        Color32::from_rgb(56, 189, 248)
    } else {
        Color32::from_rgb(170, 182, 200)
    };
    let m_col = if *mode == ClockMode::Minute {
        Color32::from_rgb(250, 204, 21)
    } else {
        Color32::from_rgb(140, 152, 170)
    };

    p.line_segment(
        [
            center,
            center + Vec2::new(h_ang.cos(), h_ang.sin()) * (radius * 0.52),
        ],
        Stroke::new(3.0, h_col),
    );
    p.line_segment(
        [
            center,
            center + Vec2::new(m_ang.cos(), m_ang.sin()) * (radius * 0.74),
        ],
        Stroke::new(2.0, m_col),
    );
    p.circle_filled(center, 3.5, Color32::WHITE);

    ui.add_space(4.0);

    // Linked time input boxes directly below the clock (24h HH:MM:SS)
    ui.horizontal(|ui| {
        ui.label("Time (UTC):");
        let mut h_val = *hour;
        let mut m_val = *minute;
        let mut s_val = *second;
        if ui
            .add(
                egui::DragValue::new(&mut h_val)
                    .range(0..=23)
                    .custom_formatter(|v, _| format!("{:02}", v as u32)),
            )
            .changed()
        {
            *hour = h_val.min(23);
        }
        ui.label(":");
        if ui
            .add(
                egui::DragValue::new(&mut m_val)
                    .range(0..=59)
                    .custom_formatter(|v, _| format!("{:02}", v as u32)),
            )
            .changed()
        {
            *minute = m_val.min(59);
        }
        ui.label(":");
        if ui
            .add(
                egui::DragValue::new(&mut s_val)
                    .range(0..=59)
                    .custom_formatter(|v, _| format!("{:02}", v as u32)),
            )
            .changed()
        {
            *second = s_val.min(59);
        }
    });
}
