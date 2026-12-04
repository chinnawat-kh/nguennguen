use rusqlite::{Connection, OptionalExtension};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    #[default]
    Thb,
    Usd,
    Eur,
    Gbp,
    Sgd,
}

impl Currency {
    pub const OPTIONS: [Self; 5] = [Self::Thb, Self::Usd, Self::Eur, Self::Gbp, Self::Sgd];

    pub fn code(self) -> &'static str {
        match self {
            Self::Thb => "THB",
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Gbp => "GBP",
            Self::Sgd => "SGD",
        }
    }

    pub fn load(db: &Connection) -> rusqlite::Result<Self> {
        let has_table: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='nguennguen_rust_currency')",
            [], |row| row.get(0),
        )?;
        if !has_table {
            return Ok(Self::default());
        }
        let code: Option<String> = db
            .query_row(
                "SELECT code FROM nguennguen_rust_currency WHERE id=1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(Self::OPTIONS
            .into_iter()
            .find(|currency| Some(currency.code()) == code.as_deref())
            .unwrap_or_default())
    }

    pub fn store(self, db: &Connection) -> rusqlite::Result<()> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS nguennguen_rust_currency (
            id INTEGER PRIMARY KEY CHECK(id=1), code TEXT NOT NULL
        )",
        )?;
        db.execute(
            "INSERT INTO nguennguen_rust_currency (id,code) VALUES (1,?1)
             ON CONFLICT(id) DO UPDATE SET code=excluded.code",
            [self.code()],
        )?;
        Ok(())
    }
}
