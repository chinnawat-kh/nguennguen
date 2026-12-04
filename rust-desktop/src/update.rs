use serde::Deserialize;

pub const RELEASES: &str = "https://github.com/chinnawat-kh/nguennguen/releases";
const API: &str = "https://api.github.com/repos/chinnawat-kh/nguennguen/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

pub struct Available {
    pub version: String,
    pub page: String,
}

#[derive(Default)]
pub enum Check {
    #[default]
    Idle,
    Pending(std::sync::mpsc::Receiver<Result<Option<Available>, ()>>),
    Done(Result<Option<Available>, ()>),
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let result = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(result)
}

fn newest(releases: Vec<Release>, current: [u32; 3]) -> Option<([u32; 3], Available)> {
    releases
        .into_iter()
        .filter_map(|r| {
            let v = r
                .tag_name
                .strip_prefix("rust-v")
                .or_else(|| r.tag_name.strip_prefix('v'))?;
            let number = version(v)?;
            let canonical = format!("{}.{}.{}", number[0], number[1], number[2]);
            let installer = format!("NguenNguen-Rust-{canonical}-windows-x64-Setup.exe");
            if r.draft
                || number <= current
                || v != canonical
                || !r.assets.iter().any(|a| a.name == installer)
            {
                return None;
            }
            Some((
                number,
                Available {
                    version: canonical,
                    page: format!("{RELEASES}/tag/{}", r.tag_name),
                },
            ))
        })
        .max_by_key(|(number, _)| *number)
}

fn fetch() -> Result<Option<Available>, ()> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("NguenNguen-Rust/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|_| ())?;
    let current = version(env!("CARGO_PKG_VERSION")).ok_or(())?;
    let mut best = None;
    for page in 1.. {
        let response = client
            .get(API)
            .query(&[("per_page", 100), ("page", page)])
            .header("Accept", "application/vnd.github+json")
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text())
            .map_err(|_| ())?;
        let releases: Vec<Release> = serde_json::from_str(&response).map_err(|_| ())?;
        let last = releases.len() < 100;
        if let Some(found) = newest(releases, current)
            && best.as_ref().is_none_or(|(number, _)| found.0 > *number)
        {
            best = Some(found);
        }
        if last {
            return Ok(best.map(|(_, release)| release));
        }
    }
    unreachable!()
}

impl Check {
    pub fn start(&mut self, ctx: crate::egui::Context) {
        let (sender, receiver) = std::sync::mpsc::channel();
        *self = Self::Pending(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(fetch());
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Self::Pending(receiver) = self {
            match receiver.try_recv() {
                Ok(result) => *self = Self::Done(result),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => *self = Self::Done(Err(())),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numeric_versions_and_ignores_electron_drafts_and_missing_installers() {
        let releases = [
            ("v9.0.0", false, "nguennguen-9.0.0-setup.exe"),
            (
                "rust-v8.0.0",
                true,
                "NguenNguen-Rust-8.0.0-windows-x64-Setup.exe",
            ),
            ("rust-v7.0.0", false, "source.zip"),
            (
                "rust-v1.6.0",
                false,
                "NguenNguen-Rust-1.6.0-windows-x64-Setup.exe",
            ),
            (
                "rust-v1.9.0",
                false,
                "NguenNguen-Rust-1.9.0-windows-x64-Setup.exe",
            ),
            (
                "rust-v1.10.0",
                false,
                "NguenNguen-Rust-1.10.0-windows-x64-Setup.exe",
            ),
        ];
        let fixture = || {
            releases
                .iter()
                .map(|(tag, draft, name)| Release {
                    tag_name: (*tag).into(),
                    draft: *draft,
                    assets: vec![Asset {
                        name: (*name).into(),
                    }],
                })
                .collect()
        };
        let (_, found) = newest(fixture(), [1, 6, 0]).unwrap();
        assert_eq!(found.version, "1.10.0");
        assert!(found.page.ends_with("/rust-v1.10.0"));
        assert!(newest(fixture(), [1, 10, 0]).is_none());
    }
}
