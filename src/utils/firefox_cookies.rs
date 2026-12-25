use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};

use crate::error::{InnertubeError, Result};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self> {
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}-{pid}-{nanos}-{seq}"));
        fs::create_dir_all(&dir).map_err(|e| {
            InnertubeError::Other(format!(
                "Failed to create temp directory for Firefox cookies: {e}"
            ))
        })?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Load YouTube cookies from a local Firefox profile using a `yt-dlp`-style spec:
/// `firefox`, `firefox:<profile>`, `firefox::<container>`, or `firefox:<profile>::<container>`.
///
/// Only Firefox is supported because Chromium browsers on Windows use App-Bound Encryption.
pub fn load_youtube_cookies_from_browser(spec: &str) -> Result<String> {
    let profile_spec = parse_firefox_spec(spec)?;
    let db_path = resolve_firefox_cookies_db(profile_spec.as_deref())?;
    read_youtube_cookies_from_sqlite(&db_path)
}

/// Parse a browser cookie specification and ensure it targets Firefox.
/// Returns the optional profile name or path.
fn parse_firefox_spec(spec: &str) -> Result<Option<String>> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(InnertubeError::Other(
            "Empty --cookies-from-browser specification".to_string(),
        ));
    }

    let (before_container, _container) = match trimmed.split_once("::") {
        Some((before, container)) => (before, Some(container)),
        None => (trimmed, None),
    };

    let (browser, profile) = match before_container.split_once(':') {
        Some((b, p)) => {
            let p_trimmed = p.trim();
            (
                b.trim(),
                (!p_trimmed.is_empty()).then(|| p_trimmed.to_string()),
            )
        }
        None => (before_container.trim(), None),
    };

    if !browser.eq_ignore_ascii_case("firefox") {
        return Err(InnertubeError::Other(format!(
            "Only Firefox is supported for --cookies-from-browser in innertube-rs (got '{browser}'). Use --cookies <cookies.txt> for other browsers."
        )));
    }

    Ok(profile)
}

fn firefox_base_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "windows")]
    {
        if let Some(app_data) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(app_data).join("Mozilla").join("Firefox"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("Firefox"),
            );
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            dirs.push(home.join(".mozilla").join("firefox"));
            dirs.push(
                home.join("snap")
                    .join("firefox")
                    .join("common")
                    .join(".mozilla")
                    .join("firefox"),
            );
            dirs.push(
                home.join(".var")
                    .join("app")
                    .join("org.mozilla.firefox")
                    .join(".mozilla")
                    .join("firefox"),
            );
        }
    }

    dirs
}

fn resolve_firefox_cookies_db(profile_spec: Option<&str>) -> Result<PathBuf> {
    if let Some(spec) = profile_spec {
        let candidate = Path::new(spec);
        if candidate.is_file() {
            return Ok(candidate.to_path_buf());
        }
        if candidate.is_dir() {
            let db = candidate.join("cookies.sqlite");
            if db.is_file() {
                return Ok(db);
            }
        }
    }

    let base_dirs = firefox_base_dirs();
    for base in &base_dirs {
        if !base.is_dir() {
            continue;
        }

        if let Some(spec) = profile_spec {
            let direct_profiles = base.join("Profiles").join(spec).join("cookies.sqlite");
            if direct_profiles.is_file() {
                return Ok(direct_profiles);
            }
            let direct_base = base.join(spec).join("cookies.sqlite");
            if direct_base.is_file() {
                return Ok(direct_base);
            }
        }

        if let Some(db) = resolve_profile_from_ini(base, profile_spec) {
            return Ok(db);
        }

        if profile_spec.is_none() {
            if let Some(db) = scan_for_firefox_profile(base) {
                return Ok(db);
            }
        }
    }

    match profile_spec {
        Some(spec) => Err(InnertubeError::NotFound(format!(
            "Firefox profile '{spec}' with cookies.sqlite not found"
        ))),
        None => Err(InnertubeError::NotFound(
            "No Firefox profile with cookies.sqlite found".to_string(),
        )),
    }
}

#[derive(Default)]
struct IniSection {
    header: String,
    name: Option<String>,
    path: Option<String>,
    is_relative: bool,
    is_default: bool,
    install_default: Option<String>,
}

fn parse_profiles_ini(content: &str) -> Vec<IniSection> {
    let mut sections = Vec::new();
    let mut current: Option<IniSection> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            if let Some(sec) = current.take() {
                sections.push(sec);
            }
            current = Some(IniSection {
                header: line[1..line.len() - 1].to_string(),
                is_relative: true,
                ..Default::default()
            });
            continue;
        }

        if let (Some(sec), Some((key, val))) = (current.as_mut(), line.split_once('=')) {
            let k = key.trim();
            let v = val.trim();
            match k {
                "Name" => sec.name = Some(v.to_string()),
                "Path" => sec.path = Some(v.to_string()),
                "IsRelative" => sec.is_relative = v == "1",
                "Default" => {
                    if sec.header.starts_with("Install") {
                        sec.install_default = Some(v.to_string());
                    } else {
                        sec.is_default = v == "1";
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(sec) = current {
        sections.push(sec);
    }

    sections
}

fn profile_path_to_dir(base_dir: &Path, raw_path: &str, is_relative: bool) -> PathBuf {
    let normalized = raw_path.replace('/', std::path::MAIN_SEPARATOR_STR);
    if is_relative {
        base_dir.join(normalized)
    } else {
        PathBuf::from(normalized)
    }
}

fn resolve_profile_from_ini(base_dir: &Path, profile_spec: Option<&str>) -> Option<PathBuf> {
    let ini_path = base_dir.join("profiles.ini");
    let content = fs::read_to_string(ini_path).ok()?;
    let sections = parse_profiles_ini(&content);

    if let Some(spec) = profile_spec {
        let spec_lower = spec.to_lowercase();
        for sec in &sections {
            if !sec.header.starts_with("Profile") {
                continue;
            }
            let Some(ref raw_path) = sec.path else {
                continue;
            };
            let name_matches = sec
                .name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(spec));
            let path_lower = raw_path.replace('\\', "/").to_lowercase();
            let path_matches = path_lower == spec_lower || path_lower.ends_with(&format!("/{spec_lower}"));
            if name_matches || path_matches {
                let db = profile_path_to_dir(base_dir, raw_path, sec.is_relative)
                    .join("cookies.sqlite");
                if db.is_file() {
                    return Some(db);
                }
            }
        }
        return None;
    }

    // 1. Prefer [Install...] Default=<path> (always relative to base_dir)
    for sec in &sections {
        if !sec.header.starts_with("Install") {
            continue;
        }
        if let Some(ref raw_path) = sec.install_default {
            let db = profile_path_to_dir(base_dir, raw_path, true).join("cookies.sqlite");
            if db.is_file() {
                return Some(db);
            }
        }
    }

    // 2. Fallback to [Profile...] with Default=1
    for sec in &sections {
        if sec.header.starts_with("Profile") && sec.is_default {
            if let Some(ref raw_path) = sec.path {
                let db = profile_path_to_dir(base_dir, raw_path, sec.is_relative)
                    .join("cookies.sqlite");
                if db.is_file() {
                    return Some(db);
                }
            }
        }
    }

    None
}

fn scan_for_firefox_profile(base_dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<(u8, SystemTime, PathBuf)> = Vec::new();
    let search_roots = [base_dir.join("Profiles"), base_dir.to_path_buf()];

    for root in search_roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let db = path.join("cookies.sqlite");
            if !db.is_file() {
                continue;
            }
            let dir_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let priority = if dir_name.contains("default-release") {
                2
            } else if dir_name.contains("default") {
                1
            } else {
                0
            };
            let modified = fs::metadata(&db)
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            candidates.push((priority, modified, db));
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates.into_iter().next().map(|(_, _, p)| p)
}

fn copy_sqlite_files(db_path: &Path, dest_dir: &Path, include_wal: bool) -> Result<PathBuf> {
    let file_name = db_path
        .file_name()
        .ok_or_else(|| InnertubeError::Other("Invalid cookies.sqlite path".to_string()))?;
    let dest_db = dest_dir.join(file_name);
    fs::copy(db_path, &dest_db).map_err(|e| {
        InnertubeError::Other(format!(
            "Failed to copy Firefox cookie database ({}): {e}",
            db_path.display()
        ))
    })?;

    if include_wal {
        let base_name = file_name.to_string_lossy();
        for suffix in ["-wal", "-shm"] {
            let sibling_name = format!("{base_name}{suffix}");
            let src_sibling = db_path.with_file_name(&sibling_name);
            if src_sibling.is_file() {
                let _ = fs::copy(&src_sibling, dest_dir.join(&sibling_name));
            }
        }
    }

    Ok(dest_db)
}

fn sqlite_immutable_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 24);
    encoded.push_str("file:");
    if !raw.starts_with('/') {
        encoded.push('/');
    }
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b':' => {
                encoded.push(byte as char);
            }
            b => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    encoded.push_str("?immutable=1");
    encoded
}

fn has_origin_attributes_column(conn: &Connection) -> bool {
    let Ok(mut stmt) = conn.prepare("PRAGMA table_info(moz_cookies)") else {
        return false;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(1)) else {
        return false;
    };
    for col in rows.flatten() {
        if col.eq_ignore_ascii_case("originAttributes") {
            return true;
        }
    }
    false
}

fn query_youtube_cookies(conn: &Connection) -> Result<String> {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    let sql = if has_origin_attributes_column(conn) {
        "SELECT name, value, expiry FROM moz_cookies \
         WHERE (LOWER(host) = '.youtube.com' OR LOWER(host) = 'youtube.com' OR LOWER(host) LIKE '%.youtube.com') \
         AND (originAttributes IS NULL OR originAttributes = '') \
         ORDER BY CASE WHEN LOWER(host) = '.youtube.com' THEN 0 ELSE 1 END, id ASC"
    } else {
        "SELECT name, value, expiry FROM moz_cookies \
         WHERE (LOWER(host) = '.youtube.com' OR LOWER(host) = 'youtube.com' OR LOWER(host) LIKE '%.youtube.com') \
         ORDER BY CASE WHEN LOWER(host) = '.youtube.com' THEN 0 ELSE 1 END, id ASC"
    };

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| InnertubeError::Other(format!("Failed to query Firefox cookies DB: {e}")))?;

    let rows = stmt
        .query_map([], |row| {
            let name: String = row.get(0)?;
            let value: String = row.get(1)?;
            let expiry: i64 = row.get(2)?;
            Ok((name, value, expiry))
        })
        .map_err(|e| InnertubeError::Other(format!("Failed to read Firefox cookies rows: {e}")))?;

    let mut cookies = BTreeMap::new();
    for row in rows {
        let Ok((name, value, expiry)) = row else {
            continue;
        };
        if name.trim().is_empty() {
            continue;
        }
        let expiry_secs = if expiry > 10_000_000_000 {
            expiry / 1000
        } else {
            expiry
        };
        if expiry_secs > 0 && expiry_secs <= now_secs {
            continue;
        }
        cookies.insert(name, value);
    }

    if cookies.is_empty() {
        return Err(InnertubeError::NotFound(
            "No YouTube cookies found in Firefox profile".to_string(),
        ));
    }

    Ok(cookies
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; "))
}

/// Read valid, non-expired YouTube cookies from a Firefox `cookies.sqlite` database.
/// Copies the database (plus `-wal` and `-shm` sidecars) into a temporary directory
/// so reading works safely even while Firefox is running.
pub fn read_youtube_cookies_from_sqlite(db_path: &Path) -> Result<String> {
    if !db_path.is_file() {
        return Err(InnertubeError::NotFound(format!(
            "Firefox cookies database not found: {}",
            db_path.display()
        )));
    }

    // Attempt 1: copy main DB + WAL/SHM sidecars and open read-only.
    let wal_tmp = TempDirGuard::new("innertube-ff-cookies")?;
    let wal_db = copy_sqlite_files(db_path, wal_tmp.path(), true)?;
    if let Ok(conn) = Connection::open_with_flags(&wal_db, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        if let Ok(result) = query_youtube_cookies(&conn) {
            return Ok(result);
        }
    }

    // Attempt 2: copy only main DB and open via immutable=1 URI.
    let imm_tmp = TempDirGuard::new("innertube-ff-cookies-imm")?;
    let imm_db = copy_sqlite_files(db_path, imm_tmp.path(), false)?;
    let uri = sqlite_immutable_uri(&imm_db);
    let conn = Connection::open_with_flags(
        &uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| InnertubeError::Other(format!("Failed to open Firefox cookies DB: {e}")))?;

    query_youtube_cookies(&conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_firefox_specs_and_rejects_other_browsers() {
        assert_eq!(parse_firefox_spec("firefox").unwrap(), None);
        assert_eq!(parse_firefox_spec("Firefox").unwrap(), None);
        assert_eq!(
            parse_firefox_spec("firefox:my-profile").unwrap(),
            Some("my-profile".to_string())
        );
        assert_eq!(
            parse_firefox_spec("firefox:my-profile::none").unwrap(),
            Some("my-profile".to_string())
        );
        assert_eq!(parse_firefox_spec("firefox::none").unwrap(), None);

        assert!(parse_firefox_spec("chrome").is_err());
        assert!(parse_firefox_spec("brave").is_err());
        assert!(parse_firefox_spec("opera").is_err());
        assert!(parse_firefox_spec("   ").is_err());
    }

    #[test]
    fn reads_only_valid_default_container_youtube_cookies() {
        let tmp = TempDirGuard::new("innertube-ff-test-db").unwrap();
        let db_path = tmp.path().join("cookies.sqlite");
        let conn = Connection::open(&db_path).unwrap();

        conn.execute(
            "CREATE TABLE moz_cookies (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                host TEXT NOT NULL,
                name TEXT NOT NULL,
                value TEXT NOT NULL,
                expiry INTEGER NOT NULL,
                originAttributes TEXT NOT NULL DEFAULT ''
            )",
            [],
        )
        .unwrap();

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let future_sec = now + 86_400;
        let future_ms = (now + 86_400) * 1000;
        let expired_sec = now - 3_600;

        let rows = [
            (".youtube.com", "SAPISID", "sap-val", future_sec, ""),
            (".youtube.com", "SID", "sid-wildcard", future_sec, ""),
            ("www.youtube.com", "SID", "sid-specific", future_sec, ""),
            (".youtube.com", "SESSION_ONLY", "sess-val", 0, ""),
            (".youtube.com", "FUTURE_MS", "ms-val", future_ms, ""),
            (".youtube.com", "EXPIRED", "old-val", expired_sec, ""),
            (".example.com", "OTHER", "nope", future_sec, ""),
            (
                ".youtube.com",
                "CONTAINER_COOKIE",
                "hidden",
                future_sec,
                "^userContextId=1",
            ),
        ];

        for (host, name, value, expiry, oa) in rows {
            conn.execute(
                "INSERT INTO moz_cookies (host, name, value, expiry, originAttributes) VALUES (?1, ?2, ?3, ?4, ?5)",
                (host, name, value, expiry, oa),
            )
            .unwrap();
        }
        drop(conn);

        let header = read_youtube_cookies_from_sqlite(&db_path).unwrap();
        assert_eq!(
            header,
            "FUTURE_MS=ms-val; SAPISID=sap-val; SESSION_ONLY=sess-val; SID=sid-specific"
        );
    }

    #[test]
    fn resolves_profiles_from_profiles_ini() {
        let tmp = TempDirGuard::new("innertube-ff-test-ini").unwrap();
        let base = tmp.path();
        let release_dir = base.join("Profiles").join("abc.default-release");
        let work_dir = base.join("Profiles").join("xyz.work");
        fs::create_dir_all(&release_dir).unwrap();
        fs::create_dir_all(&work_dir).unwrap();
        fs::write(release_dir.join("cookies.sqlite"), b"").unwrap();
        fs::write(work_dir.join("cookies.sqlite"), b"").unwrap();

        let ini = "\
[Install12345]
Default=Profiles/abc.default-release
Locked=1

[Profile0]
Name=work-profile
IsRelative=1
Path=Profiles/xyz.work
Default=1

[Profile1]
Name=default-release
IsRelative=1
Path=Profiles/abc.default-release
";
        fs::write(base.join("profiles.ini"), ini).unwrap();

        // Install default takes priority over Profile Default=1
        assert_eq!(
            resolve_profile_from_ini(base, None),
            Some(release_dir.join("cookies.sqlite"))
        );

        // Named profile lookup
        assert_eq!(
            resolve_profile_from_ini(base, Some("work-profile")),
            Some(work_dir.join("cookies.sqlite"))
        );

        // Remove Install section and verify Profile Default=1 fallback
        let ini_no_install = "\
[Profile0]
Name=work-profile
IsRelative=1
Path=Profiles/xyz.work
Default=1
";
        fs::write(base.join("profiles.ini"), ini_no_install).unwrap();
        assert_eq!(
            resolve_profile_from_ini(base, None),
            Some(work_dir.join("cookies.sqlite"))
        );
    }
}
