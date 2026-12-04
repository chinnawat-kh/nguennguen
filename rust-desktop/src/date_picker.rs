use crate::language::Language;
use eframe::egui;

const MONTHS: [&str; 12] = [
    "มกราคม",
    "กุมภาพันธ์",
    "มีนาคม",
    "เมษายน",
    "พฤษภาคม",
    "มิถุนายน",
    "กรกฎาคม",
    "สิงหาคม",
    "กันยายน",
    "ตุลาคม",
    "พฤศจิกายน",
    "ธันวาคม",
];
const DAYS: usize = 7;
const CELL: f32 = 34.0;
const GAP: f32 = 3.0;
const WIDTH: f32 = CELL * DAYS as f32 + GAP * (DAYS - 1) as f32;

fn local_today() -> String {
    rusqlite::Connection::open_in_memory()
        .and_then(|db| db.query_row("SELECT date('now','localtime')", [], |row| row.get(0)))
        .unwrap_or_default()
}

pub fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        1..=12 => 31,
        _ => 0,
    }
}

fn monday_index(year: u32, month: u32) -> usize {
    let past_years = year - 1;
    let days_before_year = past_years * 365 + past_years / 4 - past_years / 100 + past_years / 400;
    let days_before_month: u32 = (1..month).map(|m| days_in_month(year, m)).sum();
    ((days_before_year + days_before_month) % 7) as usize
}

pub fn input(ui: &mut egui::Ui, id: &str, value: &mut String, language: Language) -> bool {
    input_response(ui, id, value, language).0
}

pub fn input_response(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut String,
    language: Language,
) -> (bool, egui::Id) {
    ui.push_id(id, |ui| {
        let field = ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(104.0)
                .min_size(egui::vec2(0.0, super::CONTROL_SIZE))
                .vertical_align(egui::Align::Center)
                .margin(egui::Margin::symmetric(7, 6))
                .hint_text("YYYY-MM-DD"),
        );
        let mut changed = field.changed();
        let mut selected = None;
        let state_key = ui.id().with("month");
        let today_key = ui.id().with("today");
        let parent_layer = ui.layer_id();
        let popup = egui::containers::menu::MenuButton::from_button(
            egui::Button::new("").min_size(egui::Vec2::splat(super::CONTROL_SIZE)),
        )
        .config(
            egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        )
        .ui(ui, |ui| {
            let popup_layer = ui.layer_id();
            if popup_layer != parent_layer && popup_layer.order == parent_layer.order {
                ui.ctx().set_sublayer(parent_layer, popup_layer);
            }
            ui.set_width(WIDTH);
            let today = ui
                .ctx()
                .data(|data| data.get_temp::<String>(today_key))
                .unwrap_or_else(local_today);
            ui.ctx()
                .data_mut(|data| data.insert_temp(today_key, today.clone()));
            let (year, month) = ui
                .ctx()
                .data(|data| data.get_temp::<(u32, u32)>(state_key))
                .unwrap_or_else(|| {
                    let date = if super::valid_iso_date(value) {
                        value.as_str()
                    } else {
                        today.as_str()
                    };
                    Some(date)
                        .filter(|date| super::valid_iso_date(date))
                        .map(|date| {
                            (
                                date[..4].parse().unwrap_or(2026),
                                date[5..7].parse().unwrap_or(1),
                            )
                        })
                        .unwrap_or((2026, 1))
                });
            let mut next = (year, month);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                if ui
                    .add_enabled(
                        year > 1 || month > 1,
                        egui::Button::new(egui::RichText::new("‹").size(20.0))
                            .min_size(egui::Vec2::splat(CELL)),
                    )
                    .on_hover_text(language.text("เดือนก่อน"))
                    .clicked()
                {
                    next = if month == 1 {
                        (year - 1, 12)
                    } else {
                        (year, month - 1)
                    };
                }
                let names = if language == Language::English {
                    [
                        "January",
                        "February",
                        "March",
                        "April",
                        "May",
                        "June",
                        "July",
                        "August",
                        "September",
                        "October",
                        "November",
                        "December",
                    ]
                } else {
                    MONTHS
                };
                ui.allocate_ui_with_layout(
                    egui::vec2(WIDTH - 2.0 * (CELL + GAP), CELL),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.label(
                            egui::RichText::new(format!("{} {}", names[month as usize - 1], year))
                                .size(16.0)
                                .strong(),
                        );
                    },
                );
                if ui
                    .add_enabled(
                        year < 9999 || month < 12,
                        egui::Button::new(egui::RichText::new("›").size(20.0))
                            .min_size(egui::Vec2::splat(CELL)),
                    )
                    .on_hover_text(language.text("เดือนถัดไป"))
                    .clicked()
                {
                    next = if month == 12 {
                        (year + 1, 1)
                    } else {
                        (year, month + 1)
                    };
                }
            });
            ui.ctx().data_mut(|data| data.insert_temp(state_key, next));
            if next != (year, month) {
                ui.ctx().request_repaint();
            }
            ui.add_space(4.0);
            ui.separator();
            let start = monday_index(year, month);
            egui::Grid::new("day_grid")
                .spacing([GAP, GAP])
                .min_col_width(CELL)
                .show(ui, |ui| {
                    let weekdays = if language == Language::English {
                        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                    } else {
                        ["จ", "อ", "พ", "พฤ", "ศ", "ส", "อา"]
                    };
                    for label in weekdays {
                        ui.allocate_ui_with_layout(
                            egui::vec2(CELL, 22.0),
                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                ui.label(egui::RichText::new(label).weak().strong());
                            },
                        );
                    }
                    ui.end_row();
                    let end = start + days_in_month(year, month) as usize;
                    for index in 0..42 {
                        if !(start..end).contains(&index) {
                            ui.allocate_space(egui::Vec2::splat(CELL));
                        } else {
                            let day = index - start + 1;
                            let date = format!("{year:04}-{month:02}-{day:02}");
                            let is_today = date == today;
                            let is_selected = *value == date;
                            let accent = super::contrast(ui, super::TEAL);
                            let mut text = egui::RichText::new(day.to_string());
                            let mut button = egui::Button::new(text.clone())
                                .frame(false)
                                .corner_radius(8);
                            if is_selected {
                                text = text.strong().color(egui::Color32::WHITE);
                                button = egui::Button::new(text).fill(super::TEAL).corner_radius(8);
                            } else if is_today {
                                text = text.strong().color(accent);
                                button = egui::Button::new(text)
                                    .fill(ui.visuals().window_fill())
                                    .stroke(egui::Stroke::new(1.0_f32, accent))
                                    .corner_radius(8);
                            }
                            if ui
                                .add_sized(egui::Vec2::splat(CELL), button)
                                .on_hover_text(&date)
                                .clicked()
                            {
                                selected = Some(date);
                                ui.close();
                            }
                        }
                        if index % 7 == 6 {
                            ui.end_row();
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                ui.weak(if super::valid_iso_date(value) {
                    value.as_str()
                } else {
                    language.choose("ยังไม่ได้เลือกวันที่", "No date selected")
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            super::valid_iso_date(&today),
                            egui::Button::new(language.text("วันนี้")),
                        )
                        .clicked()
                    {
                        selected = Some(today);
                        ui.close();
                    }
                });
            });
        });
        super::label_icon_button(
            ui,
            popup.0,
            super::OverviewIcon::Calendar,
            language.text("ปฏิทิน"),
        );
        if popup.1.is_none() {
            ui.ctx().data_mut(|data| {
                data.remove::<(u32, u32)>(state_key);
                data.remove::<String>(today_key);
            });
        }
        if let Some(date) = selected {
            changed |= *value != date;
            *value = date;
        }
        (changed, field.id)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_aligns_month_starts_and_handles_century_leap_years() {
        assert_eq!(monday_index(2024, 2), 3);
        assert_eq!(monday_index(2026, 12), 1);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }
}
