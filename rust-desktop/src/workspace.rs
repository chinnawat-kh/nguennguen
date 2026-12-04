use rusqlite::{Connection, OpenFlags};
use std::{
    error::Error,
    fs::OpenOptions,
    path::{Path, PathBuf},
};

type Outcome<T> = Result<T, Box<dyn Error>>;
const SCHEMA_VERSION: i64 = 3;

pub fn create_database(destination: &Path, language: crate::Language) -> Outcome<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let result = (|| -> Outcome<()> {
        let mut db = Connection::open_with_flags(destination, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.pragma_update(None, "foreign_keys", true)?;
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE categories (
                id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, type TEXT NOT NULL,
                icon TEXT, color TEXT, updated_at TEXT DEFAULT (datetime('now','localtime')),
                sync_id TEXT UNIQUE, deleted_at TEXT
             );
             CREATE TABLE transactions (
                id INTEGER PRIMARY KEY AUTOINCREMENT, type TEXT NOT NULL, amount REAL NOT NULL,
                category_id INTEGER REFERENCES categories(id), date TEXT NOT NULL, note TEXT,
                updated_at TEXT DEFAULT (datetime('now','localtime')), sync_id TEXT UNIQUE,
                deleted_at TEXT, amount_satang INTEGER
             );
             CREATE TABLE budgets (
                id INTEGER PRIMARY KEY AUTOINCREMENT, month TEXT NOT NULL UNIQUE, amount REAL NOT NULL,
                updated_at TEXT DEFAULT (datetime('now','localtime')), amount_satang INTEGER
             );
             CREATE TABLE nguennguen_rust_workspace (id INTEGER PRIMARY KEY);
             INSERT INTO nguennguen_rust_workspace VALUES (1);",
        )?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        for (th, en, kind, icon, color) in [
            ("อาหาร", "Food", "expense", "Utensils", "#ef4444"),
            ("เดินทาง", "Travel", "expense", "Car", "#3b82f6"),
            ("เงินเดือน", "Salary", "income", "Banknote", "#10b981"),
            ("บันเทิง", "Entertainment", "expense", "Film", "#a855f7"),
        ] {
            tx.execute(
                "INSERT INTO categories (name,type,icon,color,sync_id)
                 VALUES (?1,?2,?3,?4,lower(hex(randomblob(16))))",
                rusqlite::params![language.choose(th, en), kind, icon, color],
            )?;
        }
        tx.commit()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(destination);
    }
    result
}

pub fn electron_database() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    electron_database_in(Path::new(&base))
}

fn electron_database_in(root: &Path) -> Option<PathBuf> {
    ["nguennguen", "NguenNguen", "expense-tracker"]
        .into_iter()
        .map(|name| root.join(name).join("nguennguen.sqlite"))
        .find(|path| path.is_file())
}

pub fn handoff_electron() -> Outcome<Option<PathBuf>> {
    let Some(base) = std::env::var_os("APPDATA") else {
        return Ok(None);
    };
    handoff_electron_in(Path::new(&base))
}

fn handoff_electron_in(base: &Path) -> Outcome<Option<PathBuf>> {
    let Some(source) = electron_database_in(base) else {
        return Ok(None);
    };
    let folder = base.join("NguenNguenRust").join("workspaces");
    std::fs::create_dir_all(&folder)?;
    let destination = folder.join("electron-import.sqlite");
    if destination.exists() {
        let db = Connection::open_with_flags(&destination, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.query_row(
            "SELECT id FROM nguennguen_rust_workspace WHERE id = 1",
            [],
            |_| Ok(()),
        )?;
    } else {
        copy_database(&source, &destination)?;
    }
    Ok(Some(destination))
}

pub fn copy_database(source: &Path, destination: &Path) -> Outcome<()> {
    let db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        return Err("Rust Preview ต้องใช้ฐานข้อมูล schema 3 จาก NguenNguen v1.5.0".into());
    }
    db.prepare("SELECT amount_satang, sync_id FROM transactions LIMIT 0")?;
    db.prepare("SELECT sync_id FROM categories LIMIT 0")?;
    db.prepare("SELECT amount_satang FROM budgets LIMIT 0")?;
    let sqlite_path = destination.to_str().ok_or("พาธไม่ถูกต้อง")?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let result = (|| -> Outcome<()> {
        db.execute("VACUUM INTO ?1", [sqlite_path])?;
        let copy = Connection::open_with_flags(destination, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        copy.execute_batch(
            "CREATE TABLE IF NOT EXISTS nguennguen_rust_workspace (id INTEGER PRIMARY KEY);
             INSERT OR IGNORE INTO nguennguen_rust_workspace VALUES (1);",
        )?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(destination);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_copies_committed_wal_data_and_never_overwrites_existing_files() -> Outcome<()> {
        let directory = std::env::temp_dir().join(format!(
            "nguennguen-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&directory)?;
        let source = directory.join("electron.sqlite");
        let destination = directory.join("rust.sqlite");
        let result = (|| -> Outcome<()> {
            let db = Connection::open(&source)?;
            db.execute_batch(
                "PRAGMA user_version=3;
                 PRAGMA journal_mode=WAL;
                 CREATE TABLE transactions (id INTEGER PRIMARY KEY, amount REAL, amount_satang INTEGER,
                    sync_id TEXT, date TEXT, type TEXT, category_id INTEGER, note TEXT, deleted_at TEXT, updated_at TEXT);
                 CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT, type TEXT, sync_id TEXT, deleted_at TEXT);
                 CREATE TABLE budgets (month TEXT, amount_satang INTEGER);
                 INSERT INTO budgets VALUES ('2025-12', 31000), ('2026-01', 62000);
                 INSERT INTO categories VALUES (1, 'Travel', 'expense', 'category-example', NULL);
                 INSERT INTO transactions (amount_satang, sync_id, date, type, category_id)
                    VALUES (12543, 'example', '2026-12-03', 'expense', 1),
                           (2500000, 'salary-dec', '2025-12-30', 'income', NULL),
                           (34999, 'travel-dec', '2025-12-31', 'expense', 1),
                           (2600123, 'salary-jan', '2026-01-01', 'income', NULL),
                           (20001, 'travel-jan', '2026-01-01', 'expense', 1),
                           (45025, 'travel-feb', '2026-02-03', 'expense', 1);
                 UPDATE transactions SET note = 'ค่าเดินทาง' WHERE sync_id = 'travel-jan';
                 INSERT INTO transactions (amount_satang, sync_id, date, type, deleted_at)
                    VALUES (99999, 'deleted', '2026-01-01', 'expense', '2026-01-02');",
            )?;
            let source_bytes = std::fs::read(&source)?;
            let source_wal = source.with_file_name("electron.sqlite-wal");
            let wal_bytes = std::fs::read(&source_wal)?;
            let mut app = crate::Desktop {
                page: crate::Page::Transactions,
                ..Default::default()
            };
            assert!(app.open(source.clone()));
            assert!(!app.editable);
            assert!(app.open_writer().is_err());
            app.open_editable_copy(&source, destination.clone());
            assert!(app.editable);
            assert!(app.page == crate::Page::Transactions);
            let clock = Connection::open_in_memory()?;
            app.refresh_calendar_at(&clock, "2025-12-31");
            assert_eq!(app.budget, Some(("2025-12".into(), 31000)));
            app.refresh_calendar_at(&clock, "2026-01-01");
            assert_eq!(app.budget, Some(("2026-01".into(), 62000)));
            assert!(app.calendar.as_ref().unwrap().is_for("2026-01-01"));
            for (prefix, expected) in [
                ("2025-12", (2, 2500000, 34999)),
                ("2026-01", (2, 2600123, 20001)),
                ("2026-02", (1, 0, 45025)),
                ("2026", (4, 2600123, 77569)),
                ("", (6, 5100123, 112568)),
            ] {
                let baseline: (i64, i64, i64) = db.query_row(
                    "SELECT count(*), sum(CASE WHEN type='income' THEN amount_satang ELSE 0 END),
                            sum(CASE WHEN type='expense' THEN amount_satang ELSE 0 END)
                     FROM transactions WHERE deleted_at IS NULL AND date LIKE ?1",
                    [format!("{prefix}%")],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )?;
                assert_eq!(baseline, expected, "source totals for {prefix}");
                let (rows, _) = crate::load_workspace(&destination)?;
                let rows: Vec<_> = rows
                    .iter()
                    .filter(|row| row.date.starts_with(prefix))
                    .collect();
                let (income, expense) = crate::totals(rows.iter().copied());
                assert_eq!(rows.len() as i64, baseline.0, "count for {prefix}");
                assert_eq!(income, i128::from(baseline.1), "income for {prefix}");
                assert_eq!(expense, i128::from(baseline.2), "expense for {prefix}");
                assert_eq!(income - expense, i128::from(baseline.1 - baseline.2));
            }
            let (rows, _) = crate::load_workspace(&destination)?;
            let travel = rows.iter().find(|row| row.note == "ค่าเดินทาง").unwrap();
            assert_eq!(travel.category, "Travel");
            app.refresh_calendar_at(&clock, "2026-02-03");
            assert_eq!(app.budget, Some(("2026-02".into(), 0)));
            assert_eq!(std::fs::read(&source)?, source_bytes);
            assert_eq!(std::fs::read(&source_wal)?, wal_bytes);
            let copy = Connection::open(&destination)?;
            assert_eq!(
                copy.query_row(
                    "SELECT amount_satang FROM transactions WHERE sync_id='example'",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                12543
            );
            assert_eq!(
                copy.query_row("SELECT count(*) FROM nguennguen_rust_workspace", [], |r| {
                    r.get::<_, i64>(0)
                })?,
                1
            );
            assert!(copy_database(&source, &destination).is_err());
            assert!(copy_database(&source, &source).is_err());
            app.save_draft(&crate::Draft {
                category_id: Some(1),
                kind: "expense".into(),
                amount: "45.67".into(),
                date: "2026-12-03".into(),
                ..Default::default()
            })?;
            assert_eq!(
                copy.query_row(
                    "SELECT sum(amount_satang) FROM transactions WHERE date='2026-12-03'",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                17110
            );
            assert_eq!(
                db.query_row("SELECT count(*) FROM transactions", [], |r| r
                    .get::<_, i64>(0))?,
                7
            );
            assert_eq!(
                db.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name='nguennguen_rust_workspace'",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                0
            );
            Ok(())
        })();
        for path in [&source, &destination] {
            if path.is_file() {
                std::fs::remove_file(path)?;
            }
        }
        std::fs::remove_dir(directory)?;
        result
    }
}
