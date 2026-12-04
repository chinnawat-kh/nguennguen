use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
};

type Outcome<T> = Result<T, Box<dyn Error>>;
const FORMAT: &str = "nguennguen-backup";
const LIMIT: u64 = 50 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub struct Backup {
    format: String,
    version: u32,
    #[serde(rename = "createdAt", default)]
    created_at: String,
    data: Data,
}

#[derive(Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    currency: crate::Currency,
    categories: Vec<Category>,
    transactions: Vec<Transaction>,
    budgets: Vec<Budget>,
}

#[derive(Serialize, Deserialize)]
struct DriveSnapshot {
    version: u32,
    #[serde(rename = "syncedAt", default)]
    synced_at: String,
    #[serde(flatten)]
    data: Data,
}

#[derive(Serialize, Deserialize)]
struct Category {
    sync_id: String,
    name: String,
    r#type: String,
    icon: Option<String>,
    color: Option<String>,
    updated_at: Option<String>,
    deleted_at: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Transaction {
    sync_id: String,
    r#type: String,
    amount: f64,
    date: String,
    note: Option<String>,
    category_sync_id: Option<String>,
    updated_at: Option<String>,
    deleted_at: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Budget {
    month: String,
    amount: f64,
    updated_at: Option<String>,
}

fn satang(amount: f64) -> Outcome<i64> {
    let value = (amount * 100.0).round();
    if !amount.is_finite() || amount < 0.0 || value > 9_007_199_254_740_991.0 {
        return Err("จำนวนเงินในไฟล์สำรองไม่ถูกต้อง".into());
    }
    Ok(value as i64)
}

fn valid_id<'a>(id: &'a str, seen: &mut HashSet<&'a str>) -> bool {
    !id.is_empty() && id.encode_utf16().count() <= 200 && seen.insert(id)
}

fn kind(value: &str) -> bool {
    matches!(value, "income" | "expense")
}

fn bounded(value: &Option<String>, limit: usize) -> bool {
    value
        .as_ref()
        .is_none_or(|text| text.encode_utf16().count() <= limit)
}

impl Backup {
    pub fn encode_drive(source: &Path) -> Outcome<Vec<u8>> {
        let backup = snapshot(source)?;
        let bytes = serde_json::to_vec(&DriveSnapshot {
            version: 2,
            synced_at: backup.created_at,
            data: backup.data,
        })?;
        if bytes.len() as u64 > LIMIT {
            return Err("Workspace is larger than 50 MB".into());
        }
        Ok(bytes)
    }

    pub fn from_drive(bytes: &[u8]) -> Outcome<Self> {
        let drive: DriveSnapshot = serde_json::from_slice(bytes)?;
        if drive.version != 2 {
            return Err("Unsupported Google Drive sync format".into());
        }
        let backup = Self {
            format: FORMAT.into(),
            version: 1,
            created_at: String::new(),
            data: drive.data,
        };
        backup.validate()?;
        Ok(backup)
    }

    pub fn merge_local(self, source: &Path) -> Outcome<Self> {
        self.merge_newer(snapshot(source)?)
    }

    // The incoming snapshot wins equal timestamps. Cloud copies are folded in a
    // stable order and the current workspace is folded last.
    pub fn merge_newer(mut self, incoming: Self) -> Outcome<Self> {
        if self.data.currency != incoming.data.currency {
            return Err("Cannot merge workspaces with different currencies".into());
        }
        let clock = Connection::open_in_memory()?;
        let mut time = clock.prepare(
            "SELECT COALESCE(CASE WHEN substr(?1, 11, 1) = ' ' AND length(?1) = 19
                        THEN unixepoch(?1,'utc','subsec') ELSE unixepoch(?1,'subsec') END, 0.0)",
        )?;
        self.data.categories = merge(
            incoming.data.categories,
            self.data.categories,
            |row| (&row.sync_id, row.updated_at.as_deref()),
            &mut time,
        )?;
        self.data.transactions = merge(
            incoming.data.transactions,
            self.data.transactions,
            |row| (&row.sync_id, row.updated_at.as_deref()),
            &mut time,
        )?;
        self.data.budgets = merge(
            incoming.data.budgets,
            self.data.budgets,
            |row| (&row.month, row.updated_at.as_deref()),
            &mut time,
        )?;
        self.validate()?;
        Ok(self)
    }
    fn validate(&self) -> Outcome<()> {
        if self.format != FORMAT || self.version != 1 {
            return Err("ไฟล์นี้ไม่ใช่ไฟล์สำรอง NguenNguen เวอร์ชัน 1".into());
        }
        let data = &self.data;
        if [
            data.categories.len(),
            data.transactions.len(),
            data.budgets.len(),
        ]
        .iter()
        .any(|&n| n > 1_000_000)
        {
            return Err("ไฟล์สำรองมีรายการมากเกินไป".into());
        }
        let mut categories = HashSet::new();
        let mut transactions = HashSet::new();
        let mut months = HashSet::new();
        for c in &data.categories {
            let valid_color = c.color.as_ref().is_none_or(|color| {
                color.is_empty()
                    || color.strip_prefix('#').is_some_and(|hex| {
                        hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())
                    })
            });
            if !valid_id(&c.sync_id, &mut categories)
                || !kind(&c.r#type)
                || c.name.trim().is_empty()
                || c.name.encode_utf16().count() > 100
                || !valid_color
                || !bounded(&c.icon, 50)
                || !bounded(&c.updated_at, 100)
                || !bounded(&c.deleted_at, 100)
            {
                return Err("หมวดหมู่ในไฟล์สำรองไม่ถูกต้อง".into());
            }
        }
        for t in &data.transactions {
            satang(t.amount)?;
            if !valid_id(&t.sync_id, &mut transactions)
                || !kind(&t.r#type)
                || !super::valid_iso_date(&t.date)
                || !bounded(&t.note, 500)
                || !bounded(&t.updated_at, 100)
                || !bounded(&t.deleted_at, 100)
                || t.category_sync_id
                    .as_deref()
                    .is_some_and(|id| !id.is_empty() && !categories.contains(id))
            {
                return Err("ธุรกรรมในไฟล์สำรองไม่ถูกต้อง".into());
            }
        }
        for b in &data.budgets {
            satang(b.amount)?;
            if b.month.len() != 7
                || !super::valid_iso_date(&format!("{}-01", b.month))
                || !months.insert(&b.month)
                || !bounded(&b.updated_at, 100)
            {
                return Err("งบประมาณในไฟล์สำรองไม่ถูกต้อง".into());
            }
        }
        Ok(())
    }

    pub fn read(path: &Path) -> Outcome<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err("ไฟล์สำรองต้องไม่เกิน 50 MB".into());
        }
        let backup: Self = serde_json::from_slice(&bytes)?;
        backup.validate()?;
        Ok(backup)
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.data.transactions.len(),
            self.data.categories.len(),
            self.data.budgets.len(),
        )
    }

    fn replace(&self, db: &mut Connection) -> Outcome<()> {
        let tx = db.transaction()?;
        self.data.currency.store(&tx)?;
        tx.execute_batch("DELETE FROM transactions; DELETE FROM categories; DELETE FROM budgets;")?;
        let mut ids = HashMap::new();
        for c in &self.data.categories {
            tx.execute(
                "INSERT INTO categories (sync_id,name,type,icon,color,updated_at,deleted_at)
                 VALUES (?1,?2,?3,?4,?5,COALESCE(?6,datetime('now','localtime')),?7)",
                params![
                    c.sync_id,
                    c.name,
                    c.r#type,
                    c.icon,
                    c.color,
                    c.updated_at,
                    c.deleted_at
                ],
            )?;
            ids.insert(c.sync_id.as_str(), tx.last_insert_rowid());
        }
        for t in &self.data.transactions {
            let category = t.category_sync_id.as_deref().and_then(|id| ids.get(id));
            tx.execute(
                "INSERT INTO transactions (sync_id,type,amount,amount_satang,date,note,category_id,updated_at,deleted_at)
                 VALUES (?1,?2,0,?3,?4,?5,?6,COALESCE(?7,datetime('now','localtime')),?8)",
                params![t.sync_id, t.r#type, satang(t.amount)?, t.date, t.note, category, t.updated_at, t.deleted_at],
            )?;
        }
        for b in &self.data.budgets {
            tx.execute(
                "INSERT INTO budgets (month,amount,amount_satang,updated_at)
                 VALUES (?1,0,?2,COALESCE(?3,datetime('now','localtime')))",
                params![b.month, satang(b.amount)?, b.updated_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn restore_copy(&self, source: &Path, copy: &Path) -> Outcome<()> {
        let source_db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        OpenOptions::new().write(true).create_new(true).open(copy)?;
        let result = (|| {
            source_db.execute("VACUUM INTO ?1", [copy.to_str().ok_or("พาธไม่ถูกต้อง")?])?;
            let mut db = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            db.pragma_update(None, "foreign_keys", true)?;
            db.execute_batch(
                "CREATE TABLE IF NOT EXISTS nguennguen_rust_workspace (id INTEGER PRIMARY KEY)",
            )?;
            self.replace(&mut db)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(copy);
        }
        result
    }
}

fn merge<T>(
    local: Vec<T>,
    remote: Vec<T>,
    fields: impl Fn(&T) -> (&str, Option<&str>),
    time: &mut rusqlite::Statement<'_>,
) -> Outcome<Vec<T>> {
    let mut result = std::collections::BTreeMap::new();
    for item in remote.into_iter().chain(local) {
        let (key, timestamp) = fields(&item);
        let timestamp: f64 = time.query_row([timestamp], |row| row.get(0))?;
        if result
            .get(key)
            .is_none_or(|(existing, _)| timestamp >= *existing)
        {
            result.insert(key.to_owned(), (timestamp, item));
        }
    }
    Ok(result.into_values().map(|(_, item)| item).collect())
}

fn snapshot(source: &Path) -> Outcome<Backup> {
    let mut db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let tx = db.transaction()?;
    let categories = {
        let mut stmt = tx.prepare(
            "SELECT sync_id,name,type,icon,color,updated_at,deleted_at FROM categories ORDER BY id",
        )?;
        stmt.query_map([], |r| {
            Ok(Category {
                sync_id: r.get(0)?,
                name: r.get(1)?,
                r#type: r.get(2)?,
                icon: r.get(3)?,
                color: r.get(4)?,
                updated_at: r.get(5)?,
                deleted_at: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let transactions = {
        let mut stmt = tx.prepare(
            "SELECT t.sync_id,t.type,t.amount_satang/100.0,t.date,t.note,c.sync_id,t.updated_at,t.deleted_at
             FROM transactions t LEFT JOIN categories c ON t.category_id=c.id ORDER BY t.id"
        )?;
        stmt.query_map([], |r| {
            Ok(Transaction {
                sync_id: r.get(0)?,
                r#type: r.get(1)?,
                amount: r.get(2)?,
                date: r.get(3)?,
                note: r.get(4)?,
                category_sync_id: r.get(5)?,
                updated_at: r.get(6)?,
                deleted_at: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let budgets = {
        let mut stmt =
            tx.prepare("SELECT month,amount_satang/100.0,updated_at FROM budgets ORDER BY month")?;
        stmt.query_map([], |r| {
            Ok(Budget {
                month: r.get(0)?,
                amount: r.get(1)?,
                updated_at: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let created_at = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })?;
    let backup = Backup {
        format: FORMAT.into(),
        version: 1,
        created_at,
        data: Data {
            currency: crate::Currency::load(&tx)?,
            categories,
            transactions,
            budgets,
        },
    };
    backup.validate()?;
    Ok(backup)
}

pub fn export(source: &Path, destination: &Path) -> Outcome<()> {
    let backup = snapshot(source)?;
    let bytes = serde_json::to_vec_pretty(&backup)?;
    if bytes.len() as u64 > LIMIT {
        return Err("ไฟล์สำรองต้องไม่เกิน 50 MB".into());
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    file.write_all(&bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_merge_preserves_newer_tombstones_and_prefers_local_on_ties() -> Outcome<()> {
        let db = Connection::open_in_memory()?;
        let mut clock = db.prepare("SELECT COALESCE(unixepoch(?1,'subsec'),0.0)")?;
        let record = |id: &str, updated_at: &str, deleted: bool| Transaction {
            sync_id: id.into(),
            r#type: "expense".into(),
            amount: 1.50,
            date: "2026-12-03".into(),
            note: None,
            category_sync_id: None,
            updated_at: Some(updated_at.into()),
            deleted_at: deleted.then(|| updated_at.into()),
        };
        let remote = vec![
            record("deleted", "2026-12-03T10:00:00Z", true),
            record("tie", "2026-12-03T09:00:00Z", true),
        ];
        let local = vec![
            record("deleted", "2026-12-03T09:00:00Z", false),
            record("tie", "2026-12-03T09:00:00Z", false),
        ];
        let rows = merge(
            local,
            remote,
            |row| (&row.sync_id, row.updated_at.as_deref()),
            &mut clock,
        )?;
        assert!(rows[0].deleted_at.is_some());
        assert!(rows[1].deleted_at.is_none());
        let payload = br#"{"version":2,"transactions":[],"categories":[],"budgets":[]}"#;
        assert_eq!(Backup::from_drive(payload)?.counts(), (0, 0, 0));
        Ok(())
    }

    #[test]
    fn electron_backup_restores_links_satang_and_deletion_markers() -> Outcome<()> {
        let backup: Backup = serde_json::from_str(
            r##"{
          "format":"nguennguen-backup","version":1,
          "data":{
            "categories":[{"sync_id":"food","name":"อาหาร","type":"expense","color":"#112233"}],
            "transactions":[{"sync_id":"lunch","type":"expense","amount":20.37,"date":"2024-02-29","category_sync_id":"food","deleted_at":"2024-03-01"}],
            "budgets":[{"month":"2024-02","amount":1000.01}]
          }
        }"##,
        )?;
        backup.validate()?;
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE categories(id INTEGER PRIMARY KEY, sync_id TEXT UNIQUE, name TEXT,
                type TEXT, icon TEXT, color TEXT, updated_at TEXT, deleted_at TEXT);
             CREATE TABLE transactions(sync_id TEXT UNIQUE, type TEXT, amount REAL,
                amount_satang INTEGER, date TEXT, note TEXT, category_id INTEGER REFERENCES categories(id),
                updated_at TEXT, deleted_at TEXT);
             CREATE TABLE budgets(month TEXT UNIQUE, amount REAL, amount_satang INTEGER, updated_at TEXT);",
        )?;
        backup.replace(&mut db)?;
        let restored: (i64, String, String) = db.query_row(
            "SELECT t.amount_satang,c.name,t.deleted_at FROM transactions t JOIN categories c ON c.id=t.category_id",
            [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(restored, (2037, "อาหาร".into(), "2024-03-01".into()));
        assert_eq!(
            db.query_row("SELECT amount_satang FROM budgets", [], |row| row
                .get::<_, i64>(0))?,
            100001
        );
        let mut invalid = backup;
        invalid.data.transactions[0].category_sync_id = Some("missing".into());
        assert!(invalid.validate().is_err());
        Ok(())
    }
}
