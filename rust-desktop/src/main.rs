#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use rusqlite::{Connection, OpenFlags, Result, params};
use std::path::Path;
mod backup;
mod currency;
use currency::Currency;
mod date_picker;
mod drive;
mod language;
use language::Language;
mod period;
#[cfg(test)]
mod ui_workflow;
mod update;
mod workspace;
use period::{Calendar, Period};

struct Transaction {
    id: i64,
    category_id: Option<i64>,
    date: String,
    kind: String,
    satang: i64,
    category: String,
    category_color: Option<egui::Color32>,
    note: String,
}

fn load_workspace(path: &Path) -> Result<(Vec<Transaction>, Vec<Category>)> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let transactions = read_transactions(&db)?;
    let color = if categories_have_color(&db)? {
        "color"
    } else {
        "NULL"
    };
    let mut query = db.prepare(&format!(
        "SELECT id, name, type, {color} FROM categories WHERE deleted_at IS NULL ORDER BY name, id",
    ))?;
    let categories = query
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                color: row
                    .get::<_, Option<String>>(3)?
                    .as_deref()
                    .and_then(category_color),
            })
        })?
        .collect::<Result<Vec<_>>>()?;
    Ok((transactions, categories))
}

fn categories_have_color(db: &Connection) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('categories') WHERE name = 'color')",
        [],
        |row| row.get(0),
    )
}

fn read_transactions(db: &Connection) -> Result<Vec<Transaction>> {
    let color = if categories_have_color(db)? {
        "c.color"
    } else {
        "NULL"
    };
    let mut query = db.prepare(&format!(
        "SELECT t.date, t.type, t.amount_satang, COALESCE(c.name, ''), COALESCE(t.note, ''), t.id, t.category_id, {color}
         FROM transactions t LEFT JOIN categories c ON t.category_id = c.id
         WHERE t.deleted_at IS NULL ORDER BY t.date DESC, t.id DESC",
    ))?;
    query
        .query_map([], |row| {
            Ok(Transaction {
                date: row.get(0)?,
                kind: row.get(1)?,
                satang: row.get(2)?,
                category: row.get(3)?,
                note: row.get(4)?,
                id: row.get(5)?,
                category_id: row.get(6)?,
                category_color: row
                    .get::<_, Option<String>>(7)?
                    .as_deref()
                    .and_then(category_color),
            })
        })?
        .collect()
}

fn category_color(value: &str) -> Option<egui::Color32> {
    let hex = value.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(egui::Color32::from_rgb(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

struct Category {
    id: i64,
    name: String,
    kind: String,
    color: Option<egui::Color32>,
}

struct CategoryDraft {
    id: Option<i64>,
    name: String,
    kind: String,
    color: String,
}

const CATEGORY_SWATCHES: [(&str, &str, &str); 8] = [
    ("#0c675b", "เขียว", "Green"),
    ("#2563eb", "น้ำเงิน", "Blue"),
    ("#0891b2", "ฟ้า", "Cyan"),
    ("#7c3aed", "ม่วง", "Purple"),
    ("#db2777", "ชมพู", "Pink"),
    ("#dc2626", "แดง", "Red"),
    ("#ea580c", "ส้ม", "Orange"),
    ("#64748b", "เทา", "Slate"),
];

fn color_hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn save_category_record(
    db: &mut Connection,
    draft: &CategoryDraft,
) -> std::result::Result<(), String> {
    let name = draft.name.trim();
    if name.is_empty() || name.encode_utf16().count() > 100 {
        return Err("กรอกชื่อหมวดหมู่ 1–100 ตัวอักษร".into());
    }
    let color = category_color(draft.color.trim())
        .map(color_hex)
        .ok_or("กรอกรหัสสีในรูปแบบ #RRGGBB")?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    if !categories_have_color(&tx).map_err(|e| e.to_string())? {
        tx.execute("ALTER TABLE categories ADD COLUMN color TEXT", [])
            .map_err(|e| e.to_string())?;
    }
    let has_column = |column: &str| {
        tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('categories') WHERE name = ?1)",
            [column],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|e| e.to_string())
    };
    let has_timestamp = has_column("updated_at")?;
    let timestamp = "datetime('now','localtime')";
    let changed = if let Some(id) = draft.id {
        let update = if has_timestamp {
            ", updated_at=datetime('now','localtime')"
        } else {
            ""
        };
        tx.execute(
            &format!(
                "UPDATE categories SET name=?1, color=?2{update} WHERE id=?3 AND deleted_at IS NULL"
            ),
            params![name, color, id],
        )
    } else {
        let mut columns = vec!["name", "type", "color"];
        let mut values = vec!["?1", "?2", "?3"];
        for (column, value) in [
            ("icon", "'Tag'"),
            ("sync_id", "lower(hex(randomblob(16)))"),
            ("updated_at", timestamp),
        ] {
            if has_column(column)? {
                columns.push(column);
                values.push(value);
            }
        }
        tx.execute(
            &format!(
                "INSERT INTO categories ({}) VALUES ({})",
                columns.join(","),
                values.join(",")
            ),
            params![name, draft.kind, color],
        )
    }
    .map_err(|e| e.to_string())?;
    if changed != 1 {
        return Err("ไม่พบหมวดหมู่ที่จะบันทึก".into());
    }
    tx.commit().map_err(|e| e.to_string())
}

#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Overview,
    Transactions,
    Categories,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum BalanceScope {
    #[default]
    Month,
    Year,
    All,
}

impl BalanceScope {
    fn label(self, language: Language) -> &'static str {
        match self {
            Self::Month => language.text("เดือนนี้"),
            Self::Year => language.text("ปีนี้"),
            Self::All => language.text("ทั้งหมด"),
        }
    }

    fn period(self) -> Option<Period> {
        match self {
            Self::Month => Some(Period::Month),
            Self::Year => Some(Period::Year),
            Self::All => None,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum SettingsPage {
    #[default]
    Appearance,
    Files,
    Backup,
    Drive,
    Help,
    Updates,
}

#[derive(Default)]
struct Draft {
    id: Option<i64>,
    category_id: Option<i64>,
    kind: String,
    date: String,
    amount: String,
    note: String,
    error: Option<String>,
    attempted_save: bool,
    dirty: bool,
    discard: bool,
}

fn parse_amount(amount: &str) -> Option<i64> {
    let (whole, fraction) = amount.trim().split_once('.').unwrap_or((amount.trim(), ""));
    if whole.is_empty()
        || !whole.bytes().all(|c| c.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<i64>().ok()?.checked_mul(100)?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()? * 10,
        _ => fraction.parse::<i64>().ok()?,
    };
    whole
        .checked_add(fraction)
        .filter(|value| *value > 0 && *value <= 9_007_199_254_740_991)
}

fn valid_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year = value[..4].parse::<u32>().unwrap_or(0);
    let month = value[5..7].parse::<u32>().unwrap_or(0);
    let day = value[8..].parse::<u32>().unwrap_or(0);
    let max_day = date_picker::days_in_month(year, month);
    year > 0 && (1..=max_day).contains(&day)
}

fn chart_tick_step(peak: i128) -> i128 {
    let target = peak.max(100).div_euclid(4) + i128::from(peak.max(100) % 4 != 0);
    let mut base = 10_i128;
    while target > base * 10 {
        base *= 10;
    }
    [base, base * 2, base * 5 / 2, base * 5, base * 10]
        .into_iter()
        .find(|&step| step >= target)
        .unwrap_or(base * 10)
}

fn chart_tick_label(satang: i128) -> String {
    let baht = satang as f64 / 100.0;
    for (scale, suffix) in [(1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if baht >= scale {
            let value = format!("{:.2}", baht / scale);
            return format!(
                "{}{suffix}",
                value.trim_end_matches('0').trim_end_matches('.')
            );
        }
    }
    format!("{baht:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn cash_flow(
    ui: &mut egui::Ui,
    months: &[String],
    rows: &[Transaction],
    language: Language,
    currency: Currency,
) {
    let baht = |amount| format_money(amount, currency);
    let mut totals = vec![(0_i128, 0_i128); months.len()];
    for row in rows {
        if let Some(index) = months.iter().position(|month| row.date.starts_with(month)) {
            match row.kind.as_str() {
                "income" => totals[index].0 += i128::from(row.satang),
                "expense" => totals[index].1 += i128::from(row.satang),
                _ => {}
            }
        }
    }
    let peak = totals
        .iter()
        .map(|&(income, expense)| income.max(expense))
        .max()
        .unwrap_or(0);
    dashboard_card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.weak(language.choose("ย้อนหลัง 6 เดือน", "Last 6 months"));
        ui.heading(language.choose("แนวโน้มรายรับและรายจ่าย", "Cash flow trend"));
        if peak <= 0 {
            ui.set_min_height(273.0);
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                friendly_badge(ui, OverviewIcon::Trend, true);
                ui.add_space(6.0);
                ui.strong(language.choose("มาดูเงินเข้า–ออกกัน", "See your money in and out"));
                ui.weak(language.choose(
                    "เมื่อมีรายการ กราฟย้อนหลัง 6 เดือนจะแสดงที่นี่",
                    "Your six-month chart will appear here once you add a transaction.",
                ));
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.colored_label(contrast(ui, TEAL), language.text("รายรับ"));
            ui.colored_label(contrast(ui, RED), language.text("รายจ่าย"));
            ui.weak(format!(
                "{}: {}",
                language.choose("หน่วย", "Unit"),
                currency.code()
            ));
        });
        let tick = chart_tick_step(peak);
        let ceiling = tick * 4;
        let plot_height = 184.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), plot_height + 36.0),
            egui::Sense::hover(),
        );
        let tick_font = egui::FontId::proportional(11.0);
        let tick_color = contrast(ui, MUTED);
        let ticks: Vec<_> = (0..=4)
            .map(|step| {
                ui.painter().layout_no_wrap(
                    chart_tick_label(tick * step),
                    tick_font.clone(),
                    tick_color,
                )
            })
            .collect();
        let label_width = ticks
            .iter()
            .map(|tick| tick.size().x)
            .fold(0.0_f32, f32::max);
        let plot_left = rect.left() + label_width + 10.0;
        let width = (rect.right() - plot_left).max(0.0) / months.len().max(1) as f32;
        let baseline = rect.bottom() - 24.0;
        for (step, label) in ticks.into_iter().enumerate() {
            let y = baseline - plot_height * step as f32 / 4.0;
            ui.painter().hline(
                plot_left..=rect.right(),
                y,
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            ui.painter().galley(
                egui::pos2(plot_left - 8.0 - label.size().x, y - label.size().y / 2.0),
                label,
                tick_color,
            );
        }
        for (index, (month, (income, expense))) in months.iter().zip(totals).enumerate() {
            let center = plot_left + width * (index as f32 + 0.5);
            let bar_width = (width * 0.26).min(24.0);
            let slot = egui::Rect::from_min_size(
                egui::pos2(center - width / 2.0, rect.top()),
                egui::vec2(width, rect.height()),
            );
            ui.interact(
                slot,
                ui.id().with(("cash_flow", index)),
                egui::Sense::hover(),
            )
            .on_hover_text(format!(
                "{month}\n{} {}\n{} {}",
                language.text("รายรับ"),
                baht(income),
                language.text("รายจ่าย"),
                baht(expense)
            ));
            for (value, left, color) in [
                (income, center - bar_width - 2.0, TEAL),
                (expense, center + 2.0, RED),
            ] {
                let height = (value.max(0) as f64 / ceiling as f64) as f32 * plot_height;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(left, baseline - height),
                        egui::vec2(bar_width, height),
                    ),
                    3,
                    contrast(ui, color),
                );
            }
            ui.painter().text(
                egui::pos2(center, baseline + 6.0),
                egui::Align2::CENTER_TOP,
                if width < 55.0 {
                    month.get(5..).unwrap_or(month)
                } else {
                    month
                },
                egui::FontId::proportional(11.0),
                contrast(ui, MUTED),
            );
        }
    });
}

fn write_transaction(db: &mut Connection, draft: &Draft) -> std::result::Result<(), String> {
    let amount =
        parse_amount(&draft.amount).ok_or("กรอกจำนวนเงินมากกว่า 0 และใช้ทศนิยมไม่เกิน 2 ตำแหน่ง")?;
    let valid_date = draft.date.len() == 10
        && draft.date.as_bytes()[4] == b'-'
        && draft.date.as_bytes()[7] == b'-'
        && draft
            .date
            .bytes()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && !draft.date.starts_with("0000");
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let normalized: Option<String> = tx
        .query_row("SELECT date(?1, '+0 days')", [&draft.date], |row| {
            row.get(0)
        })
        .map_err(|e| e.to_string())?;
    if !valid_date || normalized.as_deref() != Some(&draft.date) {
        return Err("กรอกวันที่จริงในรูปแบบ YYYY-MM-DD".into());
    }
    if draft.note.encode_utf16().count() > 500 {
        return Err("หมายเหตุต้องไม่เกิน 500 ตัวอักษร".into());
    }
    if !matches!(draft.kind.as_str(), "income" | "expense") {
        return Err("เลือกประเภทรายการ".into());
    }
    let category_id = draft.category_id.ok_or("เลือกหมวดหมู่")?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE id=?1 AND type=?2 AND deleted_at IS NULL)",
        params![category_id, draft.kind], |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if !exists {
        return Err("เลือกหมวดหมู่ให้ตรงกับประเภทรายการ".into());
    }
    let changed = if let Some(id) = draft.id {
        tx.execute(
            "UPDATE transactions SET type=?1, amount_satang=?2, category_id=?3, date=?4, note=?5,
             updated_at=datetime('now','localtime') WHERE id=?6 AND deleted_at IS NULL",
            params![draft.kind, amount, category_id, draft.date, draft.note, id],
        )
    } else {
        tx.execute(
            "INSERT INTO transactions (type, amount, amount_satang, category_id, date, note, sync_id, updated_at)
             VALUES (?1, 0, ?2, ?3, ?4, ?5, lower(hex(randomblob(16))), datetime('now','localtime'))",
            params![draft.kind, amount, category_id, draft.date, draft.note],
        )
    }.map_err(|e| e.to_string())?;
    if changed != 1 {
        return Err("ไม่พบรายการที่จะบันทึก".into());
    }
    tx.commit().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn category_colors_persist_for_create_and_edit() -> rusqlite::Result<()> {
        let mut db = rusqlite::Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE categories (
            id INTEGER PRIMARY KEY, name TEXT, type TEXT, deleted_at TEXT
        );",
        )?;
        let mut draft = super::CategoryDraft {
            id: None,
            name: "Travel".into(),
            kind: "expense".into(),
            color: "#7C3AED".into(),
        };
        super::save_category_record(&mut db, &draft).unwrap();
        draft.id = Some(db.last_insert_rowid());
        let stored = |db: &rusqlite::Connection| {
            db.query_row("SELECT color FROM categories", [], |r| {
                r.get::<_, String>(0)
            })
        };
        assert_eq!(stored(&db)?, "#7c3aed");
        draft.color = "#ea580c".into();
        super::save_category_record(&mut db, &draft).unwrap();
        assert_eq!(stored(&db)?, "#ea580c");
        draft.color = "invalid".into();
        assert!(super::save_category_record(&mut db, &draft).is_err());
        assert_eq!(stored(&db)?, "#ea580c");
        Ok(())
    }

    #[test]
    fn expense_palette_preserves_existing_colors_and_distinguishes_missing_ones() {
        let blue = eframe::egui::Color32::from_rgb(37, 99, 235);
        let groups = super::expense_colors(
            [
                ("A", (100, None)),
                ("B", (200, None)),
                ("C", (300, Some(blue))),
            ]
            .into(),
        );
        assert_eq!(groups[2].1.1, blue);
        assert_ne!(groups[0].1.1, blue);
        assert_ne!(groups[0].1.1, groups[1].1.1);
    }

    #[test]
    fn chart_axis_starts_at_zero_and_uses_round_steps() {
        assert_eq!(super::chart_tick_label(0), "0");
        assert_eq!(super::chart_tick_label(125), "1.25");
        assert_eq!(super::chart_tick_label(250_000), "2.5K");
        assert_eq!(super::chart_tick_step(3_500_000), 1_000_000);
        assert!(super::chart_tick_step(0) > 0);
    }

    use super::*;

    #[test]
    fn reads_v3_amounts_and_excludes_deleted_transactions() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE transactions (
                 id INTEGER PRIMARY KEY, date TEXT, type TEXT, amount_satang INTEGER,
                 category_id INTEGER, note TEXT, deleted_at TEXT
             );
             INSERT INTO categories VALUES (1, 'อาหาร');
             INSERT INTO transactions VALUES
                 (1, '2026-01-02', 'expense', 12345, 1, NULL, NULL),
                 (2, '2026-01-03', 'expense', 200, 1, NULL, '2026-01-04'),
                 (3, '2026-01-05', 'income', 50000, NULL, 'Cash', NULL);",
        )?;
        let rows = read_transactions(&db)?;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].category, "");
        assert_eq!(rows[1].category, "อาหาร");
        assert_eq!(baht(-i128::from(rows[1].satang)), "-123.45 THB");
        Ok(())
    }

    #[test]
    fn writes_exact_satang_and_rejects_invalid_dates_without_changing_rows() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT, type TEXT, deleted_at TEXT);
             CREATE TABLE transactions (
                 id INTEGER PRIMARY KEY, date TEXT, type TEXT, amount INTEGER NOT NULL,
                 amount_satang INTEGER, category_id INTEGER, note TEXT, deleted_at TEXT,
                 sync_id TEXT UNIQUE, updated_at TEXT
             );
             INSERT INTO categories VALUES (1, 'Food', 'expense', NULL);",
        )?;
        let mut draft = Draft {
            category_id: Some(1),
            kind: "expense".into(),
            amount: "12.37".into(),
            date: "2024-02-29".into(),
            ..Default::default()
        };
        write_transaction(&mut db, &draft).expect("valid transaction");
        let rows = read_transactions(&db)?;
        assert_eq!(rows[0].satang, 1237);
        draft.id = Some(rows[0].id);
        draft.date = "2025-02-29".into();
        draft.amount = "51.08".into();
        assert!(write_transaction(&mut db, &draft).is_err());
        assert_eq!(read_transactions(&db)?[0].satang, 1237);
        draft.date = "2025-03-01".into();
        write_transaction(&mut db, &draft).expect("valid edit");
        assert_eq!(read_transactions(&db)?[0].satang, 5108);
        Ok(())
    }
}

#[cfg(test)]
fn baht(satang: i128) -> String {
    format_money(satang, Currency::Thb)
}

fn format_money(satang: i128, currency: Currency) -> String {
    let absolute = satang.unsigned_abs();
    let sign = if satang < 0 { "-" } else { "" };
    let whole = (absolute / 100).to_string();
    let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}.{:02} {}", absolute % 100, currency.code())
}

#[derive(Default)]
struct Desktop {
    currency: Currency,
    logo: Option<egui::TextureHandle>,
    balance_scope: BalanceScope,
    transactions: Vec<Transaction>,
    file: Option<std::path::PathBuf>,
    search: String,
    error: Option<String>,
    kind: KindFilter,
    page: Page,
    categories: Vec<Category>,
    editable: bool,
    draft: Option<Draft>,
    delete_id: Option<i64>,
    category_draft: Option<CategoryDraft>,
    category_delete: Option<i64>,
    budget: Option<(String, i64)>,
    budget_draft: Option<String>,
    dialog_error: Option<String>,
    from_date: String,
    to_date: String,
    show_date_range: bool,
    period: Period,
    calendar: Option<Calendar>,
    day_checked_at: Option<std::time::Instant>,
    transaction_period: Option<Period>,
    filter_category: Option<i64>,
    sort: TransactionSort,
    list_page: usize,
    dark: bool,
    language: Language,
    settings: bool,
    settings_page: SettingsPage,
    update_check: update::Check,
    notice: Option<String>,
    restore: Option<backup::Backup>,
    drive_import: Option<std::sync::mpsc::Receiver<std::result::Result<DriveOutcome, String>>>,
    drive_source: Option<std::path::PathBuf>,
    drive_publish_confirm: bool,
    launch_override: bool,
    feedback: Option<(&'static str, std::time::Instant)>,
    restore_from_drive: bool,
}

const PREFERENCES_KEY: &str = "nguennguen_workspace";

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Preferences {
    language: Language,
    dark: bool,
    last_workspace: Option<std::path::PathBuf>,
}

fn totals<'a>(rows: impl IntoIterator<Item = &'a Transaction>) -> (i128, i128) {
    rows.into_iter()
        .fold((0, 0), |(income, expense), row| match row.kind.as_str() {
            "income" => (income + i128::from(row.satang), expense),
            "expense" => (income, expense + i128::from(row.satang)),
            _ => (income, expense),
        })
}

enum DriveOutcome {
    Downloaded(backup::Backup),
    Published(String),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum TransactionSort {
    #[default]
    Newest,
    Oldest,
    Highest,
    Lowest,
}

impl TransactionSort {
    const OPTIONS: [(Self, &'static str); 4] = [
        (Self::Newest, "ล่าสุดก่อน"),
        (Self::Oldest, "เก่าสุดก่อน"),
        (Self::Highest, "จำนวนเงินมากไปน้อย"),
        (Self::Lowest, "จำนวนเงินน้อยไปมาก"),
    ];
}

#[derive(Default, PartialEq)]
enum KindFilter {
    #[default]
    All,
    Income,
    Expense,
}

// Match the Electron palette in src/renderer/src/assets/main.css.
const INK: egui::Color32 = egui::Color32::from_rgb(0x18, 0x20, 0x2f);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x57, 0x67, 0x7d);
const TEAL: egui::Color32 = egui::Color32::from_rgb(0x0f, 0x76, 0x6e);
const RED: egui::Color32 = egui::Color32::from_rgb(0xbe, 0x12, 0x3c);
const SLATE_950: egui::Color32 = egui::Color32::from_rgb(0x02, 0x06, 0x17);
const MINT: egui::Color32 = egui::Color32::from_rgb(0x6e, 0xe7, 0xb7);
const FOCUS: egui::Color32 = egui::Color32::from_rgb(0x0f, 0x76, 0x6e);
const ELECTRON_LOGO: &[u8] = include_bytes!("../../src/renderer/src/assets/logo.png");

fn apply_theme(ctx: &egui::Context, dark: bool) {
    use egui::{Color32, FontId, TextStyle};
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size = egui::vec2(42.0, 30.0);
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(22.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (canvas, surface, edge, control, hover, selected, selection_ink) = if dark {
        (
            Color32::from_rgb(0x0b, 0x10, 0x18),
            Color32::from_rgb(0x13, 0x1b, 0x26),
            Color32::from_rgb(0x33, 0x41, 0x55),
            Color32::from_rgb(0x15, 0x1d, 0x29),
            Color32::from_rgb(0x22, 0x2c, 0x3b),
            Color32::from_rgb(0x2c, 0x3a, 0x4c),
            Color32::from_rgb(0xe8, 0xed, 0xf7),
        )
    } else {
        (
            Color32::from_rgb(0xf3, 0xf5, 0xf7),
            Color32::WHITE,
            Color32::from_rgb(0xe2, 0xe8, 0xf0),
            Color32::from_rgb(0xf8, 0xfa, 0xfc),
            Color32::from_rgb(0xf1, 0xf5, 0xf9),
            Color32::from_rgb(0xe2, 0xe8, 0xf0),
            SLATE_950,
        )
    };
    visuals.panel_fill = canvas;
    visuals.window_fill = surface;
    visuals.extreme_bg_color = surface;
    visuals.text_edit_bg_color = Some(control);
    visuals.faint_bg_color = control;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, edge);
    visuals.window_corner_radius = 14.into();
    visuals.menu_corner_radius = 10.into();
    visuals.override_text_color = None;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, edge);
    visuals.widgets.noninteractive.fg_stroke.color = if dark {
        Color32::from_rgb(0xe8, 0xed, 0xf7)
    } else {
        INK
    };
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, control),
        (&mut visuals.widgets.hovered, hover),
        (&mut visuals.widgets.active, selected),
        (&mut visuals.widgets.open, selected),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.corner_radius = 12.into();
        widget.fg_stroke.color = if dark { selection_ink } else { INK };
    }
    visuals.widgets.active.bg_stroke = egui::Stroke::new(
        1.0_f32,
        if dark {
            Color32::from_rgb(0x5e, 0xcb, 0xb9)
        } else {
            FOCUS
        },
    );
    visuals.selection.bg_fill = selected;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, selection_ink);
    style.visuals = visuals;
    ctx.set_style(style);
}

fn primary(ui: &mut egui::Ui, label: &str) -> egui::Response {
    primary_with_height(ui, label, 36.0)
}

fn primary_with_height(ui: &mut egui::Ui, label: &str, height: f32) -> egui::Response {
    use egui::Color32;
    let (normal, hover, text) = if ui.visuals().dark_mode {
        (
            Color32::from_rgb(0xf8, 0xfa, 0xfc),
            Color32::from_rgb(0xe2, 0xe8, 0xf0),
            Color32::from_rgb(0x0f, 0x17, 0x2a),
        )
    } else {
        (
            Color32::from_rgb(0x11, 0x18, 0x27),
            Color32::from_rgb(0x33, 0x41, 0x55),
            Color32::WHITE,
        )
    };
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = normal;
        widgets.hovered.weak_bg_fill = hover;
        widgets.active.weak_bg_fill = hover;
        widgets.inactive.bg_stroke = egui::Stroke::NONE;
        widgets.hovered.bg_stroke = egui::Stroke::NONE;
        ui.add(
            egui::Button::new(egui::RichText::new(label).strong().color(text))
                .corner_radius(13)
                .min_size(egui::vec2(0.0, height)),
        )
    })
    .inner
}

fn settings_section(ui: &mut egui::Ui, title: &str, description: &str) {
    ui.label(egui::RichText::new(title).size(19.0).strong());
    ui.weak(description);
    ui.add_space(12.0);
}

fn settings_action(
    ui: &mut egui::Ui,
    icon: OverviewIcon,
    title: &str,
    description: &str,
    action: &str,
) -> bool {
    let width = ui.available_width();
    let wide = width >= 400.0;
    let mut clicked = false;
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .corner_radius(12)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                friendly_badge(ui, icon, true);
                let text_width = (ui.available_width() - if wide { 116.0 } else { 0.0 }).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(text_width);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(egui::Label::new(egui::RichText::new(title).strong()).wrap());
                        ui.add(egui::Label::new(egui::RichText::new(description).weak()).wrap());
                    },
                );
                if wide {
                    clicked = ui
                        .add_sized([100.0, CONTROL_SIZE], egui::Button::new(action))
                        .on_hover_text(title)
                        .clicked();
                }
            });
            if !wide {
                ui.add_space(6.0);
                clicked = ui.button(action).on_hover_text(title).clicked();
            }
        });
    clicked
}

fn contrast(ui: &egui::Ui, color: egui::Color32) -> egui::Color32 {
    if !ui.visuals().dark_mode {
        return color;
    }
    match color {
        TEAL => egui::Color32::from_rgb(108, 221, 195),
        RED => egui::Color32::from_rgb(255, 150, 165),
        INK => ui.visuals().text_color(),
        MUTED => ui.visuals().weak_text_color(),
        _ => color,
    }
}

fn card(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().window_fill())
        .corner_radius(14)
        .inner_margin(18)
        .stroke(egui::Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
}

#[derive(Clone, Copy)]
enum OverviewIcon {
    Wallet,
    Income,
    Expense,
    Edit,
    Search,
    Calendar,
    Trash,
    Home,
    List,
    Tag,
    Trend,
    Sliders,
    File,
    Download,
    Cloud,
    Help,
}

fn paint_overview_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    icon: OverviewIcon,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.55_f32, color);
    let p = |x, y| center + egui::vec2(x, y);
    let path = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        OverviewIcon::Wallet => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-7.0, -5.0), p(7.0, 6.0)),
                2,
                stroke,
                egui::StrokeKind::Middle,
            );
            path(&[(-6.0, -5.0), (4.0, -8.0), (5.0, -5.0)]);
            path(&[(7.0, -1.0), (2.0, -1.0), (2.0, 3.0), (7.0, 3.0)]);
        }
        OverviewIcon::Income => {
            path(&[(4.5, -4.5), (-4.5, 4.5)]);
            path(&[(-4.5, -1.0), (-4.5, 4.5), (1.0, 4.5)]);
        }
        OverviewIcon::Expense => {
            path(&[(-4.5, 4.5), (4.5, -4.5)]);
            path(&[(-1.0, -4.5), (4.5, -4.5), (4.5, 1.0)]);
        }
        OverviewIcon::Edit => {
            path(&[
                (-6.0, 6.0),
                (-5.0, 1.5),
                (3.5, -7.0),
                (7.0, -3.5),
                (-1.5, 5.0),
                (-6.0, 6.0),
            ]);
            path(&[(1.5, -5.0), (5.0, -1.5)]);
        }
        OverviewIcon::Search => {
            painter.circle_stroke(p(-1.5, -1.5), 5.0, stroke);
            path(&[(2.0, 2.0), (6.3, 6.3)]);
        }
        OverviewIcon::Calendar => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-7.0, -5.5), p(7.0, 7.0)),
                2,
                stroke,
                egui::StrokeKind::Middle,
            );
            path(&[(-4.0, -7.5), (-4.0, -3.0)]);
            path(&[(4.0, -7.5), (4.0, -3.0)]);
            path(&[(-7.0, -1.0), (7.0, -1.0)]);
        }
        OverviewIcon::Trash => {
            path(&[(-7.0, -4.5), (7.0, -4.5)]);
            path(&[(-5.0, -4.5), (-4.3, 7.0), (4.3, 7.0), (5.0, -4.5)]);
            path(&[(-2.5, -4.5), (-2.5, -7.0), (2.5, -7.0), (2.5, -4.5)]);
            path(&[(0.0, -1.5), (0.0, 4.0)]);
        }
        OverviewIcon::Home => {
            path(&[(-8.0, -0.5), (0.0, -8.0), (8.0, -0.5)]);
            path(&[
                (-6.0, -2.5),
                (-6.0, 7.0),
                (-2.0, 7.0),
                (-2.0, 2.0),
                (2.0, 2.0),
                (2.0, 7.0),
                (6.0, 7.0),
                (6.0, -2.5),
            ]);
        }
        OverviewIcon::List => {
            for y in [-5.0, 0.0, 5.0] {
                painter.circle_filled(p(-6.0, y), 1.0, color);
                path(&[(-2.0, y), (7.0, y)]);
            }
        }
        OverviewIcon::Tag => {
            path(&[
                (-7.0, -7.0),
                (0.0, -7.0),
                (7.0, 0.0),
                (0.0, 7.0),
                (-7.0, 0.0),
                (-7.0, -7.0),
            ]);
            painter.circle_filled(p(-3.5, -3.5), 1.0, color);
        }
        OverviewIcon::Trend => {
            path(&[(-7.0, -6.0), (-7.0, 7.0), (7.0, 7.0)]);
            path(&[(-4.0, 2.0), (-1.0, -1.0), (2.0, 0.5), (7.0, -5.0)]);
        }
        OverviewIcon::Sliders => {
            for (y, x) in [(-5.0, -3.0), (0.0, 3.0), (5.0, 0.0)] {
                path(&[(-7.0, y), (7.0, y)]);
                painter.circle_filled(p(x, y), 2.3, color);
            }
        }
        OverviewIcon::File => {
            path(&[
                (-5.0, -7.0),
                (1.0, -7.0),
                (6.0, -2.0),
                (6.0, 7.0),
                (-5.0, 7.0),
                (-5.0, -7.0),
            ]);
            path(&[(1.0, -7.0), (1.0, -2.0), (6.0, -2.0)]);
        }
        OverviewIcon::Download => {
            path(&[(0.0, -7.0), (0.0, 3.0)]);
            path(&[(-4.0, -1.0), (0.0, 3.0), (4.0, -1.0)]);
            path(&[(-7.0, 4.0), (-7.0, 7.0), (7.0, 7.0), (7.0, 4.0)]);
        }
        OverviewIcon::Cloud => {
            path(&[
                (-6.0, 5.0),
                (-8.0, 3.0),
                (-8.0, 0.0),
                (-6.0, -2.0),
                (-4.0, -2.0),
                (-2.0, -6.0),
                (2.0, -6.0),
                (5.0, -3.0),
                (5.0, -1.0),
                (8.0, 0.0),
                (9.0, 3.0),
                (7.0, 5.0),
                (-6.0, 5.0),
            ]);
        }
        OverviewIcon::Help => {
            painter.circle_stroke(center, 7.0, stroke);
            path(&[
                (-2.0, -2.0),
                (-1.0, -4.0),
                (2.0, -4.0),
                (3.0, -2.0),
                (0.0, 0.0),
                (0.0, 1.0),
            ]);
            painter.circle_filled(p(0.0, 4.0), 1.0, color);
        }
    }
}

fn friendly_badge(ui: &mut egui::Ui, icon: OverviewIcon, cool: bool) {
    let (fill, ink) = match (ui.visuals().dark_mode, cool) {
        (false, false) => (0xdff5e9, 0x0f6652),
        (false, true) => (0xe5ebff, 0x4654a5),
        (true, false) => (0x1b3c37, 0x91e7c4),
        (true, true) => (0x292e57, 0xbac4ff),
    };
    let rgb = |hex: u32| egui::Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(42.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 14, rgb(fill));
    paint_overview_icon(ui.painter(), rect.center(), icon, rgb(ink));
}

fn sidebar_item(ui: &mut egui::Ui, label: &str, icon: OverviewIcon, selected: bool) -> bool {
    let button = ui.add(
        egui::Button::selectable(selected, "")
            .min_size(egui::vec2(ui.available_width(), 40.0))
            .corner_radius(12),
    );
    button.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let ink = ui.visuals().text_color();
    paint_overview_icon(
        ui.painter(),
        button.rect.left_center() + egui::vec2(19.0, 0.0),
        icon,
        if selected {
            contrast(ui, TEAL)
        } else {
            ui.visuals().weak_text_color()
        },
    );
    ui.painter().text(
        button.rect.left_center() + egui::vec2(36.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        ink,
    );
    button.clicked()
}

fn label_icon_button(
    ui: &egui::Ui,
    button: egui::Response,
    icon: OverviewIcon,
    label: &str,
) -> egui::Response {
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, button.enabled(), label)
    });
    let tone = if matches!(icon, OverviewIcon::Trash) {
        contrast(ui, RED)
    } else {
        ui.style().interact(&button).fg_stroke.color
    };
    paint_overview_icon(ui.painter(), button.rect.center(), icon, tone);
    button.on_hover_text(label)
}

const CONTROL_SIZE: f32 = 32.0;

fn field_feedback(ui: &mut egui::Ui, show: bool, message: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 17.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_min_height(17.0);
            if show {
                ui.label(
                    egui::RichText::new(message)
                        .size(12.0)
                        .color(contrast(ui, RED)),
                );
            }
        },
    );
}

fn transaction_icon_button(ui: &mut egui::Ui, icon: OverviewIcon, label: &str) -> egui::Response {
    let button = ui.add_sized(egui::Vec2::splat(CONTROL_SIZE), egui::Button::new(""));
    label_icon_button(ui, button, icon, label)
}

fn overview_amount(
    ui: &mut egui::Ui,
    label: &str,
    amount: i128,
    color: egui::Color32,
    size: f32,
    icon: OverviewIcon,
    currency: Currency,
) {
    ui.horizontal(|ui| {
        let wallet = matches!(icon, OverviewIcon::Wallet);
        let side = if wallet { 30.0 } else { 16.0 };
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
        if wallet {
            ui.painter()
                .circle_filled(rect.center(), 15.0, egui::Color32::from_white_alpha(30));
        }
        paint_overview_icon(ui.painter(), rect.center(), icon, color);
        ui.label(egui::RichText::new(label).color(color).size(14.0));
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(format_money(amount, currency))
                .strong()
                .size(size)
                .color(if amount < 0 {
                    egui::Color32::from_rgb(253, 164, 175)
                } else {
                    egui::Color32::WHITE
                }),
        )
        .wrap(),
    );
}

fn dashboard_card(ui: &egui::Ui) -> egui::Frame {
    card(ui).corner_radius(20).inner_margin(20)
}

fn workspace_page_header(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    icon: OverviewIcon,
    action: Option<&str>,
) -> bool {
    let wide = ui.available_width() >= 520.0;
    let mut clicked = false;
    ui.horizontal(|ui| {
        friendly_badge(ui, icon, false);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(title).size(29.0).strong());
            ui.weak(description);
        });
        if wide && let Some(label) = action {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clicked = primary_with_height(ui, label, CONTROL_SIZE).clicked();
            });
        }
    });
    if !wide && let Some(label) = action {
        ui.add_space(4.0);
        clicked = primary_with_height(ui, label, CONTROL_SIZE).clicked();
    }
    ui.add_space(10.0);
    clicked
}

fn read_only_notice(ui: &mut egui::Ui, language: Language) -> bool {
    let accent = contrast(ui, TEAL);
    egui::Frame::new()
        .corner_radius(12)
        .inner_margin(14)
        .fill(ui.visuals().window_fill())
        .stroke(egui::Stroke::new(1.0_f32, accent.gamma_multiply(0.45)))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new(language.text("อ่านอย่างเดียว"))
                    .strong()
                    .color(accent),
            );
            ui.label(language.choose(
                "หากต้องการเพิ่มหรือแก้ไขข้อมูล ให้สร้างสำเนาก่อน ข้อมูลในไฟล์ต้นฉบับจะไม่เปลี่ยน",
                "Create an editable copy to add or edit data. The original file will not change.",
            ));
            ui.add_space(4.0);
            primary_with_height(ui, language.text("สร้างสำเนาสำหรับแก้ไข"), CONTROL_SIZE).clicked()
        })
        .inner
}

fn transaction_columns(
    ui: &mut egui::Ui,
    editable: bool,
    mut cell: impl FnMut(&mut egui::Ui, usize),
) {
    let gap = 12.0;
    let count = if editable { 6 } else { 5 };
    let target = ui.available_width();
    let free = target - gap * (count - 1) as f32 - if editable { 112.0 } else { 0.0 };
    let category = (free * 0.23).min(270.0);
    let widths = [108.0, category, 85.0, 145.0, free - category - 338.0, 112.0];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (index, width) in widths.into_iter().take(count).enumerate() {
            let align = if index == 3 || index == 5 {
                egui::Align::Max
            } else {
                egui::Align::Min
            };
            ui.allocate_ui_with_layout(
                egui::vec2(width, 30.0),
                egui::Layout::top_down(align),
                |ui| {
                    ui.set_width(width);
                    ui.add_space(4.0);
                    cell(ui, index);
                },
            );
        }
    });
}

fn expense_colors(
    groups: std::collections::BTreeMap<&str, (i128, Option<egui::Color32>)>,
) -> Vec<(&str, (i128, egui::Color32))> {
    const PALETTE: [u32; 10] = [
        0x2563eb, 0x0f967e, 0xa855f7, 0xe57a13, 0xdb4276, 0x0891b2, 0x6d8c19, 0x6249bd, 0xd44535,
        0x98702a,
    ];
    let palette =
        PALETTE.map(|rgb| egui::Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
    let mut used: Vec<_> = groups.values().filter_map(|entry| entry.1).collect();
    let mut next = 0;
    groups
        .into_iter()
        .map(|(name, (amount, color))| {
            let color = color.unwrap_or_else(|| {
                let color = palette
                    .iter()
                    .copied()
                    .find(|color| !used.contains(color))
                    .unwrap_or_else(|| {
                        let color = palette[next % palette.len()];
                        next += 1;
                        color
                    });
                used.push(color);
                color
            });
            (name, (amount, color))
        })
        .collect()
}

fn category_palette<'a>(
    categories: &'a [Category],
    kind: &str,
) -> std::collections::BTreeMap<&'a str, egui::Color32> {
    expense_colors(
        categories
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| (c.name.as_str(), (0, c.color)))
            .collect(),
    )
    .into_iter()
    .map(|(name, (_, color))| (name, color))
    .collect()
}

fn balance_background(rect: egui::Rect) -> egui::Shape {
    let radius = 27.0_f32.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let color = |p: egui::Pos2| {
        let x = (p.x - rect.left()) / rect.width();
        let y = (p.y - rect.top()) / rect.height();
        let diagonal = (x + y) / 2.0;
        let glow = (1.0 - egui::vec2((x - 0.85) * 2.1, (y - 0.15) * 2.0).length())
            .max(0.0)
            .powi(2);
        egui::Color32::from_rgb(
            (17.0 + 6.0 * diagonal + 12.0 * glow) as u8,
            (24.0 + 13.0 * diagonal + 76.0 * glow) as u8,
            (39.0 + 45.0 * diagonal + 52.0 * glow) as u8,
        )
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color(rect.center()));
    let mut boundary = Vec::new();
    for (corner, center) in [
        rect.right_top() + egui::vec2(-radius, radius),
        rect.right_bottom() + egui::vec2(-radius, -radius),
        rect.left_bottom() + egui::vec2(radius, -radius),
        rect.left_top() + egui::vec2(radius, radius),
    ]
    .into_iter()
    .enumerate()
    {
        for step in 0..=10 {
            let angle = (corner as f32 - 1.0 + step as f32 / 10.0) * std::f32::consts::FRAC_PI_2;
            boundary.push(center + radius * egui::vec2(angle.cos(), angle.sin()));
        }
    }
    // Subdivide the straight edges so the highlight can fade before the rounded corners.
    for (&start, &end) in boundary.iter().zip(boundary.iter().cycle().skip(1)) {
        for step in 0..(start.distance(end) / 16.0).ceil().max(1.0) as u32 {
            let n = (start.distance(end) / 16.0).ceil().max(1.0);
            let p = start.lerp(end, step as f32 / n);
            mesh.colored_vertex(p, color(p));
        }
    }
    let count = mesh.vertices.len() as u32;
    for i in 1..count {
        mesh.add_triangle(0, i, if i + 1 == count { 1 } else { i + 1 });
    }
    egui::Shape::mesh(mesh)
}

fn dashboard_row(
    ui: &mut egui::Ui,
    threshold: f32,
    fraction: f32,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    let width = ui.available_width();
    if width < threshold {
        left(ui);
        ui.add_space(16.0);
        right(ui);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let first = (width - 16.0) * fraction;
        for (size, draw) in [
            (first, Box::new(left) as Box<dyn FnOnce(&mut egui::Ui)>),
            (width - 16.0 - first, Box::new(right)),
        ] {
            ui.allocate_ui_with_layout(
                egui::vec2(size, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(size);
                    draw(ui);
                },
            );
        }
    });
}

fn expense_ring(
    ui: &mut egui::Ui,
    groups: &[(&str, (i128, egui::Color32))],
    total: i128,
    language: Language,
    currency: Currency,
) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 194.0), egui::Sense::hover());
    let center = rect.center();
    let radius = (width * 0.42).min(88.0);
    let inner = radius * 0.65;
    let tau = std::f32::consts::TAU;
    let mut cursor = 0.0;
    let mut hover = None;
    for &(name, (amount, color)) in groups {
        let sweep = amount as f32 / total as f32 * tau;
        let gap = if groups.len() == 1 {
            0.0
        } else {
            (sweep * 0.18).min(0.026)
        };
        let steps = (sweep * 24.0).ceil().max(2.0) as u32;
        let mut mesh = egui::Mesh::default();
        for step in 0..=steps {
            let angle = cursor + gap + (sweep - 2.0 * gap) * step as f32 / steps as f32;
            let direction = egui::vec2(angle.sin(), -angle.cos());
            mesh.colored_vertex(center + direction * radius, color);
            mesh.colored_vertex(center + direction * inner, color);
            if step > 0 {
                let i = step * 2;
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i + 1, i);
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        if let Some(pos) = response.hover_pos() {
            let offset = pos - center;
            let angle = offset.x.atan2(-offset.y).rem_euclid(tau);
            if (inner..=radius).contains(&offset.length())
                && (cursor + gap..cursor + sweep - gap).contains(&angle)
            {
                hover = Some(format!(
                    "{name}\n{} · {:.1}%",
                    format_money(amount, currency),
                    sweep / tau * 100.0
                ));
            }
        }
        cursor += sweep;
    }
    ui.painter().text(
        center,
        egui::Align2::CENTER_CENTER,
        language.text("รายจ่าย"),
        egui::FontId::proportional(15.0),
        ui.visuals().text_color(),
    );
    if let Some(text) = hover {
        response.on_hover_text(text);
    }
}

impl Desktop {
    fn balance_selector(&mut self, ui: &mut egui::Ui, language: Language) {
        egui::ComboBox::from_id_salt("sidebar_balance_scope")
            .width(66.0)
            .selected_text(self.balance_scope.label(language))
            .show_ui(ui, |ui| {
                for scope in [BalanceScope::Month, BalanceScope::Year, BalanceScope::All] {
                    ui.selectable_value(&mut self.balance_scope, scope, scope.label(language));
                }
            });
    }

    fn navigation_totals(&self) -> (i128, i128) {
        totals(self.transactions.iter().filter(|row| {
            self.balance_scope.period().is_none_or(|period| {
                self.calendar
                    .as_ref()
                    .is_some_and(|calendar| calendar.includes(period, &row.date))
            })
        }))
    }

    fn export_excel(&self, path: &Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let language = self.language;
        use rust_xlsxwriter::{Format, Workbook};
        if self.transactions.len() >= 1_048_576 {
            return Err("จำนวนรายการเกินความจุแผ่นงาน Excel".into());
        }
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.set_name("Transactions")?;
        let header = Format::new().set_bold();
        let money = Format::new().set_num_format("#,##0.00");
        let amount_label = format!(
            "{} ({})",
            language.choose("จำนวนเงิน", "Amount"),
            self.currency.code()
        );
        for (column, title) in [
            language.text("วันที่"),
            language.text("ประเภท"),
            language.text("หมวดหมู่"),
            &amount_label,
            language.text("หมายเหตุ"),
        ]
        .into_iter()
        .enumerate()
        {
            sheet.write_string_with_format(0, column as u16, title, &header)?;
        }
        sheet.set_freeze_panes(1, 0)?;
        for (index, transaction) in self.transactions.iter().enumerate() {
            let row = index as u32 + 1;
            sheet.write_string(row, 0, &transaction.date)?;
            sheet.write_string(
                row,
                1,
                if transaction.kind == "income" {
                    language.text("รายรับ")
                } else {
                    language.text("รายจ่าย")
                },
            )?;
            sheet.write_string(row, 2, &transaction.category)?;
            sheet.write_number_with_format(row, 3, transaction.satang as f64 / 100.0, &money)?;
            sheet.write_string(row, 4, &transaction.note)?;
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        workbook.save_to_writer(file)?;
        Ok(())
    }

    fn help_settings(&self, ui: &mut egui::Ui, language: Language) {
        settings_section(
            ui,
            language.choose("ช่วยแก้ปัญหา", "Troubleshooting"),
            language.choose(
                "ดูข้อมูลแอปและตรวจสิ่งที่ควรทำเมื่อใช้งานติดขัด",
                "Check your app details and find steps for common issues.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "NguenNguen Rust Preview {}",
                env!("CARGO_PKG_VERSION")
            ));
            if ui
                .button(language.choose("คัดลอกเวอร์ชัน", "Copy version"))
                .clicked()
            {
                ui.ctx().copy_text(format!(
                    "NguenNguen Rust Preview {}",
                    env!("CARGO_PKG_VERSION")
                ));
            }
        });
        ui.add_space(6.0);
        ui.strong(language.choose("ไฟล์ข้อมูลที่เปิดอยู่", "Open workspace"));
        if let Some(path) = &self.file {
            let location = path.display().to_string();
            ui.add(egui::Label::new(egui::RichText::new(&location).monospace()).wrap());
            ui.horizontal_wrapped(|ui| {
                let mode = language.text(if self.editable {
                    "สำเนาสำหรับแก้ไข"
                } else {
                    "อ่านอย่างเดียว"
                });
                ui.weak(format!("{mode} · {}", self.currency.code()));
                if ui
                    .button(language.choose("คัดลอกตำแหน่งไฟล์", "Copy file path"))
                    .clicked()
                {
                    ui.ctx().copy_text(location);
                }
            });
        } else {
            ui.weak(language.choose("ยังไม่ได้เปิดไฟล์ข้อมูล", "No workspace is open"));
        }
        ui.add_space(8.0);
        ui.separator();
        if let Some(error) = &self.error {
            egui::CollapsingHeader::new(language.choose(
                "ข้อผิดพลาดล่าสุดของไฟล์หรือรายการ",
                "Latest workspace or transaction error",
            ))
            .show(ui, |ui| {
                ui.colored_label(contrast(ui, RED), language.text(error));
            });
        }
        for (title, detail) in [
            (language.choose("ทำไมปุ่มเพิ่มหรือแก้ไขไม่ขึ้น?", "Why are edit controls missing?"),
                language.choose("ไฟล์ต้นฉบับจาก Electron เปิดแบบอ่านอย่างเดียว ให้กดสร้างสำเนาสำหรับแก้ไขที่หน้ารายการหรือหมวดหมู่",
                    "Electron originals open read-only. Create an editable copy from Transactions or Categories.")),
            (language.choose("ถ้าเปิดไฟล์เดิมไม่ได้?", "What if the original file will not open?"),
                language.choose("ตรวจว่าเลือกไฟล์ .sqlite ถูกไฟล์ หากเป็นฐานข้อมูล Electron รุ่นเก่า ให้อัปเกรดใน Electron ก่อน แล้วนำเข้าเป็นสำเนาใน Rust",
                    "Check that you selected the correct .sqlite file. For older databases, upgrade in Electron first, then import a copy into Rust.")),
            (language.choose("จะสำรองหรือกู้คืนข้อมูลอย่างไร?", "How do I back up or restore?"),
                language.choose("ไปที่แท็บส่งออกและสำรอง เลือกสำรอง JSON หรือกู้คืนลงในสำเนาใหม่ โดยไม่เขียนทับไฟล์ที่เปิดอยู่",
                    "In Export & backup, save a JSON backup or restore into a new copy without overwriting the open file.")),
        ] {
            egui::CollapsingHeader::new(title).show(ui, |ui| { ui.label(detail); });
        }
    }

    fn update_settings(&mut self, ui: &mut egui::Ui, language: Language) {
        settings_section(
            ui,
            language.choose("อัปเดตโปรแกรม", "App updates"),
            language.choose(
                "ตรวจเฉพาะรุ่น Rust สำหรับ Windows ไม่ดาวน์โหลดหรือติดตั้งอัตโนมัติ",
                "Check for Windows Rust releases. Nothing is downloaded or installed automatically.",
            ),
        );
        ui.strong(format!(
            "NguenNguen Rust Preview {}",
            env!("CARGO_PKG_VERSION")
        ));
        let pending = matches!(self.update_check, update::Check::Pending(_));
        if ui
            .add_enabled(
                !pending,
                egui::Button::new(language.choose("ตรวจสอบอัปเดต", "Check for updates")),
            )
            .clicked()
        {
            self.update_check.start(ui.ctx().clone());
        }
        match &self.update_check {
            update::Check::Idle => {}
            update::Check::Pending(_) => {
                ui.label(language.choose("กำลังตรวจสอบ…", "Checking…"));
            }
            update::Check::Done(Ok(None)) => {
                ui.label(language.choose("ไม่พบรุ่น Rust ที่ใหม่กว่า", "No newer Rust release found"));
            }
            update::Check::Done(Ok(Some(release))) => {
                ui.strong(format!(
                    "{} {}",
                    language.choose("พบรุ่นใหม่", "New version available:"),
                    release.version
                ));
                ui.hyperlink_to(
                    language.choose("เปิดหน้าดาวน์โหลด", "Open download page"),
                    &release.page,
                );
            }
            update::Check::Done(Err(())) => {
                ui.label(language.choose(
                    "ตรวจสอบไม่สำเร็จ ลองใหม่อีกครั้ง",
                    "Could not check for updates. Try again.",
                ));
            }
        }
        ui.hyperlink_to(
            language.choose("ดูประวัติรุ่นบน GitHub", "Browse releases on GitHub"),
            update::RELEASES,
        );
    }

    fn settings_dialog(&mut self, ctx: &egui::Context) {
        let language = self.language;
        self.update_check.poll();
        if let Some(receiver) = &self.drive_import {
            let outcome = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Google Drive request ended unexpectedly".into()))
                }
            };
            if let Some(result) = outcome {
                self.drive_import = None;
                let source = self.drive_source.take();
                match result {
                    Ok(DriveOutcome::Downloaded(backup)) if source == self.file => {
                        self.restore = Some(backup);
                        self.restore_from_drive = true;
                        self.settings = false;
                    }
                    Ok(DriveOutcome::Published(name)) => {
                        self.settings = true;
                        self.notice = Some(format!(
                            "{} · {name}",
                            language.choose("ส่งสำเนาไปยัง Drive แล้ว", "Copy uploaded to Drive")
                        ));
                    }
                    Ok(DriveOutcome::Downloaded(_)) => {
                        self.settings = true;
                        self.notice = Some(
                            language
                                .choose(
                                    "ไฟล์งานเปลี่ยน กรุณานำเข้าใหม่",
                                    "The workspace changed. Start the import again.",
                                )
                                .into(),
                        );
                    }
                    Err(error) => {
                        self.settings = true;
                        self.notice = Some(error);
                    }
                }
            }
        }
        if self.settings {
            let modal = egui::Modal::new(egui::Id::new("settings")).show(ctx, |ui| {
                let width = (ctx.content_rect().width() - 56.0).clamp(260.0, 720.0);
                let height = (ctx.content_rect().height() - 200.0).clamp(150.0, 382.0);
                let wide = width >= 610.0;
                ui.set_width(width);
                ui.spacing_mut().interact_size.y = CONTROL_SIZE;
                ui.horizontal(|ui| {
                    friendly_badge(ui, OverviewIcon::Sliders, false);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(language.text("ตั้งค่า")).size(25.0).strong());
                        ui.weak(language.choose("ปรับแอปและจัดการข้อมูลของคุณ", "Personalize your app and manage your data"));
                    });
                });
                ui.add_space(10.0);
                let pages = [
                    (SettingsPage::Appearance, language.choose("การแสดงผล", "Appearance"), OverviewIcon::Sliders),
                    (SettingsPage::Files, language.choose("ไฟล์ข้อมูล", "Files"), OverviewIcon::File),
                    (SettingsPage::Backup, language.choose("ส่งออกและสำรอง", "Export & backup"), OverviewIcon::Download),
                    (SettingsPage::Drive, "Google Drive", OverviewIcon::Cloud),
                    (SettingsPage::Help, language.choose("ช่วยเหลือ", "Help"), OverviewIcon::Help),
                    (SettingsPage::Updates, language.choose("อัปเดต", "Updates"), OverviewIcon::Download),
                ];
                if !wide {
                    let title = pages.iter().find(|(page, _, _)| *page == self.settings_page).map_or("", |(_, title, _)| *title);
                    let parent = ui.layer_id();
                    egui::ComboBox::from_id_salt("settings_section")
                        .height(260.0)
                        .width(ui.available_width()).selected_text(title).show_ui(ui, |ui| {
                            if ui.layer_id() != parent && ui.layer_id().order == parent.order {
                                ui.ctx().set_sublayer(parent, ui.layer_id());
                            }
                            for (page, label, _) in pages {
                                ui.selectable_value(&mut self.settings_page, page, label);
                            }
                        });
                }
                ui.separator();
                ui.horizontal_top(|ui| {
                    if wide {
                        egui::Frame::new().fill(ui.visuals().panel_fill).corner_radius(14).inner_margin(8).show(ui, |ui| {
                            ui.vertical(|ui| {
                            ui.set_width(162.0);
                            ui.set_min_height(height - 16.0);
                            for (page, label, icon) in pages {
                                if sidebar_item(ui, label, icon, self.settings_page == page) {
                                    self.settings_page = page;
                                }
                            }
                            });
                        });
                    }
                    let content_width = ui.available_width();
                    ui.allocate_ui_with_layout(egui::vec2(content_width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(content_width);
                    egui::ScrollArea::vertical()
                    .id_salt(self.settings_page as u8)
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add_space(6.0);
                        if self.settings_page == SettingsPage::Appearance {
                        settings_section(ui, language.choose("การแสดงผล", "Appearance"),
                            language.choose("เลือกภาษาและธีมของแอป", "Choose the app language and theme."));
                        ui.horizontal(|ui| {
                            ui.label(language.choose("ภาษา", "Language"));
                            ui.selectable_value(&mut self.language, Language::Thai, "ไทย");
                            ui.selectable_value(&mut self.language, Language::English, "English");
                        });
                        ui.add_space(6.0);
                        let previous = self.dark;
                        ui.horizontal(|ui| {
                            ui.label(language.choose("ธีม", "Theme"));
                            ui.selectable_value(&mut self.dark, false, language.choose("สว่าง", "Light"));
                            ui.selectable_value(&mut self.dark, true, language.choose("มืด", "Dark"));
                        });
                        if self.dark != previous {
                            apply_theme(ctx, self.dark);
                        }
                        } else if self.settings_page == SettingsPage::Files {
                        settings_section(ui, language.choose("ไฟล์ข้อมูล", "Workspace file"),
                            language.choose("ดูไฟล์ที่กำลังใช้งานและนำข้อมูลจากแอปรุ่นเดิม", "See the active workspace and import data from Electron."));
                        if let Some(file) = &self.file {
                            ui.strong(file.file_name().unwrap_or(file.as_os_str()).to_string_lossy())
                                .on_hover_text(file.display().to_string());
                            ui.weak(language.text(if self.editable { "สำเนาสำหรับแก้ไข" } else { "อ่านอย่างเดียว" }));
                            ui.add_space(8.0);
                            ui.label(language.choose("สกุลเงินของไฟล์นี้", "Workspace currency"));
                            let mut selected = self.currency;
                            ui.add_enabled_ui(self.editable, |ui| {
                                egui::ComboBox::from_id_salt("workspace_currency")
                                    .selected_text(selected.code())
                                    .show_ui(ui, |ui| {
                                        for currency in Currency::OPTIONS {
                                            ui.selectable_value(&mut selected, currency, currency.code());
                                        }
                                    });
                            });
                            ui.weak(language.choose(
                                "เปลี่ยนเฉพาะหน่วย ไม่มีการแปลงยอดเงิน",
                                "Changes the denomination only; amounts are not converted.",
                            ));
                            if selected != self.currency && self.editable {
                                match self.open_writer().and_then(|mut db| {
                                    let tx = db.transaction().map_err(|e| e.to_string())?;
                                    selected.store(&tx).map_err(|e| e.to_string())?;
                                    tx.commit().map_err(|e| e.to_string())
                                }) {
                                    Ok(()) => { self.currency = selected; self.notice = None; }
                                    Err(error) => self.notice = Some(error),
                                }
                            }
                        } else {
                            ui.weak(language.choose("ยังไม่ได้เปิดไฟล์ข้อมูล", "No workspace is open"));
                        }
                        if settings_action(ui, OverviewIcon::Download, language.choose("นำเข้าจากรุ่น Electron", "Import from Electron"),
                            language.choose("สร้างสำเนาสำหรับ Rust โดยไม่เขียนทับไฟล์ต้นฉบับ", "Create a Rust copy without overwriting the original."),
                            language.choose("นำเข้า", "Import"))
                        {
                            self.import_electron();
                        }
                        } else if self.settings_page == SettingsPage::Drive {
                            settings_section(ui, "Google Drive",
                                language.choose("เลือกว่าจะนำข้อมูลจาก Drive มารวมหรือส่งสำเนาขึ้นไป", "Merge data from Drive or upload a copy."));
                            if self.file.is_none() {
                                ui.weak(language.choose("เปิดไฟล์ข้อมูลก่อนใช้ Google Drive", "Open a workspace before using Google Drive."));
                            } else {
                            if self.drive_import.is_some() {
                                ui.weak(language.choose(
                                    "กำลังรอการอนุญาตหรือกำลังรับส่งข้อมูล Drive",
                                    "Waiting for authorization or transferring Drive data",
                                ));
                            } else {
                                ui.label(language.choose(
                            "ใช้ไฟล์ OAuth Desktop JSON จากโปรเจกต์ Google เดิม",
                            "Use the Desktop OAuth JSON for the same Google project as Electron.",
                        ));
                                if settings_action(ui, OverviewIcon::Download,
                                    language.choose("รวมข้อมูลจาก Google Drive", "Merge from Google Drive"),
                                    language.choose("นำข้อมูลมารวมและบันทึกลงในสำเนาใหม่", "Merge Drive data into a new local copy."),
                                    language.choose("รวมข้อมูล", "Merge"))
                                    && let Some(source) = self.file.clone()
                                    && let Some(credentials) = rfd::FileDialog::new()
                                        .add_filter("JSON", &["json"])
                                        .pick_file()
                                {
                                    let (sender, receiver) = std::sync::mpsc::channel();
                                    let repaint = ctx.clone();
                                    self.drive_source = Some(source.clone());
                                    self.drive_import = Some(receiver);
                                    self.notice = None;
                                    std::thread::spawn(move || {
                                        let result = drive::download(&credentials)
                                            .map(DriveOutcome::Downloaded)
                                            .map_err(|error| error.to_string());
                                        let _ = sender.send(result);
                                        repaint.request_repaint();
                                    });
                                }
                                if self.drive_import.is_none() {
                                    if self.drive_publish_confirm {
                                        ui.label(language.choose(
                                            "จะส่งรายการ หมวดหมู่ และงบประมาณของไฟล์ที่เปิดไปยังบัญชี Google Drive ที่คุณเลือก โดยสร้างไฟล์ซิงค์ใหม่",
                                            "Upload transactions, categories and budgets from the open workspace to the Google account you select, as a new sync file.",
                                        ));
                                        let mut proceed = false;
                                        ui.horizontal(|ui| {
                                            if ui.button(language.text("ยกเลิก")).clicked() { self.drive_publish_confirm = false; }
                                            proceed = primary(ui, language.choose("เลือกบัญชีและอัปโหลด", "Choose account and upload")).clicked();
                                        });
                                        if proceed {
                                            self.drive_publish_confirm = false;
                                            if let Some(source) = self.file.clone()
                                                && let Some(credentials) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                                                let (sender, receiver) = std::sync::mpsc::channel();
                                                let repaint = ctx.clone();
                                                self.drive_import = Some(receiver);
                                                self.notice = None;
                                                std::thread::spawn(move || {
                                                    let result = drive::publish_copy(&credentials, &source)
                                                        .map(DriveOutcome::Published).map_err(|error| error.to_string());
                                                    let _ = sender.send(result);
                                                    repaint.request_repaint();
                                                });
                                            }
                                        }
                                    } else if settings_action(ui, OverviewIcon::Cloud,
                                        language.choose("ส่งสำเนาซิงค์ไปยัง Drive", "Upload sync copy to Drive"),
                                        language.choose("สร้างไฟล์ซิงค์ใหม่ในบัญชี Google Drive ที่คุณเลือก", "Create a new sync file in the Google Drive account you select."),
                                        language.choose("ส่งสำเนา", "Upload copy")) {
                                        self.drive_publish_confirm = true;
                                    }
                                }
                            }
                            }
                        } else if self.settings_page == SettingsPage::Help {
                            self.help_settings(ui, language);
                        } else if self.settings_page == SettingsPage::Updates {
                            self.update_settings(ui, language);
                        } else {
                            settings_section(ui, language.choose("ส่งออกและสำรองข้อมูล", "Export and backup"),
                                language.choose("เลือก Excel สำหรับเปิดอ่าน หรือ JSON สำหรับสำรองและกู้คืน", "Use Excel to review transactions or JSON to back up and restore."));
                            if self.file.is_none() {
                                ui.weak(language.text("เปิดฐานข้อมูลก่อนใช้เครื่องมือส่งออกหรือกู้คืน"));
                            } else {
                            if settings_action(ui, OverviewIcon::Download, language.text("ส่งออก Excel (.xlsx)"),
                                language.choose("สร้างตารางรายการสำหรับเปิดใน Excel", "Create a spreadsheet of your transactions."),
                                language.choose("ส่งออก", "Export"))
                                && let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("nguennguen.xlsx")
                                    .add_filter("Excel", &["xlsx"])
                                    .save_file()
                            {
                                match self.export_excel(&path) {
                                    Ok(()) => {
                                        self.notice = Some(format!(
                                            "{} · {}",
                                            language.choose("บันทึก Excel แล้ว", "Excel file saved"),
                                            path.display()
                                        ))
                                    }
                                    Err(error) => {
                                        self.notice = Some(format!(
                                            "{} · {}",
                                            language.choose("ส่งออกไม่สำเร็จ", "Export failed"),
                                            language.text(&error.to_string())
                                        ))
                                    }
                                }
                            }
                            if settings_action(ui, OverviewIcon::File, language.text("บันทึกไฟล์สำรอง JSON"),
                                language.choose("เก็บรายการ หมวดหมู่ และงบประมาณไว้ในไฟล์สำรอง", "Back up transactions, categories, and budgets."),
                                language.choose("สำรอง", "Back up"))
                                && let Some(source) = &self.file
                                && let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("nguennguen-backup.json")
                                    .add_filter("JSON", &["json"])
                                    .save_file()
                            {
                                match backup::export(source, &path) {
                                    Ok(()) => {
                                        self.notice = Some(format!(
                                            "{} · {}",
                                            language.choose("สำรองข้อมูลแล้ว", "Backup saved"),
                                            path.display()
                                        ))
                                    }
                                    Err(error) => {
                                        self.notice = Some(format!(
                                            "{} · {}",
                                            language.choose("สำรองไม่สำเร็จ", "Backup failed"),
                                            language.text(&error.to_string())
                                        ))
                                    }
                                }
                            }
                            if settings_action(ui, OverviewIcon::Download, language.text("กู้คืน JSON ลงในสำเนาใหม่"),
                                language.choose("กู้คืนลงไฟล์ใหม่โดยไม่เขียนทับไฟล์ที่เปิดอยู่", "Restore to a new file without overwriting the open workspace."),
                                language.choose("เลือกไฟล์", "Choose file"))
                                && let Some(path) = rfd::FileDialog::new()
                                    .add_filter("JSON", &["json"])
                                    .pick_file()
                            {
                                match backup::Backup::read(&path) {
                                    Ok(backup) => {
                                        self.restore = Some(backup);
                                        self.restore_from_drive = false;
                                        self.settings = false;
                                    }
                                    Err(error) => {
                                        self.notice = Some(format!(
                                            "{} · {}",
                                            language.choose(
                                                "เปิดไฟล์สำรองไม่สำเร็จ",
                                                "Could not open backup"
                                            ),
                                            language.text(&error.to_string())
                                        ))
                                    }
                                }
                            }
                            }
                        }
                        if let Some(message) = &self.notice {
                            ui.label(message);
                        }
                    });
                    });
                });
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.button(language.text("ปิด")).clicked()
                })
                .inner
            });
            if modal.inner || modal.should_close() {
                self.settings = false;
                self.drive_publish_confirm = false;
            }
        }
        if let Some(backup) = self.restore.take() {
            let modal = egui::Modal::new(egui::Id::new("restore_backup")).show(ctx, |ui| {
                let (transactions, categories, budgets) = backup.counts();
                ui.heading(if self.restore_from_drive {
                    language.choose(
                        "รวมข้อมูลจาก Drive ลงในสำเนาใหม่",
                        "Merge Drive data into a new copy",
                    )
                } else {
                    language.text("กู้คืนข้อมูลลงในสำเนาใหม่")
                });
                ui.label(format!(
                    "{transactions} {} · {categories} {} · {budgets} {}",
                    language.choose("ธุรกรรม", "transactions"),
                    language.choose("หมวดหมู่", "categories"),
                    language.choose("งบประมาณ", "budgets")
                ));
                ui.horizontal(|ui| {
                    (
                        ui.button(language.text("ยกเลิก")).clicked(),
                        ui.button(language.text("เลือกที่บันทึก")).clicked(),
                    )
                })
                .inner
            });
            let (cancel, save) = modal.inner;
            if save
                && let Some(source) = &self.file
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("nguennguen-restored.sqlite")
                    .add_filter("SQLite", &["sqlite"])
                    .save_file()
            {
                let result = if self.restore_from_drive {
                    backup
                        .merge_local(source)
                        .and_then(|merged| merged.restore_copy(source, &path))
                } else {
                    backup.restore_copy(source, &path)
                };
                match result {
                    Ok(()) => {
                        self.open_user_workspace(path);
                        self.settings = true;
                        self.notice = Some(language.text("เปิดสำเนาที่กู้คืนแล้ว").into());
                    }
                    Err(error) => {
                        self.settings = true;
                        self.notice = Some(format!(
                            "{} · {}",
                            language.choose("กู้คืนไม่สำเร็จ", "Restore failed"),
                            language.text(&error.to_string())
                        ));
                    }
                }
            } else if !cancel && !modal.should_close() {
                self.restore = Some(backup);
            }
        }
    }
    fn choose_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SQLite", &["sqlite", "db"])
            .pick_file()
        {
            self.open_user_workspace(path);
        }
    }

    fn open_user_workspace(&mut self, path: std::path::PathBuf) {
        if self.open(path) {
            self.launch_override = false;
        }
    }

    fn create_workspace(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(
                self.language
                    .choose("บันทึกไฟล์ข้อมูลใหม่", "Save a new workspace"),
            )
            .set_file_name("nguennguen.sqlite")
            .add_filter("SQLite", &["sqlite"])
            .save_file()
        else {
            return;
        };
        self.create_workspace_at(path);
    }

    fn create_workspace_at(&mut self, path: std::path::PathBuf) {
        match workspace::create_database(&path, self.language) {
            Ok(()) => {
                self.open_user_workspace(path);
                if self.error.is_none() {
                    self.page = Page::Transactions;
                }
            }
            Err(error) => {
                self.error = Some(error.to_string());
            }
        }
    }

    fn open(&mut self, path: std::path::PathBuf) -> bool {
        match load_workspace(&path) {
            Ok((transactions, categories)) => {
                self.transactions = transactions;
                self.categories = categories;
                self.editable = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .and_then(|db| db.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='nguennguen_rust_workspace')",
                        [], |row| row.get(0),
                    ))
                    .unwrap_or(false);
                self.file = Some(path);
                self.currency = self
                    .file
                    .as_ref()
                    .and_then(|path| {
                        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()
                    })
                    .and_then(|db| Currency::load(&db).ok())
                    .unwrap_or_default();
                self.draft = None;
                self.delete_id = None;
                self.category_draft = None;
                self.category_delete = None;
                self.budget_draft = None;
                self.read_budget();
                self.search.clear();
                self.from_date.clear();
                self.to_date.clear();
                self.show_date_range = false;
                self.transaction_period = Some(Period::Month);
                self.filter_category = None;
                self.kind = KindFilter::All;
                self.list_page = 0;
                self.error = None;
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }

    fn refresh(&mut self) {
        if let Some(path) = &self.file {
            match load_workspace(path) {
                Ok((transactions, categories)) => {
                    self.transactions = transactions;
                    self.categories = categories;
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        self.read_budget();
    }

    fn read_budget(&mut self) {
        self.check_local_day(true);
    }

    fn check_local_day(&mut self, force: bool) {
        self.day_checked_at = Some(std::time::Instant::now());
        let Ok(db) = Connection::open_in_memory() else {
            return;
        };
        let Ok(today) = db.query_row("SELECT date('now','localtime')", [], |row| {
            row.get::<_, String>(0)
        }) else {
            return;
        };
        if force
            || self
                .calendar
                .as_ref()
                .is_none_or(|calendar| !calendar.is_for(&today))
        {
            self.refresh_calendar_at(&db, &today);
        }
    }

    fn refresh_calendar_at(&mut self, db: &Connection, today: &str) {
        let Ok(calendar) = Calendar::load(db, today) else {
            return;
        };
        self.calendar = Some(calendar);
        let month = &today[..7];
        self.budget = self
            .file
            .as_ref()
            .and_then(|path| {
                Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()
            })
            .and_then(|db| {
                db.query_row(
                    "SELECT ?1, COALESCE((SELECT amount_satang FROM budgets WHERE month=?1),0)",
                    [month],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .ok()
            });
    }

    fn make_editable_copy(&mut self) {
        if let Some(source) = self.file.clone() {
            self.copy_and_open(&source, "nguennguen-edit.sqlite");
        }
    }

    fn import_electron(&mut self) {
        let mut picker = rfd::FileDialog::new()
            .set_title(self.language.choose(
                "เลือกไฟล์ Electron ต้นฉบับ (จะไม่แก้ไขไฟล์นี้)",
                "Choose the original Electron file (it will not be changed)",
            ))
            .add_filter("SQLite", &["sqlite", "db"]);
        if let Some(detected) = workspace::electron_database() {
            if let Some(parent) = detected.parent() {
                picker = picker.set_directory(parent);
            }
            if let Some(name) = detected.file_name().and_then(|name| name.to_str()) {
                picker = picker.set_file_name(name);
            }
        }
        if let Some(source) = picker.pick_file() {
            self.copy_and_open(&source, "nguennguen-migrated.sqlite");
        }
    }

    fn copy_and_open(&mut self, source: &Path, suggested: &str) {
        let Some(copy) = rfd::FileDialog::new()
            .set_title(self.language.choose(
                "บันทึกไฟล์ใหม่สำหรับแก้ไขใน Rust",
                "Save a new editable file for Rust",
            ))
            .set_file_name(suggested)
            .add_filter("SQLite", &["sqlite"])
            .save_file()
        else {
            return;
        };
        self.open_editable_copy(source, copy);
    }

    fn open_editable_copy(&mut self, source: &Path, copy: std::path::PathBuf) {
        match workspace::copy_database(source, &copy) {
            Ok(()) => {
                if self.open(copy) {
                    self.launch_override = false;
                    self.settings = false;
                    self.notice = None;
                    self.feedback = Some(("เปิดสำเนาสำหรับแก้ไขแล้ว", std::time::Instant::now()));
                }
            }
            Err(error) => {
                let message = error.to_string();
                self.notice = Some(self.language.text(&message).to_owned());
                self.error = Some(message);
            }
        }
    }

    fn start_add(&mut self, kind: &'static str) {
        let date = Connection::open_in_memory()
            .and_then(|db| db.query_row("SELECT date('now','localtime')", [], |row| row.get(0)));
        match date {
            Ok(date) => {
                self.draft = Some(Draft {
                    date,
                    kind: kind.into(),
                    ..Default::default()
                })
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn save_draft(&mut self, draft: &Draft) -> std::result::Result<(), String> {
        let mut db = self.open_writer()?;
        write_transaction(&mut db, draft)?;
        self.refresh();
        if self.error.is_none() {
            self.feedback = Some(("บันทึกสำเร็จ", std::time::Instant::now()));
        }
        Ok(())
    }

    fn open_writer(&self) -> std::result::Result<Connection, String> {
        let path = self
            .file
            .as_ref()
            .filter(|_| self.editable)
            .ok_or("เปิดสำเนาสำหรับแก้ไขก่อน")?;
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|e| e.to_string())?;
        db.pragma_update(None, "foreign_keys", true)
            .map_err(|e| e.to_string())?;
        Ok(db)
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let language = self.language;
        if let Some(mut draft) = self.draft.take() {
            let mut cancel = false;
            let mut save = false;
            let modal = egui::Modal::new(egui::Id::new("transaction_editor")).show(ctx, |ui| {
                let width = (ctx.content_rect().width() - 50.0).clamp(220.0, 380.0);
                ui.set_width(width);
                ui.spacing_mut().interact_size.y = CONTROL_SIZE;
                ui.heading(if draft.id.is_some() {
                    language.text("แก้ไขรายการ")
                } else {
                    language.text("เพิ่มรายการใหม่")
                });
                if draft.discard {
                    ui.label(language.text("รายการนี้มีการเปลี่ยนแปลงที่ยังไม่ได้บันทึก"));
                    ui.horizontal(|ui| {
                        if ui.button(language.text("กรอกต่อ")).clicked() {
                            draft.discard = false;
                        }
                        cancel = ui.button(language.text("ทิ้งการเปลี่ยนแปลง")).clicked();
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    let was_income = draft.kind == "income";
                    ui.selectable_value(&mut draft.kind, "expense".into(), language.text("รายจ่าย"));
                    ui.selectable_value(&mut draft.kind, "income".into(), language.text("รายรับ"));
                    if was_income != (draft.kind == "income") {
                        draft.category_id = None;
                        draft.dirty = true;
                    }
                });
                ui.label(format!(
                    "{} ({}) *",
                    language.choose("จำนวนเงิน", "Amount"),
                    self.currency.code()
                ));
                let amount = ui.add(
                    egui::TextEdit::singleline(&mut draft.amount)
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, CONTROL_SIZE))
                        .vertical_align(egui::Align::Center)
                        .hint_text(language.choose("เช่น 150.00", "e.g. 150.00")),
                );
                draft.dirty |= amount.changed();
                let bad_amount = parse_amount(&draft.amount).is_none();
                field_feedback(
                    ui,
                    draft.attempted_save && bad_amount,
                    language.choose(
                        "กรอกยอดมากกว่า 0 และทศนิยมไม่เกิน 2 ตำแหน่ง",
                        "Enter an amount > 0 with up to 2 decimal places",
                    ),
                );
                ui.label(format!("{} *", language.text("หมวดหมู่")));
                let chosen = self
                    .categories
                    .iter()
                    .find(|c| Some(c.id) == draft.category_id && c.kind == draft.kind);
                let category_field = egui::ComboBox::from_id_salt("transaction_category")
                    .width(width)
                    .selected_text(chosen.map_or(language.text("เลือกหมวดหมู่"), |c| &c.name))
                    .show_ui(ui, |ui| {
                        for category in self.categories.iter().filter(|c| c.kind == draft.kind) {
                            draft.dirty |= ui
                                .selectable_value(
                                    &mut draft.category_id,
                                    Some(category.id),
                                    &category.name,
                                )
                                .changed();
                        }
                    })
                    .response;
                let bad_category = !self
                    .categories
                    .iter()
                    .any(|c| Some(c.id) == draft.category_id && c.kind == draft.kind);
                field_feedback(
                    ui,
                    draft.attempted_save && bad_category,
                    language.choose("เลือกหมวดหมู่ของรายการ", "Choose a category"),
                );
                ui.label(format!("{} *", language.text("วันที่ (YYYY-MM-DD)")));
                let (changed_date, date_id) = ui
                    .horizontal(|ui| {
                        date_picker::input_response(
                            ui,
                            "transaction_date",
                            &mut draft.date,
                            language,
                        )
                    })
                    .inner;
                draft.dirty |= changed_date;
                let bad_date = !valid_iso_date(&draft.date);
                field_feedback(
                    ui,
                    draft.attempted_save && bad_date,
                    language.choose(
                        "กรอกวันที่จริง เช่น 2026-12-03",
                        "Enter a valid date, e.g. 2026-12-03",
                    ),
                );
                ui.label(language.choose("หมายเหตุ (ไม่บังคับ)", "Note (optional)"));
                let note = ui.add(
                    egui::TextEdit::singleline(&mut draft.note)
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, CONTROL_SIZE))
                        .vertical_align(egui::Align::Center)
                        .hint_text(
                            language.choose("เพิ่มรายละเอียดของรายการ", "Add transaction details"),
                        ),
                );
                draft.dirty |= note.changed();
                let bad_note = draft.note.encode_utf16().count() > 500;
                field_feedback(
                    ui,
                    draft.attempted_save && bad_note,
                    language.choose("หมายเหตุต้องไม่เกิน 500 ตัวอักษร", "Use at most 500 characters"),
                );
                if let Some(error) = &draft.error {
                    ui.colored_label(contrast(ui, RED), language.text(error));
                }
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_with_height(ui, language.text("บันทึก"), CONTROL_SIZE).clicked()
                    {
                        draft.attempted_save = true;
                        draft.error = None;
                        let invalid = [
                            (bad_amount, amount.id),
                            (bad_category, category_field.id),
                            (bad_date, date_id),
                            (bad_note, note.id),
                        ]
                        .into_iter()
                        .find(|(invalid, _)| *invalid);
                        if let Some((_, id)) = invalid {
                            ui.memory_mut(|memory| memory.request_focus(id));
                            ui.ctx().request_repaint();
                        } else {
                            save = true;
                        }
                    }
                    cancel = ui.button(language.text("ยกเลิก")).clicked();
                });
            });
            if !draft.discard && (cancel || modal.should_close()) && draft.dirty {
                draft.discard = true;
                cancel = false;
            } else if !draft.discard && modal.should_close() {
                cancel = true;
            }
            if cancel {
                return;
            }
            if save {
                match self.save_draft(&draft) {
                    Ok(()) => return,
                    Err(error) => draft.error = Some(error),
                }
            }
            self.draft = Some(draft);
        }
        if let Some(id) = self.delete_id {
            let mut cancel = false;
            let mut confirm = false;
            egui::Modal::new(egui::Id::new("transaction_delete")).show(ctx, |ui| {
                ui.heading(language.text("ลบรายการนี้หรือไม่?"));
                ui.label(language.text("รายการจะถูกนำออกจากสำเนาที่กำลังแก้ไข"));
                ui.horizontal(|ui| {
                    cancel = ui.button(language.text("ยกเลิก")).clicked();
                    confirm = ui.button(language.text("ลบรายการ")).clicked();
                });
            });
            if cancel || confirm {
                self.delete_id = None;
            }
            if confirm {
                let result = self.open_writer().and_then(|db| {
                    let changed = db
                        .execute(
                            "UPDATE transactions SET deleted_at=datetime('now','localtime'),
                         updated_at=datetime('now','localtime') WHERE id=?1 AND deleted_at IS NULL",
                            [id],
                        )
                        .map_err(|e| e.to_string())?;
                    if changed != 1 {
                        return Err("ไม่พบรายการที่จะลบ".into());
                    }
                    Ok(())
                });
                match result {
                    Ok(()) => {
                        self.refresh();
                        if self.error.is_none() {
                            self.feedback = Some(("ลบรายการแล้ว", std::time::Instant::now()));
                        }
                    }
                    Err(error) => self.error = Some(error),
                }
            }
        }
        self.category_and_budget_dialogs(ctx);
    }

    fn save_category(&mut self, draft: &CategoryDraft) -> std::result::Result<(), String> {
        save_category_record(&mut self.open_writer()?, draft)?;
        self.refresh();
        Ok(())
    }

    fn category_and_budget_dialogs(&mut self, ctx: &egui::Context) {
        let language = self.language;
        if let Some(mut draft) = self.category_draft.take() {
            let mut save = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("category_editor")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.spacing_mut().interact_size.y = CONTROL_SIZE;
                ui.heading(if draft.id.is_some() {
                    language.text("แก้ไขหมวดหมู่")
                } else {
                    language.text("เพิ่มหมวดหมู่")
                });
                if draft.id.is_none() {
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut draft.kind,
                            "expense".into(),
                            language.text("รายจ่าย"),
                        );
                        ui.selectable_value(
                            &mut draft.kind,
                            "income".into(),
                            language.text("รายรับ"),
                        );
                    });
                }
                ui.add_space(8.0);
                ui.label(language.choose("ชื่อหมวดหมู่ *", "Category name *"));
                let name = ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .hint_text(language.choose("เช่น ค่าเดินทาง", "e.g. Transport"))
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, CONTROL_SIZE))
                        .vertical_align(egui::Align::Center),
                );
                ui.add_space(8.0);
                ui.label(language.choose("สีหมวดหมู่ *", "Category color *"));
                ui.horizontal_wrapped(|ui| {
                    for (hex, th, en) in CATEGORY_SWATCHES {
                        let fill = category_color(hex).expect("valid palette color");
                        let active = category_color(draft.color.trim()) == Some(fill);
                        let button = ui.add_sized(
                            egui::Vec2::splat(CONTROL_SIZE),
                            egui::Button::new("").fill(fill).corner_radius(8),
                        );
                        if active {
                            let center = button.rect.center();
                            ui.painter().add(egui::Shape::line(
                                [(-5.0, 0.0), (-1.5, 3.5), (5.5, -4.0)]
                                    .map(|(x, y)| center + egui::vec2(x, y))
                                    .to_vec(),
                                egui::Stroke::new(2.0_f32, egui::Color32::WHITE),
                            ));
                        }
                        let label = language.choose(th, en);
                        button.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                active,
                                label,
                            )
                        });
                        if button.on_hover_text(format!("{label} · {hex}")).clicked() {
                            draft.color = hex.into();
                            self.dialog_error = None;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(language.choose("สีที่กำหนดเอง", "Custom color"));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut draft.color)
                            .desired_width(96.0)
                            .min_size(egui::vec2(0.0, CONTROL_SIZE))
                            .vertical_align(egui::Align::Center)
                            .hint_text("#RRGGBB"),
                    );
                    if field.changed() {
                        self.dialog_error = None;
                    }
                    if let Some(color) = category_color(draft.color.trim()) {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(24.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 6, color);
                    }
                });
                if let Some(error) = &self.dialog_error {
                    ui.colored_label(contrast(ui, RED), language.text(error));
                }
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    save = primary_with_height(ui, language.text("บันทึก"), CONTROL_SIZE).clicked();
                    cancel = ui.button(language.text("ยกเลิก")).clicked();
                    if save && draft.name.trim().is_empty() {
                        name.request_focus();
                    }
                });
            });
            if save {
                match self.save_category(&draft) {
                    Ok(()) => cancel = true,
                    Err(error) => self.dialog_error = Some(error),
                }
            }
            if !cancel {
                self.category_draft = Some(draft);
            }
        }
        if let Some(id) = self.category_delete {
            let mut confirm = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("category_delete")).show(ctx, |ui| {
                ui.heading(language.text("ลบหมวดหมู่นี้หรือไม่?"));
                ui.label(language.text("รายการเดิมจะยังอยู่และจะแสดงว่าไม่มีหมวดหมู่"));
                ui.horizontal(|ui| {
                    cancel = ui.button(language.text("ยกเลิก")).clicked();
                    confirm = ui.button(language.text("ลบหมวดหมู่")).clicked();
                });
            });
            if cancel || confirm {
                self.category_delete = None;
            }
            if confirm {
                let result = self.open_writer().and_then(|mut db| {
                    (|| -> Result<()> {
                        let tx = db.transaction()?;
                        tx.execute("UPDATE transactions SET category_id=NULL, updated_at=datetime('now','localtime') WHERE category_id=?1", [id])?;
                        tx.execute("UPDATE categories SET deleted_at=datetime('now','localtime'), updated_at=datetime('now','localtime') WHERE id=?1 AND deleted_at IS NULL", [id])?;
                        tx.commit()
                    })().map_err(|e| e.to_string())
                });
                match result {
                    Ok(()) => self.refresh(),
                    Err(error) => self.error = Some(error),
                }
            }
        }
        if let Some(mut amount) = self.budget_draft.take() {
            let mut save = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("budget_editor")).show(ctx, |ui| {
                ui.heading(format!(
                    "{} ({})",
                    language.choose("ตั้งค่างบประมาณรายเดือน", "Set monthly budget"),
                    self.currency.code()
                ));
                ui.text_edit_singleline(&mut amount);
                if let Some(error) = &self.dialog_error {
                    ui.colored_label(contrast(ui, RED), language.text(error));
                }
                ui.horizontal(|ui| {
                    cancel = ui.button(language.text("ยกเลิก")).clicked();
                    save = ui.button(language.text("บันทึก")).clicked();
                });
            });
            if save {
                let result = (|| -> std::result::Result<(), String> {
                    let satang = if matches!(amount.trim(), "0" | "0.0" | "0.00") {
                        0
                    } else {
                        parse_amount(&amount).ok_or_else(|| {
                            language.choose(
                                "กรอกงบประมาณตั้งแต่ 0 และใช้ทศนิยมไม่เกิน 2 ตำแหน่ง",
                                "Enter a budget of at least 0 with up to 2 decimal places",
                            )
                        })?
                    };
                    let (month, _) = self.budget.as_ref().ok_or("ไม่พบเดือนสำหรับตั้งงบประมาณ")?;
                    self.open_writer()?.execute(
                        "INSERT INTO budgets (month,amount,amount_satang,updated_at)
                         VALUES (?1,0,?2,datetime('now','localtime'))
                         ON CONFLICT(month) DO UPDATE SET amount_satang=excluded.amount_satang,updated_at=excluded.updated_at",
                        params![month, satang],
                    ).map_err(|e| e.to_string())?;
                    Ok(())
                })();
                match result {
                    Ok(()) => {
                        self.read_budget();
                        cancel = true;
                    }
                    Err(error) => self.dialog_error = Some(error),
                }
            }
            if !cancel {
                self.budget_draft = Some(amount);
            }
        }
    }
}

impl eframe::App for Desktop {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if !self.launch_override {
            eframe::set_value(
                storage,
                PREFERENCES_KEY,
                &Preferences {
                    language: self.language,
                    dark: self.dark,
                    last_workspace: self.file.clone(),
                },
            );
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}

impl Desktop {
    fn render(&mut self, ctx: &egui::Context) {
        let currency = self.currency;
        let baht = |amount| format_money(amount, currency);
        if self.file.is_some() {
            const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);
            if self
                .day_checked_at
                .is_none_or(|checked| checked.elapsed() >= CHECK_INTERVAL)
            {
                self.check_local_day(false);
            }
            if let Some(checked) = self.day_checked_at {
                ctx.request_repaint_after(CHECK_INTERVAL.saturating_sub(checked.elapsed()));
            }
        }
        let language = self.language;
        let mut edit_row = None;
        let mut delete_row = None;
        let mut focus_search = false;
        let modal_open = self.settings
            || self.restore.is_some()
            || self.draft.is_some()
            || self.delete_id.is_some()
            || self.category_draft.is_some()
            || self.category_delete.is_some()
            || self.budget_draft.is_some();
        if self.file.is_some() && !modal_open {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                self.page = Page::Transactions;
                focus_search = true;
            }
            if self.editable
                && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::N))
            {
                self.page = Page::Transactions;
                self.start_add("expense");
            }
        }
        egui::TopBottomPanel::top("workspace_header")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.window_fill())
                    .stroke(ctx.style().visuals.window_stroke)
                    .inner_margin(egui::Margin::symmetric(22, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(if self.dark {
                            egui::Color32::WHITE
                        } else {
                            SLATE_950
                        })
                        .corner_radius(12)
                        .inner_margin(6)
                        .show(ui, |ui| {
                            if let Some(logo) = &self.logo {
                                ui.image((logo.id(), egui::Vec2::splat(28.0)));
                            } else {
                                ui.label(egui::RichText::new("N").strong().size(17.0).color(
                                    if self.dark {
                                        SLATE_950
                                    } else {
                                        egui::Color32::WHITE
                                    },
                                ));
                            }
                        });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(egui::RichText::new("NguenNguen").size(19.0).strong());
                        ui.label(
                            egui::RichText::new(
                                language.choose("พื้นที่การเงินของคุณ", "Your finance space"),
                            )
                            .size(11.0)
                            .weak(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(language.text("ตั้งค่า")).clicked() {
                            self.settings = true;
                            self.notice = None;
                        }
                        if self.file.is_some() && ui.button(language.text("เปลี่ยนไฟล์")).clicked()
                        {
                            self.choose_file();
                        }
                        if self.editable {
                            ui.menu_button(
                                language.choose("+ เพิ่มด่วน", "+ Quick add"),
                                |ui| {
                                    if ui
                                        .button(language.choose("เพิ่มรายจ่าย", "Add expense"))
                                        .clicked()
                                    {
                                        self.start_add("expense");
                                        ui.close();
                                    }
                                    if ui
                                        .button(language.choose("เพิ่มรายรับ", "Add income"))
                                        .clicked()
                                    {
                                        self.start_add("income");
                                        ui.close();
                                    }
                                },
                            );
                        }
                    });
                });
            });
        let compact_navigation = ctx.content_rect().width() < 780.0;
        if self.file.is_some() && compact_navigation {
            egui::TopBottomPanel::top("compact_navigation")
                .frame(
                    egui::Frame::new()
                        .fill(ctx.style().visuals.window_fill())
                        .inner_margin(egui::Margin::symmetric(12, 6)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (page, label) in [
                            (Page::Overview, "ภาพรวม"),
                            (Page::Transactions, "รายการทั้งหมด"),
                            (Page::Categories, "หมวดหมู่"),
                        ] {
                            ui.selectable_value(&mut self.page, page, language.text(label));
                        }
                        if self.calendar.is_some() {
                            ui.separator();
                            self.balance_selector(ui, language);
                            let (income, expense) = self.navigation_totals();
                            ui.label(egui::RichText::new(baht(income - expense)).strong())
                                .on_hover_text(language.text("ยอดคงเหลือ"));
                        }
                    });
                });
        } else if self.file.is_some() {
            egui::SidePanel::left("navigation")
                .resizable(false)
                .exact_width(168.0)
                .frame(
                    egui::Frame::new()
                        .fill(if self.dark {
                            egui::Color32::from_rgb(0x0e, 0x15, 0x1f)
                        } else {
                            egui::Color32::from_rgb(0xf1, 0xf5, 0xf9)
                        })
                        .inner_margin(12),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add_space(8.0);
                    for (page, label, icon) in [
                        (Page::Overview, "ภาพรวม", OverviewIcon::Home),
                        (Page::Transactions, "รายการทั้งหมด", OverviewIcon::List),
                        (Page::Categories, "หมวดหมู่", OverviewIcon::Tag),
                    ] {
                        if sidebar_item(ui, language.text(label), icon, self.page == page) {
                            self.page = page;
                        }
                    }
                    if self.calendar.is_some() {
                        let (summary_fill, summary_ink) = if self.dark {
                            (egui::Color32::WHITE, SLATE_950)
                        } else {
                            (SLATE_950, egui::Color32::WHITE)
                        };
                        ui.add_space((ui.available_height() - 154.0).max(8.0));
                        egui::Frame::new()
                            .fill(summary_fill)
                            .corner_radius(16)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(language.text("ยอดคงเหลือ"))
                                        .size(12.0)
                                        .color(summary_ink),
                                );
                                self.balance_selector(ui, language);
                                let (income, expense) = self.navigation_totals();
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(baht(income - expense))
                                            .size(17.0)
                                            .strong()
                                            .color(summary_ink),
                                    )
                                    .wrap(),
                                );
                                if self.balance_scope == BalanceScope::Month
                                    && let Some((_, limit)) =
                                        self.budget.as_ref().filter(|(_, limit)| *limit > 0)
                                {
                                    let ratio = expense as f64 / *limit as f64;
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} {:.0}%",
                                            language.choose("ใช้ไป", "Budget used"),
                                            ratio * 100.0
                                        ))
                                        .size(12.0)
                                        .color(summary_ink),
                                    );
                                    ui.add(
                                        egui::ProgressBar::new(ratio.clamp(0.0, 1.0) as f32)
                                            .desired_height(5.0)
                                            .fill(if ratio > 1.0 {
                                                egui::Color32::from_rgb(255, 150, 165)
                                            } else {
                                                egui::Color32::from_rgb(0x10, 0xb9, 0x81)
                                            }),
                                    );
                                }
                            });
                    }
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(if compact_navigation { 14 } else { 24 }),
            )
            .show(ctx, |ui| {
                if let Some((message, started)) = self.feedback {
                    let lifetime = std::time::Duration::from_secs(3);
                    if let Some(remaining) = lifetime.checked_sub(started.elapsed()) {
                        ui.colored_label(
                            contrast(ui, TEAL),
                            match message {
                                "บันทึกสำเร็จ" => {
                                    language.choose("บันทึกสำเร็จ", "Transaction saved")
                                }
                                "เปิดสำเนาสำหรับแก้ไขแล้ว" => {
                                    language.choose(
                                        "เปิดสำเนาสำหรับแก้ไขแล้ว · ไฟล์ต้นฉบับไม่เปลี่ยน",
                                        "Editable copy opened · original file unchanged",
                                    )
                                }
                                _ => language.choose("ลบรายการแล้ว", "Transaction deleted"),
                            },
                        );
                        ctx.request_repaint_after(remaining);
                    } else {
                        self.feedback = None;
                    }
                }
                if let Some(error) = &self.error {
                    ui.colored_label(
                        contrast(ui, RED),
                        language.text("ดำเนินการไม่สำเร็จ วางเมาส์เพื่อดูรายละเอียด"),
                    )
                    .on_hover_text(language.text(error));
                }
                if self.file.is_none() {
                    dashboard_card(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        friendly_badge(ui, OverviewIcon::Wallet, false);
                        ui.add_space(8.0);
                        ui.heading(
                            language.choose("เริ่มจัดการเงินในแบบของคุณ", "Make this space yours"),
                        );
                        ui.label(language.choose(
                            "เริ่มใหม่ได้เลย หรือเลือกนำเข้าหากมีข้อมูลจาก Electron",
                            "Start from scratch, or import your existing Electron data.",
                        ));
                        ui.add_space(12.0);
                        if primary(ui, language.choose("เริ่มใช้งานใหม่", "Start a new workspace"))
                            .clicked()
                        {
                            self.create_workspace();
                        }
                        ui.add_space(8.0);
                        if ui
                            .button(language.choose("นำเข้าจากรุ่น Electron", "Import from Electron"))
                            .clicked()
                        {
                            self.import_electron();
                        }
                        ui.weak(language.choose(
                            "การนำเข้าจะสร้างสำเนา ไม่เปลี่ยนไฟล์ต้นฉบับ",
                            "Import creates a copy and leaves the original unchanged.",
                        ));
                        if ui
                            .button(language.choose("เปิดไฟล์ที่มีอยู่", "Open an existing file"))
                            .clicked()
                        {
                            self.choose_file();
                        }
                    });
                    return;
                }
                if self.page != Page::Overview {
                    let categories = self.page == Page::Categories;
                    let (title, description, icon, action) = if categories {
                        (
                            language.text("หมวดหมู่"),
                            language.choose(
                                "จัดกลุ่มรายรับและรายจ่ายของคุณ",
                                "Organize your income and expenses",
                            ),
                            OverviewIcon::Tag,
                            language.text("เพิ่มหมวดหมู่"),
                        )
                    } else {
                        (
                            language.text("รายการทั้งหมด"),
                            language.choose(
                                "ค้นหาและจัดการรายการรับจ่าย",
                                "Find and manage your transactions",
                            ),
                            OverviewIcon::List,
                            language.text("เพิ่มรายการ"),
                        )
                    };
                    let action = format!("+  {action}");
                    if workspace_page_header(
                        ui,
                        title,
                        description,
                        icon,
                        self.editable.then_some(action.as_str()),
                    ) {
                        if categories {
                            self.dialog_error = None;
                            self.category_draft = Some(CategoryDraft {
                                id: None,
                                name: String::new(),
                                kind: "expense".into(),
                                color: CATEGORY_SWATCHES[0].0.into(),
                            });
                        } else {
                            self.start_add("expense");
                        }
                    }
                    if !self.editable {
                        if read_only_notice(ui, language) {
                            self.make_editable_copy();
                        }
                        ui.add_space(8.0);
                    }
                }
                if self.page == Page::Categories {
                    egui::ScrollArea::vertical()
                        .id_salt("category_groups")
                        .show(ui, |ui| {
                            for (kind, label, icon, tone) in [
                                (
                                    "expense",
                                    language.text("หมวดหมู่รายจ่าย"),
                                    OverviewIcon::Expense,
                                    RED,
                                ),
                                (
                                    "income",
                                    language.text("หมวดหมู่รายรับ"),
                                    OverviewIcon::Income,
                                    TEAL,
                                ),
                            ] {
                                let colors = category_palette(&self.categories, kind);
                                let count = self
                                    .categories
                                    .iter()
                                    .filter(|category| category.kind == kind)
                                    .count();
                                dashboard_card(ui).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::Vec2::splat(CONTROL_SIZE),
                                            egui::Sense::hover(),
                                        );
                                        let color = contrast(ui, tone);
                                        ui.painter().circle_filled(
                                            rect.center(),
                                            15.0,
                                            color.gamma_multiply(0.15),
                                        );
                                        paint_overview_icon(
                                            ui.painter(),
                                            rect.center(),
                                            icon,
                                            color,
                                        );
                                        ui.heading(label);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.weak(format!(
                                                    "{count} {}",
                                                    language.choose(
                                                        "หมวด",
                                                        if count == 1 {
                                                            "category"
                                                        } else {
                                                            "categories"
                                                        }
                                                    )
                                                ));
                                            },
                                        );
                                    });
                                    if count == 0 {
                                        ui.add_space(12.0);
                                        ui.weak(language.choose(
                                            "ยังไม่มีหมวดหมู่ในกลุ่มนี้",
                                            "No categories in this group",
                                        ));
                                    }
                                    for category in
                                        self.categories.iter().filter(|c| c.kind == kind)
                                    {
                                        ui.push_id(category.id, |ui| {
                                            ui.separator();
                                            ui.horizontal(|ui| {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::Vec2::splat(CONTROL_SIZE),
                                                    egui::Sense::hover(),
                                                );
                                                let color = colors
                                                    .get(category.name.as_str())
                                                    .copied()
                                                    .unwrap_or_else(|| contrast(ui, MUTED));
                                                ui.painter().rect_filled(
                                                    rect.shrink(4.0),
                                                    7,
                                                    color,
                                                );
                                                let name_width = (ui.available_width()
                                                    - if self.editable { 84.0 } else { 0.0 })
                                                .max(1.0);
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(name_width, CONTROL_SIZE),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(&category.name)
                                                                    .strong(),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(&category.name);
                                                    },
                                                );
                                                if self.editable {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if transaction_icon_button(
                                                                ui,
                                                                OverviewIcon::Trash,
                                                                language.text("ลบ"),
                                                            )
                                                            .clicked()
                                                            {
                                                                self.category_delete =
                                                                    Some(category.id);
                                                            }
                                                            if transaction_icon_button(
                                                                ui,
                                                                OverviewIcon::Edit,
                                                                language.text("แก้ไข"),
                                                            )
                                                            .clicked()
                                                            {
                                                                self.dialog_error = None;
                                                                self.category_draft =
                                                                    Some(CategoryDraft {
                                                                        id: Some(category.id),
                                                                        name: category.name.clone(),
                                                                        kind: category.kind.clone(),
                                                                        color: color_hex(color),
                                                                    });
                                                            }
                                                        },
                                                    );
                                                }
                                            });
                                        });
                                    }
                                });
                                ui.add_space(12.0);
                            }
                        });
                    return;
                }
                if self.page == Page::Overview {
                    egui::ScrollArea::vertical()
                        .id_salt("overview_scroll")
                        .show(ui, |ui| {
                            ui.weak(language.choose("สรุปการเงิน", "Financial summary"));
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(language.text("ภาพรวม"))
                                        .size(30.0)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let label = Period::OPTIONS
                                            .iter()
                                            .find(|(period, _)| *period == self.period)
                                            .map(|(_, label)| *label)
                                            .unwrap_or("เดือนนี้");
                                        egui::ComboBox::from_id_salt("overview_period")
                                            .width(105.0)
                                            .selected_text(language.text(label))
                                            .show_ui(ui, |ui| {
                                                for (period, label) in Period::OPTIONS {
                                                    ui.selectable_value(
                                                        &mut self.period,
                                                        period,
                                                        language.text(label),
                                                    );
                                                }
                                            });
                                    },
                                );
                            });
                            let in_period = |row: &&Transaction| {
                                self.calendar.as_ref().is_some_and(|calendar| {
                                    calendar.includes(self.period, &row.date)
                                })
                            };
                            let (income, expense) =
                                totals(self.transactions.iter().filter(in_period));
                            ui.add_space(12.0);
                            dashboard_row(
                                ui,
                                680.0,
                                0.64,
                                |ui| {
                                    let painter = ui.painter().clone();
                                    let background = painter.add(egui::Shape::Noop);
                                    let hero = egui::Frame::new().inner_margin(24).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.set_min_height(202.0);
                                        let balance = |ui: &mut egui::Ui| {
                                            overview_amount(
                                                ui,
                                                language.text("ยอดคงเหลือ"),
                                                income - expense,
                                                if income < expense {
                                                    egui::Color32::from_rgb(255, 182, 190)
                                                } else {
                                                    MINT
                                                },
                                                44.0,
                                                OverviewIcon::Wallet,
                                                currency,
                                            );
                                        };
                                        let breakdown = |ui: &mut egui::Ui| {
                                            ui.columns(2, |cols| {
                                                overview_amount(
                                                    &mut cols[0],
                                                    language.text("รายรับ"),
                                                    income,
                                                    MINT,
                                                    22.0,
                                                    OverviewIcon::Income,
                                                    currency,
                                                );
                                                overview_amount(
                                                    &mut cols[1],
                                                    language.text("รายจ่าย"),
                                                    expense,
                                                    egui::Color32::from_rgb(244, 202, 199),
                                                    22.0,
                                                    OverviewIcon::Expense,
                                                    currency,
                                                );
                                            });
                                        };
                                        balance(ui);
                                        ui.add_space(23.0);
                                        ui.separator();
                                        ui.add_space(12.0);
                                        breakdown(ui);
                                    });
                                    painter.set(background, balance_background(hero.response.rect));
                                },
                                |ui| {
                                    if let (Some((_, limit)), Some(calendar)) =
                                        (&self.budget, &self.calendar)
                                    {
                                        let spent = expense;
                                        let period_limit = calendar.budget(self.period, *limit);
                                        dashboard_card(ui).show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            ui.set_min_height(210.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.heading(match self.period {
                                                    Period::Today => language.text("งบประมาณวันนี้"),
                                                    Period::Week => language.text("งบประมาณสัปดาห์นี้"),
                                                    Period::Month => {
                                                        language.text("งบประมาณรายเดือน")
                                                    }
                                                    Period::Year => {
                                                        language.text("งบประมาณรายปี (ประมาณการ)")
                                                    }
                                                });
                                                if self.editable {
                                                    let label = language.text("ตั้งงบ");
                                                    let button = ui.add_sized(
                                                        [32.0, 30.0],
                                                        egui::Button::new(""),
                                                    );
                                                    button.widget_info(|| {
                                                        egui::WidgetInfo::labeled(
                                                            egui::WidgetType::Button,
                                                            true,
                                                            label,
                                                        )
                                                    });
                                                    paint_overview_icon(
                                                        ui.painter(),
                                                        button.rect.center(),
                                                        OverviewIcon::Edit,
                                                        ui.style()
                                                            .interact(&button)
                                                            .fg_stroke
                                                            .color,
                                                    );
                                                    if button.on_hover_text(label).clicked() {
                                                        self.dialog_error = None;
                                                        self.budget_draft = Some(format!(
                                                            "{}.{:02}",
                                                            limit / 100,
                                                            limit % 100
                                                        ));
                                                    }
                                                }
                                            });
                                            if *limit > 0 {
                                                ui.add_space(12.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(baht(spent))
                                                            .size(22.0)
                                                            .strong(),
                                                    );
                                                    ui.weak(format!("/ {}", baht(period_limit)));
                                                });
                                                ui.add(
                                                    egui::ProgressBar::new(if period_limit > 0 {
                                                        (spent as f64 / period_limit as f64)
                                                            .clamp(0.0, 1.0)
                                                            as f32
                                                    } else {
                                                        0.0
                                                    })
                                                    .desired_height(9.0)
                                                    .fill(if spent > period_limit {
                                                        contrast(ui, RED)
                                                    } else {
                                                        contrast(ui, TEAL)
                                                    }),
                                                );
                                                let (label, color) = if spent > period_limit {
                                                    (language.text("ใช้เกินงบช่วงนี้"), RED)
                                                } else {
                                                    (
                                                        language.choose(
                                                            "งบที่ยังใช้ได้",
                                                            "Budget remaining",
                                                        ),
                                                        TEAL,
                                                    )
                                                };
                                                ui.colored_label(
                                                    contrast(ui, color),
                                                    format!(
                                                        "{label} {}",
                                                        baht((spent - period_limit).abs())
                                                    ),
                                                );
                                            } else {
                                                ui.label(language.text("เดือนนี้ยังไม่ได้ตั้งงบประมาณ"));
                                            }
                                            if self.period != Period::Month && *limit > 0 {
                                                ui.label(format!(
                                                    "{} {}",
                                                    language.choose(
                                                        "ฐานงบรายเดือน",
                                                        "Base monthly budget"
                                                    ),
                                                    baht(i128::from(*limit))
                                                ));
                                            }
                                        });
                                    }
                                },
                            );
                            ui.add_space(16.0);
                            let mut add_expense = false;
                            dashboard_row(
                                ui,
                                760.0,
                                0.5,
                                |ui| {
                                    dashboard_card(ui).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.set_min_height(273.0);
                                        ui.weak(language.choose("สรุปการเงิน", "Financial summary"));
                                        ui.heading(
                                            language.choose("สัดส่วนค่าใช้จ่าย", "Expense breakdown"),
                                        );
                                        let mut groups = std::collections::BTreeMap::new();
                                        for row in
                                            self.transactions.iter().filter(in_period).filter(
                                                |row| row.kind == "expense" && row.satang > 0,
                                            )
                                        {
                                            let category = if row.category.is_empty() {
                                                language.text("ไม่มีหมวดหมู่")
                                            } else {
                                                &row.category
                                            };
                                            let entry = groups
                                                .entry(category)
                                                .or_insert((0_i128, row.category_color));
                                            entry.1 = entry.1.or(row.category_color);
                                            entry.0 += i128::from(row.satang);
                                        }
                                        let colors = category_palette(&self.categories, "expense");
                                        for (&name, (_, color)) in &mut groups {
                                            *color = color.or_else(|| colors.get(name).copied());
                                        }
                                        let mut groups = expense_colors(groups);
                                        groups.sort_by_key(|&(_, (amount, _))| {
                                            std::cmp::Reverse(amount)
                                        });
                                        let total = groups
                                            .iter()
                                            .map(|(_, (amount, _))| amount)
                                            .sum::<i128>();
                                        if total <= 0 {
                                            ui.add_space(35.0);
                                            ui.vertical_centered(|ui| {
                                                friendly_badge(ui, OverviewIcon::Wallet, false);
                                                ui.add_space(6.0);
                                                ui.strong(language.choose(
                                                    "ยังไม่มีรายจ่ายในช่วงนี้",
                                                    "No expenses in this period",
                                                ));
                                                ui.add_space(10.0);
                                                if self.editable
                                                    && primary(
                                                        ui,
                                                        language.choose(
                                                            "เพิ่มรายจ่ายแรก",
                                                            "Add first expense",
                                                        ),
                                                    )
                                                    .clicked()
                                                {
                                                    add_expense = true;
                                                }
                                            });
                                        } else {
                                            expense_ring(ui, &groups, total, language, currency);
                                            ui.horizontal_wrapped(|ui| {
                                                for (name, (amount, color)) in groups {
                                                    ui.label(egui::RichText::new("●").color(color));
                                                    ui.label(name).on_hover_text(format!(
                                                        "{} · {:.1}%",
                                                        baht(amount),
                                                        amount as f64 / total as f64 * 100.0
                                                    ));
                                                }
                                            });
                                        }
                                    });
                                },
                                |ui| {
                                    if let Some(calendar) = &self.calendar {
                                        cash_flow(
                                            ui,
                                            &calendar.months,
                                            &self.transactions,
                                            language,
                                            currency,
                                        );
                                    }
                                },
                            );
                            if add_expense {
                                self.start_add("expense");
                            }
                        });
                    return;
                }
                dashboard_card(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().interact_size.y = CONTROL_SIZE;
                    ui.horizontal_wrapped(|ui| {
                        let (icon, _) = ui.allocate_exact_size(
                            egui::vec2(18.0, CONTROL_SIZE),
                            egui::Sense::hover(),
                        );
                        paint_overview_icon(
                            ui.painter(),
                            icon.center(),
                            OverviewIcon::Search,
                            ui.visuals().weak_text_color(),
                        );
                        ui.label(language.text("ค้นหา"));
                        let search = ui.add(
                            egui::TextEdit::singleline(&mut self.search)
                                .min_size(egui::vec2(0.0, CONTROL_SIZE))
                                .vertical_align(egui::Align::Center)
                                .desired_width((ui.available_width() * 0.48).clamp(145.0, 420.0))
                                .hint_text(language.text("วันที่ หมวดหมู่ หรือหมายเหตุ")),
                        );
                        if focus_search {
                            search.request_focus();
                        }
                        if search.changed() {
                            self.list_page = 0;
                        }
                        if !self.search.is_empty() && ui.button(language.text("ล้างคำค้น")).clicked()
                        {
                            self.search.clear();
                            self.list_page = 0;
                        }
                        let kinds = [
                            (KindFilter::All, language.text("ทั้งหมด")),
                            (KindFilter::Income, language.text("รายรับ")),
                            (KindFilter::Expense, language.text("รายจ่าย")),
                        ];
                        let label = kinds
                            .iter()
                            .find(|(kind, _)| *kind == self.kind)
                            .map_or("", |(_, label)| *label);
                        egui::ComboBox::from_id_salt("list_kind")
                            .width(96.0)
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                for (kind, label) in kinds {
                                    if ui.selectable_value(&mut self.kind, kind, label).changed() {
                                        self.list_page = 0;
                                    }
                                }
                            });
                    });
                    ui.add_space(5.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(
                                self.transaction_period.is_none(),
                                language.text("ทุกช่วงเวลา"),
                            )
                            .clicked()
                        {
                            self.transaction_period = None;
                            self.from_date.clear();
                            self.to_date.clear();
                        }
                        for (period, label) in Period::OPTIONS {
                            if ui
                                .selectable_label(
                                    self.transaction_period == Some(period),
                                    language.text(label),
                                )
                                .clicked()
                            {
                                self.transaction_period = Some(period);
                                self.from_date.clear();
                                self.to_date.clear();
                            }
                        }
                        let category = self
                            .categories
                            .iter()
                            .find(|category| Some(category.id) == self.filter_category);
                        egui::ComboBox::from_id_salt("list_category")
                            .selected_text(category.map_or(
                                language.text("ทุกหมวดหมู่"),
                                |category| category.name.as_str(),
                            ))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.filter_category,
                                    None,
                                    language.text("ทุกหมวดหมู่"),
                                );
                                for category in &self.categories {
                                    ui.selectable_value(
                                        &mut self.filter_category,
                                        Some(category.id),
                                        &category.name,
                                    );
                                }
                            });
                        let custom_range = !self.from_date.is_empty() || !self.to_date.is_empty();
                        let label = match (self.show_date_range, custom_range) {
                            (true, _) => language.choose("ซ่อนช่วงวันที่", "Hide date range"),
                            (false, true) => language.choose("แก้ช่วงวันที่", "Edit date range"),
                            (false, false) => language.choose("กำหนดช่วงวันที่", "Custom date range"),
                        };
                        if ui
                            .selectable_label(self.show_date_range || custom_range, label)
                            .clicked()
                        {
                            self.show_date_range = !self.show_date_range;
                        }
                    });
                    if self.show_date_range {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .vertical(|ui| {
                                    ui.weak(language.choose("วันที่เริ่มต้น", "Start date"));
                                    ui.horizontal(|ui| {
                                        date_picker::input(
                                            ui,
                                            "from_date",
                                            &mut self.from_date,
                                            language,
                                        )
                                    })
                                    .inner
                                })
                                .inner
                            {
                                self.transaction_period = None;
                                self.list_page = 0;
                            }
                            if ui
                                .vertical(|ui| {
                                    ui.weak(language.choose("วันที่สิ้นสุด", "End date"));
                                    ui.horizontal(|ui| {
                                        date_picker::input(
                                            ui,
                                            "to_date",
                                            &mut self.to_date,
                                            language,
                                        )
                                    })
                                    .inner
                                })
                                .inner
                            {
                                self.transaction_period = None;
                                self.list_page = 0;
                            }
                        });
                    } else if !self.from_date.is_empty() || !self.to_date.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} – {}",
                                if self.from_date.is_empty() {
                                    "…"
                                } else {
                                    &self.from_date
                                },
                                if self.to_date.is_empty() {
                                    "…"
                                } else {
                                    &self.to_date
                                }
                            ))
                            .color(ui.visuals().weak_text_color()),
                        );
                    }
                    let from = self.from_date.trim();
                    let to = self.to_date.trim();
                    let malformed_date = (!from.is_empty() && !valid_iso_date(from))
                        || (!to.is_empty() && !valid_iso_date(to));
                    let inverted = !from.is_empty() && !to.is_empty() && from > to;
                    if malformed_date {
                        ui.colored_label(
                            contrast(ui, RED),
                            language.text("กรอกวันที่จริงในรูปแบบ YYYY-MM-DD"),
                        );
                    } else if inverted {
                        ui.colored_label(
                            contrast(ui, RED),
                            language.text("วันที่เริ่มต้นต้องไม่เกินวันที่สิ้นสุด"),
                        );
                    }
                    let search = self.search.trim().to_lowercase();
                    let mut rows: Vec<_> = self
                        .transactions
                        .iter()
                        .filter(|row| {
                            let matches_kind = match self.kind {
                                KindFilter::All => true,
                                KindFilter::Income => row.kind == "income",
                                KindFilter::Expense => row.kind == "expense",
                            };
                            !malformed_date
                                && !inverted
                                && matches_kind
                                && self
                                    .filter_category
                                    .is_none_or(|id| row.category_id == Some(id))
                                && self.transaction_period.is_none_or(|period| {
                                    self.calendar.as_ref().is_some_and(|calendar| {
                                        calendar.includes(period, &row.date)
                                    })
                                })
                                && (from.is_empty() || row.date.as_str() >= from)
                                && (to.is_empty() || row.date.as_str() <= to)
                                && (row.date.contains(&search)
                                    || row.category.to_lowercase().contains(&search)
                                    || row.note.to_lowercase().contains(&search))
                        })
                        .collect();
                    ui.horizontal(|ui| {
                        ui.label(language.text("เรียงตาม"));
                        egui::ComboBox::from_id_salt("list_sort")
                            .selected_text(
                                TransactionSort::OPTIONS
                                    .iter()
                                    .find(|(sort, _)| *sort == self.sort)
                                    .map_or("", |(_, label)| language.text(label)),
                            )
                            .show_ui(ui, |ui| {
                                for (sort, label) in TransactionSort::OPTIONS {
                                    ui.selectable_value(&mut self.sort, sort, language.text(label));
                                }
                            });
                    });
                    match self.sort {
                        TransactionSort::Newest => {}
                        TransactionSort::Oldest => rows.reverse(),
                        TransactionSort::Highest => {
                            rows.sort_by_key(|row| std::cmp::Reverse(row.satang))
                        }
                        TransactionSort::Lowest => rows.sort_by_key(|row| row.satang),
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {} / {}",
                            language.choose("แสดงรายการ", "Showing transactions"),
                            rows.len(),
                            self.transactions.len()
                        ))
                        .color(ui.visuals().weak_text_color()),
                    );
                    if rows.is_empty() {
                        if self.transactions.is_empty() {
                            ui.label(language.text("ไฟล์นี้ยังไม่มีรายการ"));
                        } else if ui.button(language.text("ไม่พบรายการ · ล้างตัวกรอง")).clicked()
                        {
                            self.search.clear();
                            self.kind = KindFilter::All;
                            self.from_date.clear();
                            self.to_date.clear();
                            self.transaction_period = None;
                            self.filter_category = None;
                        }
                    }
                    const PAGE_SIZE: usize = 50;
                    let pages = rows.len().div_ceil(PAGE_SIZE).max(1);
                    self.list_page = self.list_page.min(pages - 1);
                    if pages > 1 {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    self.list_page > 0,
                                    egui::Button::new(language.text("ก่อนหน้า")),
                                )
                                .clicked()
                            {
                                self.list_page -= 1;
                            }
                            ui.label(format!(
                                "{} {} / {pages}",
                                language.choose("หน้า", "Page"),
                                self.list_page + 1
                            ));
                            if ui
                                .add_enabled(
                                    self.list_page + 1 < pages,
                                    egui::Button::new(language.text("ถัดไป")),
                                )
                                .clicked()
                            {
                                self.list_page += 1;
                            }
                        });
                    }
                    let start = self.list_page * PAGE_SIZE;
                    let rows = &rows[start..(start + PAGE_SIZE).min(rows.len())];
                    let table = ui.available_width() >= 770.0;
                    if table && !rows.is_empty() {
                        let titles = [
                            language.text("วันที่"),
                            language.text("หมวดหมู่"),
                            language.text("ประเภท"),
                            language.choose("จำนวนเงิน", "Amount"),
                            language.text("หมายเหตุ"),
                            language.choose("จัดการ", "Actions"),
                        ];
                        transaction_columns(ui, self.editable, |ui, index| {
                            ui.label(
                                egui::RichText::new(titles[index])
                                    .size(12.0)
                                    .strong()
                                    .weak(),
                            );
                        });
                    }
                    let row_height = if table { 43.0 } else { 72.0 };
                    egui::ScrollArea::vertical()
                        .id_salt(("transaction_page", self.list_page))
                        .auto_shrink([false, false])
                        .show_rows(ui, row_height, rows.len(), |ui, range| {
                            for row in &rows[range] {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), row_height),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        let signed = if row.kind == "expense" {
                                            -i128::from(row.satang)
                                        } else {
                                            i128::from(row.satang)
                                        };
                                        ui.push_id(row.id, |ui| {
                                            ui.separator();
                                            if table {
                                                let expense = row.kind == "expense";
                                                let tone =
                                                    contrast(ui, if expense { RED } else { TEAL });
                                                let category = if row.category.is_empty() {
                                                    language.text("ไม่มีหมวดหมู่")
                                                } else {
                                                    &row.category
                                                };
                                                let direction = language.text(if expense {
                                                    "รายจ่าย"
                                                } else {
                                                    "รายรับ"
                                                });
                                                let amount = baht(signed);
                                                transaction_columns(
                                                    ui,
                                                    self.editable,
                                                    |ui, index| {
                                                        let content = match index {
                                                            0 => egui::RichText::new(&row.date)
                                                                .weak(),
                                                            1 => egui::RichText::new(category)
                                                                .strong(),
                                                            2 => egui::RichText::new(direction)
                                                                .color(tone),
                                                            3 => egui::RichText::new(&amount)
                                                                .strong()
                                                                .color(tone),
                                                            4 => egui::RichText::new(
                                                                if row.note.is_empty() {
                                                                    "—"
                                                                } else {
                                                                    &row.note
                                                                },
                                                            )
                                                            .weak(),
                                                            _ => {
                                                                ui.with_layout(
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        if transaction_icon_button(
                                                                            ui,
                                                                            OverviewIcon::Trash,
                                                                            language.text("ลบ"),
                                                                        )
                                                                        .clicked()
                                                                        {
                                                                            delete_row =
                                                                                Some(row.id);
                                                                        }
                                                                        if transaction_icon_button(
                                                                            ui,
                                                                            OverviewIcon::Edit,
                                                                            language.text("แก้ไข"),
                                                                        )
                                                                        .clicked()
                                                                        {
                                                                            edit_row = Some(row.id);
                                                                        }
                                                                    },
                                                                );
                                                                return;
                                                            }
                                                        };
                                                        ui.add(
                                                            egui::Label::new(content).truncate(),
                                                        )
                                                        .on_hover_text(match index {
                                                            1 => category,
                                                            3 => &amount,
                                                            4 => &row.note,
                                                            _ => "",
                                                        });
                                                    },
                                                );
                                                return;
                                            }
                                            ui.horizontal(|ui| {
                                                let is_expense = row.kind == "expense";
                                                let tone = contrast(
                                                    ui,
                                                    if is_expense { RED } else { TEAL },
                                                );
                                                let category = if row.category.is_empty() {
                                                    language.text("ไม่มีหมวดหมู่")
                                                } else {
                                                    &row.category
                                                };
                                                let amount_size = if ui.available_width() < 420.0 {
                                                    16.0
                                                } else {
                                                    19.0
                                                };
                                                let width = ui.available_width();
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2((width * 0.56).max(1.0), 55.0),
                                                    egui::Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(category)
                                                                    .strong(),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(category);
                                                        let direction = if is_expense {
                                                            language.text("รายจ่าย")
                                                        } else {
                                                            language.text("รายรับ")
                                                        };
                                                        let detail =
                                                            format!("{} · {}", row.date, direction);
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(detail)
                                                                    .size(12.0)
                                                                    .color(
                                                                        ui.visuals()
                                                                            .weak_text_color(),
                                                                    ),
                                                            )
                                                            .truncate(),
                                                        );
                                                        if !row.note.is_empty() {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(&row.note)
                                                                        .size(12.0)
                                                                        .color(
                                                                            ui.visuals()
                                                                                .weak_text_color(),
                                                                        ),
                                                                )
                                                                .truncate(),
                                                            )
                                                            .on_hover_text(&row.note);
                                                        }
                                                    },
                                                );
                                                ui.with_layout(
                                                    egui::Layout::top_down(egui::Align::Max),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(baht(signed))
                                                                    .size(amount_size)
                                                                    .strong()
                                                                    .color(tone),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(baht(signed));
                                                        if self.editable {
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    if transaction_icon_button(
                                                                        ui,
                                                                        OverviewIcon::Trash,
                                                                        language.text("ลบ"),
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        delete_row = Some(row.id);
                                                                    }
                                                                    if transaction_icon_button(
                                                                        ui,
                                                                        OverviewIcon::Edit,
                                                                        language.text("แก้ไข"),
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        edit_row = Some(row.id);
                                                                    }
                                                                },
                                                            );
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    },
                                );
                            }
                        });
                });
            });
        if let Some(id) = edit_row {
            self.start_edit(id);
        }
        if delete_row.is_some() {
            self.delete_id = delete_row;
        }
        self.dialogs(ctx);
        self.settings_dialog(ctx);
    }

    fn start_edit(&mut self, id: i64) {
        if let Some(row) = self.transactions.iter().find(|row| row.id == id) {
            self.draft = Some(Draft {
                id: Some(id),
                category_id: row.category_id,
                kind: row.kind.clone(),
                date: row.date.clone(),
                amount: format!("{}.{:02}", row.satang / 100, row.satang % 100),
                note: row.note.clone(),
                ..Default::default()
            });
        }
    }
}

fn main() -> eframe::Result {
    let logo = eframe::icon_data::from_png_bytes(ELECTRON_LOGO).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("NguenNguenRustPreview")
        .with_inner_size([940.0, 700.0])
        .with_min_inner_size([640.0, 500.0]);
    if let Some(logo) = &logo {
        viewport = viewport.with_icon(logo.clone());
    }
    eframe::run_native(
        "NguenNguen",
        eframe::NativeOptions {
            viewport,
            persistence_path: std::env::var_os("NGUENNGUEN_PREFERENCES_FILE").map(Into::into),
            ..Default::default()
        },
        Box::new(move |cc| {
            let preferences: Preferences = cc
                .storage
                .and_then(|storage| eframe::get_value(storage, PREFERENCES_KEY))
                .unwrap_or_default();
            let mut desktop = Desktop {
                logo: logo.map(|logo| {
                    cc.egui_ctx.load_texture(
                        "electron-brand-logo",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [logo.width as usize, logo.height as usize],
                            &logo.rgba,
                        ),
                        egui::TextureOptions::LINEAR,
                    )
                }),
                language: preferences.language,
                dark: preferences.dark,
                ..Default::default()
            };
            apply_theme(&cc.egui_ctx, desktop.dark);
            if let Some(font) = std::env::var_os("WINDIR").and_then(|root| {
                std::fs::read(Path::new(&root).join("Fonts").join("tahoma.ttf")).ok()
            }) {
                let mut fonts = egui::FontDefinitions::default();
                fonts
                    .font_data
                    .insert("tahoma".into(), egui::FontData::from_owned(font).into());
                for family in fonts.families.values_mut() {
                    family.push("tahoma".into());
                }
                cc.egui_ctx.set_fonts(fonts);
            }
            let argument = std::env::args_os().nth(1);
            if argument.as_deref() == Some(std::ffi::OsStr::new("--migrate-electron")) {
                if !preferences
                    .last_workspace
                    .is_some_and(|path| desktop.open(path) && desktop.editable)
                {
                    match workspace::handoff_electron() {
                        Ok(Some(path)) => {
                            desktop.open(path);
                        }
                        Ok(None) => {}
                        Err(error) => {
                            desktop.error = Some(error.to_string());
                        }
                    }
                }
            } else if let Some(path) = argument {
                desktop.launch_override = true;
                desktop.open(path.into());
            } else if let Some(path) = preferences.last_workspace {
                desktop.open(path);
            }
            Ok(Box::new(desktop))
        }),
    )
}
