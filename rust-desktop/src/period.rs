use rusqlite::{Connection, Result};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Period {
    Today,
    Week,
    #[default]
    Month,
    Year,
}

impl Period {
    pub const OPTIONS: [(Self, &'static str); 4] = [
        (Self::Today, "วันนี้"),
        (Self::Week, "สัปดาห์นี้"),
        (Self::Month, "เดือนนี้"),
        (Self::Year, "ปีนี้"),
    ];
}

pub struct Calendar {
    today: String,
    week_start: String,
    week_end: String,
    days_in_month: f64,
    weekly_ratio: f64,
    pub months: Vec<String>,
}

impl Calendar {
    pub fn is_for(&self, today: &str) -> bool {
        self.today == today
    }

    pub fn load(db: &Connection, today: &str) -> Result<Self> {
        let (today, week_start, week_end, days_in_month, weekly_ratio) = db.query_row(
            "WITH RECURSIVE
                monday(day) AS (SELECT date(?1,'weekday 0','-6 days')),
                week(day,n) AS (
                    SELECT day,1 FROM monday
                    UNION ALL SELECT date(day,'+1 day'), n+1 FROM week WHERE n<7
                )
             SELECT date(?1), (SELECT day FROM monday),
                (SELECT max(day) FROM week),
                strftime('%d',date(?1,'start of month','+1 month','-1 day')) + 0.0,
                (SELECT sum(1.0 / strftime('%d',date(day,'start of month','+1 month','-1 day'))) FROM week)",
            [today],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )?;
        let mut stmt = db.prepare(
            "WITH RECURSIVE offsets(n) AS (VALUES(5) UNION ALL SELECT n-1 FROM offsets WHERE n>0)
             SELECT strftime('%Y-%m', date(?1,'start of month',printf('-%d months',n))) FROM offsets ORDER BY n DESC",
        )?;
        let months = stmt
            .query_map([&today], |row| row.get(0))?
            .collect::<Result<_>>()?;
        Ok(Self {
            today,
            week_start,
            week_end,
            days_in_month,
            weekly_ratio,
            months,
        })
    }

    pub fn includes(&self, period: Period, date: &str) -> bool {
        match period {
            Period::Today => date == self.today,
            Period::Week => (self.week_start.as_str()..=self.week_end.as_str()).contains(&date),
            Period::Month => date.starts_with(&self.today[..7]),
            Period::Year => date.starts_with(&self.today[..4]),
        }
    }

    pub fn budget(&self, period: Period, monthly: i64) -> i128 {
        match period {
            Period::Month => i128::from(monthly),
            Period::Year => i128::from(monthly) * 12,
            Period::Today => (monthly as f64 / self.days_in_month).round() as i128,
            Period::Week => (monthly as f64 * self.weekly_ratio).round() as i128,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct ParityCase {
        today: String,
        monthly: i64,
        rows: Vec<(String, String, i64)>,
        expected: [[i128; 3]; 4],
    }

    #[test]
    fn rust_shares_the_same_date_amount_and_budget_cases_as_electron() -> Result<()> {
        let cases: Vec<ParityCase> =
            serde_json::from_str(include_str!("../../tests/period-parity.json"))
                .expect("valid shared parity fixture");
        let db = Connection::open_in_memory()?;
        for case in cases {
            let calendar = Calendar::load(&db, &case.today)?;
            let rows: Vec<_> = case
                .rows
                .into_iter()
                .enumerate()
                .map(|(id, (date, kind, satang))| crate::Transaction {
                    id: id as i64,
                    category_id: None,
                    date,
                    kind,
                    satang,
                    category: String::new(),
                    category_color: None,
                    note: String::new(),
                })
                .collect();
            for ((period, label), expected) in Period::OPTIONS.into_iter().zip(case.expected) {
                let (income, expense) =
                    crate::totals(rows.iter().filter(|r| calendar.includes(period, &r.date)));
                assert_eq!(
                    [income, expense, calendar.budget(period, case.monthly)],
                    expected,
                    "{} {label}",
                    case.today
                );
            }
        }
        Ok(())
    }

    #[test]
    fn week_crosses_month_and_year_and_history_keeps_empty_months() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let calendar = Calendar::load(&db, "2026-01-01")?;
        assert!(calendar.includes(Period::Week, "2025-12-29"));
        assert!(calendar.includes(Period::Week, "2026-01-04"));
        assert!(!calendar.includes(Period::Week, "2026-01-05"));
        assert!(!calendar.includes(Period::Year, "2025-12-29"));
        assert_eq!(
            calendar.months,
            [
                "2025-08", "2025-09", "2025-10", "2025-11", "2025-12", "2026-01"
            ]
        );
        assert_eq!(calendar.budget(Period::Week, 31_000), 7_000);
        let leap = Calendar::load(&db, "2024-02-29")?;
        assert_eq!(leap.budget(Period::Week, 29_000), 6_806);
        assert_eq!(leap.budget(Period::Today, 29_000), 1_000);
        Ok(())
    }
}
