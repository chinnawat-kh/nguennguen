use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::Path,
    time::{Duration, Instant},
};
use url::Url;

type Outcome<T> = Result<T, Box<dyn Error>>;
const FILE_LIMIT: u64 = 50 * 1024 * 1024;

#[derive(Deserialize)]
struct Credentials {
    installed: DesktopClient,
}

#[derive(Deserialize)]
struct DesktopClient {
    client_id: String,
    client_secret: String,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileList {
    files: Vec<DriveFile>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct DriveFile {
    id: String,
    name: String,
    #[serde(rename = "createdTime", default)]
    created_time: String,
}

fn random_value() -> Outcome<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "Could not generate random OAuth data")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn callback(request: &str, state: &str) -> Option<Result<String, &'static str>> {
    let mut words = request.split_whitespace();
    if words.next()? != "GET" {
        return None;
    }
    let target = words.next()?;
    if !target.starts_with("/callback?") {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let fields: std::collections::HashMap<_, _> = url.query_pairs().collect();
    if fields.get("state")?.as_ref() != state {
        return None;
    }
    if fields.contains_key("error") {
        return Some(Err("Google authorization was declined"));
    }
    Some(
        fields
            .get("code")
            .filter(|code| !code.is_empty())
            .map(|code| code.to_string())
            .ok_or("Google returned no authorization code"),
    )
}

fn authorize(http: &Client, client: DesktopClient) -> Outcome<Token> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let redirect = format!(
        "http://127.0.0.1:{}/callback",
        listener.local_addr()?.port()
    );
    let verifier = random_value()?;
    let state = random_value()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut auth = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
    auth.query_pairs_mut().extend_pairs([
        ("client_id", client.client_id.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("response_type", "code"),
        ("scope", "https://www.googleapis.com/auth/drive.file"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", state.as_str()),
        ("prompt", "select_account"),
    ]);
    webbrowser::open(auth.as_str()).map_err(|_| "Could not open the default browser")?;
    let deadline = Instant::now() + Duration::from_secs(180);
    let code = loop {
        if Instant::now() >= deadline {
            return Err("Google authorization timed out".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                stream.set_write_timeout(Some(Duration::from_secs(2)))?;
                let mut request = String::new();
                let response = BufReader::new(&mut stream)
                    .take(8192)
                    .read_line(&mut request)
                    .ok()
                    .and_then(|_| callback(&request, &state));
                let (status, body) = match &response {
                    Some(Ok(_)) => ("200 OK", "Authorization received. Return to NguenNguen."),
                    Some(Err(_)) => (
                        "400 Bad Request",
                        "Authorization failed. Return to NguenNguen.",
                    ),
                    None => ("404 Not Found", "No matching authorization request."),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                if let Some(response) = response {
                    break response?;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(75))
            }
            Err(error) => return Err(error.into()),
        }
    };
    let response = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("code", code.as_str()),
            ("code_verifier", verifier.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .map_err(|_| "Could not reach Google token endpoint")?;
    serde_json::from_slice(&bounded(response, 64 * 1024)?).map_err(Into::into)
}

fn bounded(response: reqwest::blocking::Response, limit: u64) -> Outcome<Vec<u8>> {
    let mut result = Vec::new();
    response
        .error_for_status()?
        .take(limit + 1)
        .read_to_end(&mut result)?;
    if result.len() as u64 > limit {
        return Err("Google Drive response is too large".into());
    }
    Ok(result)
}

fn connect(credentials_file: &Path) -> Outcome<(Client, Token)> {
    let mut credentials = Vec::new();
    std::fs::File::open(credentials_file)?
        .take(65_537)
        .read_to_end(&mut credentials)?;
    if credentials.len() > 65_536 {
        return Err("OAuth configuration file is too large".into());
    }
    let credentials: Credentials = serde_json::from_slice(&credentials)
        .map_err(|_| "Choose the Google OAuth Desktop app JSON configuration")?;
    let http = Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let token = authorize(&http, credentials.installed)?;
    Ok((http, token))
}

pub fn download(credentials_file: &Path) -> Outcome<super::backup::Backup> {
    let (http, token) = connect(credentials_file)?;
    let mut page = None;
    let mut seen_pages = std::collections::HashSet::new();
    let mut files = Vec::new();
    loop {
        let mut request = http.get("https://www.googleapis.com/drive/v3/files")
            .bearer_auth(&token.access_token)
            .query(&[
                ("q", "trashed = false and (name = 'nguennguen-sync.json' or appProperties has { key='nguennguenFormat' and value='rust-sync-v2' })"),
                ("fields", "nextPageToken,files(id,name,createdTime)"),
                ("pageSize", "100"),
            ]);
        if let Some(cursor) = &page {
            request = request.query(&[("pageToken", cursor)]);
        }
        let list: FileList = serde_json::from_slice(&bounded(request.send()?, 128 * 1024)?)?;
        files.extend(list.files);
        if files.len() > 100 {
            return Err("Too many sync snapshots to merge at once (maximum 100)".into());
        }
        let Some(cursor) = list.next_page_token else {
            break;
        };
        if !seen_pages.insert(cursor.clone()) || seen_pages.len() >= 20 {
            return Err("Could not finish listing Google Drive snapshots".into());
        }
        page = Some(cursor);
    }
    if files
        .iter()
        .filter(|file| file.name == "nguennguen-sync.json")
        .count()
        > 1
    {
        return Err("Multiple Electron sync files found in Google Drive.".into());
    }
    files.sort_by(|a, b| {
        (a.name != "nguennguen-sync.json", &a.created_time, &a.id).cmp(&(
            b.name != "nguennguen-sync.json",
            &b.created_time,
            &b.id,
        ))
    });
    let mut budget = FILE_LIMIT;
    let mut merged: Option<super::backup::Backup> = None;
    for file in files {
        let mut url = Url::parse("https://www.googleapis.com/drive/v3/files/")?;
        url.path_segments_mut()
            .map_err(|_| "Invalid Google Drive URL")?
            .pop_if_empty()
            .push(&file.id);
        url.query_pairs_mut().append_pair("alt", "media");
        let response = http.get(url).bearer_auth(&token.access_token).send()?;
        let bytes = bounded(response, budget)?;
        budget -= bytes.len() as u64;
        let snapshot = super::backup::Backup::from_drive(&bytes)?;
        merged = Some(match merged {
            Some(previous) => previous.merge_newer(snapshot)?,
            None => snapshot,
        });
    }
    merged.ok_or_else(|| "No sync file found. Check your Google account and OAuth project.".into())
}

fn multipart(name: &str, bytes: &[u8], boundary: &str) -> Outcome<Vec<u8>> {
    let metadata = serde_json::to_vec(&serde_json::json!({
        "name": name,
        "mimeType": "application/json",
        "appProperties": { "nguennguenFormat": "rust-sync-v2" }
    }))?;
    let mut body = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n")
        .into_bytes();
    body.extend_from_slice(&metadata);
    body.extend_from_slice(
        format!("\r\n--{boundary}\r\nContent-Type: application/json\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    Ok(body)
}

pub fn publish_copy(credentials_file: &Path, workspace: &Path) -> Outcome<String> {
    let bytes = super::backup::Backup::encode_drive(workspace)?;
    let (http, token) = connect(credentials_file)?;
    let unique = random_value()?;
    let name = format!("nguennguen-rust-{}.json", &unique[..16]);
    let boundary = format!("nguennguen-{}", random_value()?);
    let response = http
        .post("https://www.googleapis.com/upload/drive/v3/files")
        .bearer_auth(&token.access_token)
        .query(&[("uploadType", "multipart"), ("fields", "id,name")])
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/related; boundary={boundary}"),
        )
        .body(multipart(&name, &bytes, &boundary)?)
        .send()?;
    let created: DriveFile = serde_json::from_slice(&bounded(response, 64 * 1024)?)?;
    if created.id.is_empty() || created.name != name {
        return Err("Google Drive did not confirm the new snapshot".into());
    }
    Ok(created.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upload_body_has_metadata_marker_and_preserves_json_bytes() -> Outcome<()> {
        let payload = br#"{"version":2,"transactions":[],"categories":[],"budgets":[]}"#;
        let bytes = multipart("nguennguen-rust-test.json", payload, "example-boundary")?;
        let body = std::str::from_utf8(&bytes)?;
        assert!(body.starts_with("--example-boundary\r\n"));
        assert!(body.contains(r#""nguennguenFormat":"rust-sync-v2""#));
        assert!(body.contains(std::str::from_utf8(payload)?));
        assert!(body.ends_with("\r\n--example-boundary--\r\n"));
        Ok(())
    }
    #[test]
    fn callback_accepts_only_matching_state_and_decodes_the_code() {
        assert!(
            callback(
                "GET /callback?state=wrong&code=example HTTP/1.1",
                "expected"
            )
            .is_none()
        );
        assert_eq!(
            callback(
                "GET /callback?state=expected&code=a%2Bb HTTP/1.1",
                "expected"
            ),
            Some(Ok("a+b".into()))
        );
        assert!(matches!(
            callback(
                "GET /callback?state=expected&error=access_denied HTTP/1.1",
                "expected"
            ),
            Some(Err(_))
        ));
    }
}
