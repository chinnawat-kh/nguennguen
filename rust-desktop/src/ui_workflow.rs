//! Runs production egui views without a window or a real user workspace.
use super::*;
use std::{error::Error, path::PathBuf};

#[test]
fn electron_logo_and_both_surface_palettes_load() {
    let logo =
        eframe::icon_data::from_png_bytes(ELECTRON_LOGO).expect("valid shared Electron logo");
    assert!(logo.width >= 28 && logo.height >= 28);
    let ctx = egui::Context::default();
    apply_theme(&ctx, false);
    assert_eq!(
        ctx.style().visuals.panel_fill,
        egui::Color32::from_rgb(0xf3, 0xf5, 0xf7)
    );
    assert_eq!(ctx.style().visuals.window_fill(), egui::Color32::WHITE);
    apply_theme(&ctx, true);
    assert_eq!(
        ctx.style().visuals.panel_fill,
        egui::Color32::from_rgb(0x0b, 0x10, 0x18)
    );
    assert_eq!(
        ctx.style().visuals.window_fill(),
        egui::Color32::from_rgb(0x13, 0x1b, 0x26)
    );
}

#[test]
fn help_shows_workspace_status_and_copies_version_only() {
    let mut app = Desktop {
        language: Language::English,
        settings: true,
        ..Default::default()
    };
    let mut screen = Screen::default();
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    screen.click(&mut app, "Help");
    assert!(
        app.settings_page == SettingsPage::Help,
        "the sidebar item did not select Help"
    );
    assert!(screen.find("No workspace is open").is_some());
    app.file = Some(PathBuf::from("isolated-test.sqlite"));
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    assert!(screen.find("isolated-test.sqlite").is_some());
    assert!(screen.find("Read-only · THB").is_some());
    let pos = screen.find("Copy version").expect("copy version button");
    let event = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    screen.frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
    screen.frame(&mut app, vec![event(true)]);
    screen.frame(&mut app, vec![event(false)]);
    assert!(screen.output.platform_output.commands.iter().any(|command|
        matches!(command, egui::OutputCommand::CopyText(text) if text == concat!("NguenNguen Rust Preview ", env!("CARGO_PKG_VERSION")))));
}

#[test]
fn updates_show_current_version_status_and_download_link_without_network() {
    let mut app = Desktop {
        language: Language::English,
        settings: true,
        ..Default::default()
    };
    let mut screen = Screen::default();
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    screen.click(&mut app, "Updates");
    assert!(screen.find("Check for updates").is_some());
    assert!(
        screen
            .find(concat!(
                "NguenNguen Rust Preview ",
                env!("CARGO_PKG_VERSION")
            ))
            .is_some()
    );
    app.update_check = update::Check::Done(Ok(None));
    screen.frame(&mut app, vec![]);
    assert!(screen.find("No newer Rust release found").is_some());
    app.update_check = update::Check::Done(Err(()));
    screen.frame(&mut app, vec![]);
    assert!(
        screen
            .find("Could not check for updates. Try again.")
            .is_some()
    );
    app.update_check = update::Check::Done(Ok(Some(update::Available {
        version: "2.0.0".into(),
        page: update::RELEASES.into(),
    })));
    screen.frame(&mut app, vec![]);
    assert!(screen.find("Open download page").is_some());
}

#[test]
fn settings_groups_show_distinct_backup_and_drive_actions() {
    let mut app = Desktop {
        language: Language::English,
        file: Some(PathBuf::from("test-workspace.sqlite")),
        settings: true,
        ..Default::default()
    };
    let mut screen = Screen::default();
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    screen.click(&mut app, "Export & backup");
    for label in ["Export", "Back up", "Choose file"] {
        assert!(
            screen.find(label).is_some(),
            "missing backup action {label}"
        );
    }
    screen.click(&mut app, "Google Drive");
    assert!(screen.find("Merge").is_some());
    assert!(screen.find("Upload copy").is_some());
    assert!(app.drive_import.is_none() && !app.drive_publish_confirm);
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> std::io::Result<Self> {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("nguennguen-ui-{}-{unique}", std::process::id()));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // This directory is created exclusively for this test.
        for name in [
            "fresh.sqlite",
            "original.sqlite",
            "editable.sqlite",
            "backup.json",
            "restored.sqlite",
        ] {
            let _ = std::fs::remove_file(self.0.join(name));
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn fresh_install_can_create_and_use_a_workspace_without_electron()
-> std::result::Result<(), Box<dyn Error>> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("fresh.sqlite");
    let mut app = Desktop {
        language: Language::English,
        ..Default::default()
    };
    let mut screen = Screen::default();
    screen.frame(&mut app, vec![]);
    assert!(screen.find("Start a new workspace").is_some());
    assert!(screen.find("Import from Electron").is_some());
    app.create_workspace_at(path.clone());
    assert!(app.editable && app.page == Page::Transactions);
    assert!(app.transactions.is_empty());
    assert_eq!(app.categories.len(), 4);
    let food = app
        .categories
        .iter()
        .find(|category| category.name == "Food")
        .unwrap()
        .id;
    app.save_draft(&Draft {
        amount: "12.34".into(),
        kind: "expense".into(),
        category_id: Some(food),
        date: "2026-12-04".into(),
        ..Default::default()
    })?;
    assert!(workspace::create_database(&path, Language::English).is_err());
    assert!(app.open(path.clone()));
    assert_eq!(app.transactions[0].satang, 1234);
    app.settings = true;
    app.settings_page = SettingsPage::Files;
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    screen.click(&mut app, "THB");
    screen.click(&mut app, "USD");
    assert_eq!(app.currency, Currency::Usd);
    assert!(app.open(path.clone()));
    assert_eq!(app.currency, Currency::Usd);
    assert_eq!(
        format_money(i128::from(app.transactions[0].satang), app.currency),
        "12.34 USD"
    );
    let json = fixture.0.join("backup.json");
    backup::export(&path, &json)?;
    let backup = backup::Backup::read(&json)?;
    assert_eq!(backup.counts(), (1, 4, 0));
    let restored = fixture.0.join("restored.sqlite");
    backup.restore_copy(&path, &restored)?;
    assert!(app.open(restored));
    assert_eq!(app.currency, Currency::Usd);
    Ok(())
}

#[derive(Default)]
struct Screen {
    ctx: egui::Context,
    output: egui::FullOutput,
}

impl Screen {
    fn frame(&mut self, app: &mut Desktop, events: Vec<egui::Event>) {
        self.frame_at(app, events, egui::vec2(1200.0, 800.0));
    }

    fn frame_at(&mut self, app: &mut Desktop, events: Vec<egui::Event>, size: egui::Vec2) {
        self.output = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    }

    fn find(&self, label: &str) -> Option<egui::Pos2> {
        fn find_shape(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find_shape(s, label)),
                _ => None,
            }
        }
        self.output
            .shapes
            .iter()
            .find_map(|s| find_shape(&s.shape, label))
    }

    fn click(&mut self, app: &mut Desktop, label: &str) {
        self.click_at(app, label, egui::vec2(1200.0, 800.0));
    }

    fn click_at(&mut self, app: &mut Desktop, label: &str, size: egui::Vec2) {
        let pos = self
            .find(label)
            .unwrap_or_else(|| panic!("missing UI label: {label}"));
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame_at(app, vec![egui::Event::PointerMoved(pos)], size);
        self.frame_at(app, vec![button(true)], size);
        self.frame_at(app, vec![button(false)], size);
        self.frame_at(app, vec![], size);
    }
}

#[test]
fn compact_settings_menu_keeps_sections_and_close_accessible() {
    let mut app = Desktop {
        language: Language::English,
        file: Some(PathBuf::from("compact-test.sqlite")),
        settings: true,
        dark: true,
        ..Default::default()
    };
    let mut screen = Screen::default();
    apply_theme(&screen.ctx, app.dark);
    let size = egui::vec2(640.0, 500.0);
    screen.frame_at(&mut app, vec![], size);
    screen.frame_at(&mut app, vec![], size);
    assert!(
        screen.find("Export & backup").is_none(),
        "compact menu should start collapsed"
    );
    screen.click_at(&mut app, "Appearance", size);
    screen.click_at(&mut app, "Export & backup", size);
    assert!(app.settings_page == SettingsPage::Backup);
    assert!(screen.find("Back up").is_some());
    screen.click_at(&mut app, "Export & backup", size);
    screen.click_at(&mut app, "Help", size);
    assert!(app.settings_page == SettingsPage::Help);
    for label in ["Troubleshooting", "Close"] {
        let p = screen.find(label).expect("visible compact control");
        assert!(
            p.x > 0.0 && p.x < size.x && p.y > 0.0 && p.y < size.y,
            "{label} at {p:?}"
        );
    }
    screen.click_at(&mut app, "Help", size);
    screen.click_at(&mut app, "Updates", size);
    assert!(app.settings_page == SettingsPage::Updates);
    assert!(screen.find("Check for updates").is_some());
    screen.click_at(&mut app, "Close", size);
    assert!(!app.settings);
}

#[test]
fn balance_scope_and_shortcuts_work_in_dark_and_compact_layouts() -> rusqlite::Result<()> {
    let db = Connection::open_in_memory()?;
    let calendar = Calendar::load(&db, "2026-12-04")?;
    let mut app = Desktop {
        language: Language::English,
        calendar: Some(calendar),
        file: Some(PathBuf::from("test-workspace.sqlite")),
        editable: true,
        day_checked_at: Some(std::time::Instant::now()),
        page: Page::Categories,
        ..Default::default()
    };
    for (id, date, kind, satang) in [
        (1, "2026-12-03", "income", 10000),
        (2, "2026-11-10", "expense", 2500),
        (3, "2025-12-03", "income", 50000),
    ] {
        app.transactions.push(Transaction {
            id,
            date: date.into(),
            kind: kind.into(),
            satang,
            category_id: None,
            category: String::new(),
            category_color: None,
            note: String::new(),
        });
    }
    let mut screen = Screen::default();
    apply_theme(&screen.ctx, true);
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    assert!(screen.find(&baht(10000)).is_some());
    screen.click(&mut app, "This month");
    screen.click(&mut app, "This year");
    assert!(app.balance_scope == BalanceScope::Year);
    assert!(screen.find(&baht(7500)).is_some());
    screen.click(&mut app, "This year");
    screen.click(&mut app, "All");
    assert!(app.balance_scope == BalanceScope::All);
    assert!(screen.find(&baht(57500)).is_some());

    let size = egui::vec2(640.0, 500.0);
    screen.frame_at(&mut app, vec![], size);
    screen.frame_at(&mut app, vec![], size);
    assert!(screen.find(&baht(57500)).is_some());
    let shortcut = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    screen.frame_at(&mut app, vec![shortcut(egui::Key::F)], size);
    assert!(app.page == Page::Transactions);
    screen.frame_at(&mut app, vec![shortcut(egui::Key::N)], size);
    assert!(app.draft.is_some());
    Ok(())
}

#[test]
fn workspace_to_transaction_editor_to_backup_round_trip() -> std::result::Result<(), Box<dyn Error>>
{
    let fixture = Fixture::new()?;
    let original = fixture.0.join("original.sqlite");
    let editable = fixture.0.join("editable.sqlite");
    let json = fixture.0.join("backup.json");
    let restored = fixture.0.join("restored.sqlite");
    Connection::open(&original)?.execute_batch(
        "PRAGMA user_version=3;
         CREATE TABLE categories(id INTEGER PRIMARY KEY, name TEXT, type TEXT, icon TEXT,
            color TEXT, sync_id TEXT, updated_at TEXT, deleted_at TEXT);
         CREATE TABLE transactions(id INTEGER PRIMARY KEY, type TEXT, amount REAL,
            amount_satang INTEGER, category_id INTEGER, date TEXT, note TEXT,
            sync_id TEXT, updated_at TEXT, deleted_at TEXT);
         CREATE TABLE budgets(month TEXT PRIMARY KEY, amount REAL, amount_satang INTEGER, updated_at TEXT);
         INSERT INTO categories VALUES(1,'Travel','expense','Tag','#2563eb','travel',NULL,NULL);",
    )?;
    let mut app = Desktop {
        language: Language::English,
        page: Page::Transactions,
        ..Default::default()
    };
    let mut screen = Screen::default();
    assert!(app.open(original.clone()));
    screen.frame(&mut app, vec![]);
    assert!(
        screen
            .find(app.language.text("สร้างสำเนาสำหรับแก้ไข"))
            .is_some()
    );
    assert!(screen.find("+  Add transaction").is_none());

    // Bypass only the native path picker, then exercise the same application action.
    app.open_editable_copy(&original, editable.clone());
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    assert!(app.editable && app.page == Page::Transactions);
    screen.click(&mut app, "+  Add transaction");
    screen.click(&mut app, "Save");
    assert!(
        screen
            .find("Enter an amount > 0 with up to 2 decimal places")
            .is_some()
    );
    screen.frame(&mut app, vec![egui::Event::Text("45.67".into())]);
    screen.click(&mut app, "Select a category");
    screen.click(&mut app, "Travel");
    screen.click(&mut app, "Save");
    assert!(app.draft.is_none());
    assert_eq!(app.transactions[0].satang, 4567);

    // The icon-dispatch method opens the existing row; save through the real form.
    app.start_edit(app.transactions[0].id);
    screen.frame(&mut app, vec![]);
    screen.frame(&mut app, vec![]);
    assert!(screen.find("Edit transaction").is_some());
    screen.click(&mut app, "Add transaction details");
    screen.frame(&mut app, vec![egui::Event::Text("Train ticket".into())]);
    screen.click(&mut app, "Save");
    assert!(app.open(editable.clone()));
    assert_eq!(app.transactions[0].note, "Train ticket");
    assert_eq!(app.transactions[0].satang, 4567);

    backup::export(&editable, &json)?;
    backup::Backup::read(&json)?.restore_copy(&original, &restored)?;
    assert!(app.open(restored));
    assert_eq!(app.transactions[0].category, "Travel");
    assert_eq!(app.transactions[0].note, "Train ticket");
    assert_eq!(app.transactions[0].satang, 4567);
    assert!(load_workspace(&original)?.0.is_empty());
    Ok(())
}
