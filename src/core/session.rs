use regex::Regex;
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, AUTHORIZATION, CONTENT_TYPE, COOKIE, ORIGIN,
    REFERER, USER_AGENT,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::constants::{
    clients, DEFAULT_CLIENT_VERSION, DEFAULT_INNERTUBE_KEY, DEFAULT_USER_AGENT,
    GOOGLE_SEARCH_BASE_URL, INNERTUBE_API_BASE_URL, SUPPORTED_CLIENTS, YOUTUBE_BASE_URL,
    YOUTUBE_MUSIC_BASE_URL,
};
use crate::error::{InnertubeError, Result};
use crate::models::context::{
    ClientContext, ConfigInfo, InnerTubeContext, KidsAppInfo, KidsCategorySettings,
    KidsContentSettings, MainAppWebInfo, RequestContext, ThirdPartyContext, UserContext,
};
use crate::utils::proto::{decode_visitor_data, encode_visitor_data, generate_random_string};

/// Configuration options for creating an InnerTube `Session`.
#[derive(Debug, Clone, Default)]
pub struct SessionOptions {
    pub lang: Option<String>,
    pub location: Option<String>,
    pub user_agent: Option<String>,
    pub account_index: Option<usize>,
    /// User-session component used by modern cookie SID authorization.
    /// Discovered from `DATASYNC_ID` when browser cookies are supplied unless
    /// local session generation is requested.
    pub user_session_id: Option<String>,
    pub visitor_data: Option<String>,
    pub client_name: Option<String>,
    pub client_version: Option<String>,
    pub device_category: Option<String>,
    pub time_zone: Option<String>,
    pub enable_safety_mode: Option<bool>,
    pub generate_session_locally: Option<bool>,
    pub fail_fast: Option<bool>,
    pub cookie: Option<String>,
    pub po_token: Option<String>,
    pub on_behalf_of_user: Option<String>,
    pub retrieve_innertube_config: Option<bool>,
}

/// InnerTube Session holding context state, API key, and HTTP client.
#[derive(Debug)]
pub struct Session {
    pub context: InnerTubeContext,
    pub api_key: String,
    pub api_version: String,
    pub account_index: usize,
    pub user_session_id: Option<String>,
    pub config_data: Option<String>,
    pub cookie: Option<String>,
    pub po_token: Option<String>,
    pub http_client: reqwest::Client,
    pub oauth_tokens: std::sync::RwLock<Option<crate::models::oauth::OAuth2Tokens>>,
    pub oauth_client: std::sync::RwLock<Option<crate::models::oauth::OAuth2ClientID>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SwSessionData {
    api_key: String,
    api_version: String,
    context: InnerTubeContext,
}

fn parse_data_sync_id(data_sync_id: &str) -> Option<String> {
    let (first, second) = data_sync_id.split_once("||").unwrap_or((data_sync_id, ""));
    if !second.is_empty() {
        Some(second.to_string())
    } else if !first.is_empty() {
        Some(first.to_string())
    } else {
        None
    }
}

fn extract_user_session_id(html: &str) -> Option<String> {
    let pattern = Regex::new(r#"ytcfg\.set\s*\(\s*(\{.+?\})\s*\)\s*;"#).ok()?;
    for capture in pattern.captures_iter(html) {
        let raw = capture.get(1)?.as_str();
        let Ok(config) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        if let Some(data_sync_id) = config.get("DATASYNC_ID").and_then(Value::as_str) {
            return parse_data_sync_id(data_sync_id);
        }
    }
    None
}

fn generate_sid_auth(
    scheme: &str,
    sid: &str,
    origin: &str,
    timestamp: u64,
    user_session_id: Option<&str>,
) -> String {
    let input = if let Some(user_session_id) = user_session_id {
        format!("{user_session_id} {timestamp} {sid} {origin}")
    } else {
        format!("{timestamp} {sid} {origin}")
    };
    let digest = Sha1::digest(input.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if user_session_id.is_some() {
        format!("{scheme} {timestamp}_{hex}_u")
    } else {
        format!("{scheme} {timestamp}_{hex}")
    }
}

fn client_origin(client_name: &str) -> &'static str {
    if client_name.eq_ignore_ascii_case("WEB_REMIX") || client_name.eq_ignore_ascii_case("YTMUSIC")
    {
        YOUTUBE_MUSIC_BASE_URL
    } else {
        YOUTUBE_BASE_URL
    }
}

fn sid_authorization(
    cookies: &str,
    origin: &str,
    timestamp: u64,
    user_session_id: Option<&str>,
) -> Option<String> {
    let sapisid = crate::utils::auth::get_cookie(cookies, "SAPISID")
        .or_else(|| crate::utils::auth::get_cookie(cookies, "__Secure-3PAPISID"));
    let candidates = [
        ("SAPISIDHASH", sapisid),
        (
            "SAPISID1PHASH",
            crate::utils::auth::get_cookie(cookies, "__Secure-1PAPISID"),
        ),
        (
            "SAPISID3PHASH",
            crate::utils::auth::get_cookie(cookies, "__Secure-3PAPISID"),
        ),
    ];
    let values: Vec<String> = candidates
        .into_iter()
        .filter_map(|(scheme, sid)| {
            sid.map(|sid| generate_sid_auth(scheme, sid, origin, timestamp, user_session_id))
        })
        .collect();
    (!values.is_empty()).then(|| values.join(" "))
}

impl Clone for Session {
    fn clone(&self) -> Self {
        Self {
            context: self.context.clone(),
            api_key: self.api_key.clone(),
            api_version: self.api_version.clone(),
            account_index: self.account_index,
            user_session_id: self.user_session_id.clone(),
            config_data: self.config_data.clone(),
            cookie: self.cookie.clone(),
            po_token: self.po_token.clone(),
            http_client: self.http_client.clone(),
            oauth_tokens: std::sync::RwLock::new(self.oauth_tokens.read().ok().and_then(|t| t.clone())),
            oauth_client: std::sync::RwLock::new(self.oauth_client.read().ok().and_then(|c| c.clone())),
        }
    }
}

fn build_innertube_url(
    origin: &str,
    api_key: &str,
    endpoint: &str,
    continuation: Option<&str>,
) -> Result<url::Url> {
    let clean_endpoint = endpoint.trim_start_matches('/');
    let mut url = url::Url::parse(&format!("{origin}/youtubei/v1/{clean_endpoint}"))
        .map_err(|error| InnertubeError::Other(format!("invalid InnerTube endpoint URL: {error}")))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("prettyPrint", "false");
        query.append_pair("alt", "json");
        query.append_pair("key", api_key);
        if let Some(token) = continuation {
            query.append_pair("ctoken", token);
            query.append_pair("continuation", token);
        }
    }
    Ok(url)
}

/// Largest HTTP/2 response header block accepted from YouTube.
///
/// hyper's client default is 16 KiB. YouTube's responses carry a
/// `connection-allowlist-report-only` header listing hundreds of Google
/// origins, which pushed the whole header block past 16 KiB in December
/// 2026; hyper then resets every stream with `PROTOCOL_ERROR`. Browsers and
/// curl accept far larger header blocks, so match them instead.
const HTTP2_MAX_HEADER_LIST_SIZE: u32 = 256 * 1024;

impl Session {
    /// Create a new `Session` instance.
    /// Fetches initial config from YouTube's `sw.js_data` or falls back to local generation.
    pub async fn create(mut options: SessionOptions) -> Result<Self> {
        let generate_locally = options.generate_session_locally.unwrap_or(false);
        if options.cookie.is_none() && !generate_locally {
            crate::log::load_dotenv();
            options.cookie = std::env::var("INNERTUBE_COOKIE")
                .or_else(|_| std::env::var("INNERTUBE_COOKIES"))
                .ok();
        }

        let http_client = reqwest::Client::builder()
            .http2_max_header_list_size(HTTP2_MAX_HEADER_LIST_SIZE)
            .cookie_store(true)
            .gzip(true)
            .brotli(true)
            .build()
            .map_err(InnertubeError::Network)?;

        let generate_locally = options.generate_session_locally.unwrap_or(false);
        let fail_fast = options.fail_fast.unwrap_or(false);
        let user_session_id = if options.user_session_id.is_some() {
            options.user_session_id.clone()
        } else if !generate_locally
            && options
                .cookie
                .as_deref()
                .is_some_and(|cookie| !cookie.trim().is_empty())
        {
            Self::fetch_user_session_id(&http_client, &options)
                .await
                .ok()
                .flatten()
        } else {
            None
        };

        let sw_data = if !generate_locally {
            match Self::fetch_sw_session_data(&http_client, &options).await {
                Ok(data) => Some(data),
                Err(err) => {
                    if fail_fast {
                        return Err(err);
                    }
                    None
                }
            }
        } else {
            None
        };

        let (mut context, api_key, api_version) = if let Some(sw) = sw_data {
            (sw.context, sw.api_key, sw.api_version)
        } else {
            let default_ctx = Self::build_default_context(&options);
            (
                default_ctx,
                DEFAULT_INNERTUBE_KEY.to_string(),
                "v1".to_string(),
            )
        };

        if let Some(ref on_behalf_of_user) = options.on_behalf_of_user {
            context
                .user
                .get_or_insert_with(UserContext::default)
                .on_behalf_of_user = Some(on_behalf_of_user.clone());
        }

        let config_lang = options.lang.clone().unwrap_or_else(|| "en-US".to_string());
        let retrieve_config = options.retrieve_innertube_config.unwrap_or(true);

        let mut session = Self {
            context,
            api_key,
            api_version,
            account_index: options.account_index.unwrap_or(0),
            user_session_id,
            config_data: None,
            cookie: options.cookie,
            po_token: options.po_token,
            http_client,
            oauth_tokens: std::sync::RwLock::new(None),
            oauth_client: std::sync::RwLock::new(None),
        };

        if retrieve_config {
            // ponytail: legacy logs this failure; we swallow it (non-fatal).
            // Add a log facade when the crate adopts one.
            let _ = session.fetch_innertube_config(&config_lang).await;
        }

        Ok(session)
    }

    async fn fetch_user_session_id(
        client: &reqwest::Client,
        options: &SessionOptions,
    ) -> Result<Option<String>> {
        let Some(cookie) = options.cookie.as_deref() else {
            return Ok(None);
        };
        let user_agent = options.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT);
        let response = client
            .get(YOUTUBE_BASE_URL)
            .header(ACCEPT, "text/html,*/*")
            .header(USER_AGENT, user_agent)
            .header(COOKIE, cookie)
            .send()
            .await
            .map_err(InnertubeError::Network)?;
        if !response.status().is_success() {
            return Ok(None);
        }
        let html = response.text().await.map_err(InnertubeError::Network)?;
        Ok(extract_user_session_id(&html))
    }

    /// POST `/youtubei/v1/config` and merge `configData`, cold/hot config
    /// hashes into `context.client.config_info`. Non-fatal on failure.
    async fn fetch_innertube_config(&mut self, lang: &str) -> Result<()> {
        let url = format!("{YOUTUBE_BASE_URL}/youtubei/v1/config?prettyPrint=false");

        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
        if let Ok(val) = HeaderValue::from_str(lang) {
            headers.insert(ACCEPT_LANGUAGE, val);
        }
        headers.insert(REFERER, HeaderValue::from_static(YOUTUBE_BASE_URL));
        headers.insert(
            "X-Origin",
            HeaderValue::from_static(YOUTUBE_BASE_URL),
        );
        if let Some(ref vd) = self.context.client.visitor_data {
            if let Ok(val) = HeaderValue::from_str(vd) {
                headers.insert("X-Goog-Visitor-Id", val);
            }
        }
        if let Ok(val) = HeaderValue::from_str(&self.context.client.client_version) {
            headers.insert("X-Youtube-Client-Version", val);
        }
        if let Ok(val) = HeaderValue::from_str(&self.context.client.user_agent) {
            headers.insert(USER_AGENT, val);
        }
        headers.insert(ORIGIN, HeaderValue::from_static(YOUTUBE_BASE_URL));

        let body = serde_json::json!({ "context": self.context });
        let res = self
            .http_client
            .post(&url)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(InnertubeError::Network)?;

        if !res.status().is_success() {
            return Err(InnertubeError::Api {
                status: res.status().to_string(),
                message: "Failed to retrieve InnerTube config".to_string(),
            });
        }

        let json: Value = res.json().await.map_err(InnertubeError::Network)?;
        let group = json
            .get("responseContext")
            .and_then(|v| v.get("globalConfigGroup"));

        let str_field = |v: Option<&Value>| {
            v.and_then(Value::as_str).map(ToString::to_string)
        };

        let config_info = ConfigInfo {
            app_install_data: self
                .context
                .client
                .config_info
                .as_ref()
                .and_then(|c| c.app_install_data.clone()),
            cold_config_data: str_field(
                group
                    .and_then(|g| g.get("rawColdConfigGroup"))
                    .and_then(|g| g.get("configData")),
            ),
            cold_hash_data: str_field(group.and_then(|g| g.get("coldHashData"))),
            hot_hash_data: str_field(group.and_then(|g| g.get("hotHashData"))),
        };

        self.config_data = str_field(json.get("configData"));
        self.context.client.config_info = Some(config_info);

        Ok(())
    }

    /// Fetch session bootstrap data from `https://www.youtube.com/sw.js_data`.
    async fn fetch_sw_session_data(
        client: &reqwest::Client,
        options: &SessionOptions,
    ) -> Result<SwSessionData> {
        let lang = options.lang.as_deref().unwrap_or("en-US");
        let user_agent = options.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT);
        let time_zone = options.time_zone.as_deref().unwrap_or("UTC");

        let visitor_id = if let Some(ref vd) = options.visitor_data {
            decode_visitor_data(vd)
                .map(|v| v.id)
                .unwrap_or_else(|_| generate_random_string(11))
        } else {
            generate_random_string(11)
        };

        let escaped_tz = time_zone.replace('/', ".");
        let cookie_header = format!("PREF=tz={escaped_tz};VISITOR_INFO1_LIVE={visitor_id};");

        let url = format!("{YOUTUBE_BASE_URL}/sw.js_data");
        let response = client
            .get(&url)
            .header(ACCEPT, "*/*")
            .header(ACCEPT_LANGUAGE, lang)
            .header(USER_AGENT, user_agent)
            .header(REFERER, format!("{YOUTUBE_BASE_URL}/sw.js"))
            .header(COOKIE, cookie_header)
            .send()
            .await
            .map_err(InnertubeError::Network)?;

        if !response.status().is_success() {
            return Err(InnertubeError::Api {
                status: response.status().to_string(),
                message: format!("Failed to retrieve sw.js_data: HTTP {}", response.status()),
            });
        }

        let text = response.text().await.map_err(InnertubeError::Network)?;
        let clean_json_str = text.trim_start_matches(")]}'").trim();

        let data: Value = serde_json::from_str(clean_json_str)?;

        // JSPB array: data[0][2] -> [[device_info], api_key]
        let ytcfg = data
            .get(0)
            .and_then(|v| v.get(2))
            .ok_or_else(|| InnertubeError::Other("Invalid sw.js_data structure".into()))?;

        let device_info = ytcfg
            .get(0)
            .and_then(|v| v.get(0))
            .ok_or_else(|| InnertubeError::Other("device_info not found in sw.js_data".into()))?;

        let api_key = ytcfg
            .get(1)
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_INNERTUBE_KEY)
            .to_string();

        let hl = options.lang.clone().unwrap_or_else(|| {
            device_info
                .get(0)
                .and_then(Value::as_str)
                .unwrap_or("en")
                .to_string()
        });
        let gl = options.location.clone().unwrap_or_else(|| {
            device_info
                .get(1)
                .and_then(Value::as_str)
                .unwrap_or("US")
                .to_string()
        });
        let remote_host = device_info
            .get(3)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let visitor_data = options.visitor_data.clone().or_else(|| {
            device_info
                .get(13)
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        });
        let client_version = options.client_version.clone().unwrap_or_else(|| {
            device_info
                .get(16)
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_CLIENT_VERSION)
                .to_string()
        });
        let os_name = device_info
            .get(17)
            .and_then(Value::as_str)
            .unwrap_or("Windows")
            .to_string();
        let os_version = device_info
            .get(18)
            .and_then(Value::as_str)
            .unwrap_or("10.0")
            .to_string();
        let client_tz = device_info
            .get(79)
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .or_else(|| options.time_zone.clone());
        let browser_name = device_info
            .get(86)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let browser_version = device_info
            .get(87)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let device_make = device_info
            .get(11)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let device_model = device_info
            .get(12)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let device_experiment_id = device_info
            .get(103)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let rollout_token = device_info
            .get(107)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let app_install_data = device_info
            .get(61)
            .and_then(Value::as_array)
            .and_then(|arr| arr.last())
            .and_then(Value::as_str)
            .map(|s| s.to_string());

        let mut context = InnerTubeContext {
            client: ClientContext {
                hl,
                gl,
                remote_host,
                visitor_data,
                client_name: options
                    .client_name
                    .clone()
                    .unwrap_or_else(|| "WEB".to_string()),
                client_version,
                os_name,
                os_version,
                platform: options
                    .device_category
                    .clone()
                    .unwrap_or_else(|| "DESKTOP".to_string())
                    .to_uppercase(),
                client_form_factor: "UNKNOWN_FORM_FACTOR".to_string(),
                user_agent: user_agent.to_string(),
                android_sdk_version: None,
                device_make,
                device_model,
                time_zone: client_tz,
                utc_offset_minutes: Some(0),
                browser_name,
                browser_version,
                device_experiment_id,
                rollout_token,
                ..Self::base_client_fields()
            },
            user: Some(UserContext {
                enable_safety_mode: options.enable_safety_mode.unwrap_or(false),
                locked_safety_mode: false,
                on_behalf_of_user: None,
            }),
            request: Some(RequestContext {
                use_ssl: true,
                internal_experiment_flags: Some(Vec::new()),
            }),
            third_party: None,
        };

        if let Some(app_install_data) = app_install_data {
            context.client.config_info = Some(ConfigInfo {
                app_install_data: Some(app_install_data),
                ..ConfigInfo::default()
            });
        }

        Ok(SwSessionData {
            api_key,
            api_version: "v1".to_string(),
            context,
        })
    }

    /// Static client fields shared by every context (legacy `#buildContext`).
    fn base_client_fields() -> ClientContext {
        ClientContext {
            hl: String::new(),
            gl: String::new(),
            remote_host: None,
            visitor_data: None,
            client_name: String::new(),
            client_version: String::new(),
            os_name: String::new(),
            os_version: String::new(),
            platform: String::new(),
            client_form_factor: String::new(),
            user_agent: String::new(),
            android_sdk_version: None,
            device_make: None,
            device_model: None,
            time_zone: None,
            // ponytail: legacy uses the local timezone offset; we pin UTC since
            // the crate has no chrono/tz dependency. Add when a tz dep lands.
            utc_offset_minutes: Some(0),
            screen_density_float: Some(1),
            screen_height_points: Some(1440),
            screen_pixel_density: Some(1),
            screen_width_points: Some(2560),
            user_interface_theme: Some("USER_INTERFACE_THEME_LIGHT".to_string()),
            original_url: Some(YOUTUBE_BASE_URL.to_string()),
            browser_name: None,
            browser_version: None,
            memory_total_kbytes: Some("8000000".to_string()),
            rollout_token: None,
            device_experiment_id: None,
            client_screen: None,
            main_app_web_info: Some(MainAppWebInfo {
                graft_url: YOUTUBE_BASE_URL.to_string(),
                pwa_installability_status: "PWA_INSTALLABILITY_STATUS_UNKNOWN".to_string(),
                web_display_mode: "WEB_DISPLAY_MODE_BROWSER".to_string(),
                is_web_native_share_available: true,
            }),
            config_info: None,
            kids_app_info: None,
        }
    }

    /// Build a default `InnerTubeContext` locally without network calls.
    pub fn build_default_context(options: &SessionOptions) -> InnerTubeContext {
        let current_ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i32)
            .unwrap_or(0);

        let visitor_data = options
            .visitor_data
            .clone()
            .unwrap_or_else(|| encode_visitor_data(&generate_random_string(11), current_ts));

        InnerTubeContext {
            client: ClientContext {
                hl: options.lang.clone().unwrap_or_else(|| "en".to_string()),
                gl: options.location.clone().unwrap_or_else(|| "US".to_string()),
                remote_host: None,
                visitor_data: Some(visitor_data),
                client_name: options
                    .client_name
                    .clone()
                    .unwrap_or_else(|| "WEB".to_string()),
                client_version: options
                    .client_version
                    .clone()
                    .unwrap_or_else(|| DEFAULT_CLIENT_VERSION.to_string()),
                os_name: "Windows".to_string(),
                os_version: "10.0".to_string(),
                platform: options
                    .device_category
                    .clone()
                    .unwrap_or_else(|| "DESKTOP".to_string())
                    .to_uppercase(),
                client_form_factor: "UNKNOWN_FORM_FACTOR".to_string(),
                user_agent: options
                    .user_agent
                    .clone()
                    .unwrap_or_else(|| DEFAULT_USER_AGENT.to_string()),
                android_sdk_version: None,
                device_make: None,
                device_model: None,
                time_zone: options
                    .time_zone
                    .clone()
                    .or_else(|| Some("UTC".to_string())),
                ..Self::base_client_fields()
            },
            user: Some(UserContext {
                enable_safety_mode: options.enable_safety_mode.unwrap_or(false),
                locked_safety_mode: false,
                on_behalf_of_user: None,
            }),
            request: Some(RequestContext {
                use_ssl: true,
                internal_experiment_flags: Some(Vec::new()),
            }),
            third_party: None,
        }
    }

    /// Get numeric client name ID for `X-Youtube-Client-Name` header.
    pub fn client_name_id(client_name: &str) -> &'static str {
        match client_name.to_uppercase().as_str() {
            "WEB" => "1",
            "MWEB" => "2",
            "ANDROID" => "3",
            "IOS" => "5",
            "TVHTML5" | "TV" => "7",
            "ANDROID_CREATOR" => "14",
            "ANDROID_MUSIC" => "21",
            "ANDROID_VR" => "28",
            "WEB_EMBEDDED_PLAYER" | "WEB_EMBEDDED" => "56",
            "WEB_CREATOR" => "62",
            "WEB_REMIX" | "YTMUSIC" => "67",
            "TVHTML5_SIMPLY" | "TV_SIMPLY" => "74",
            "WEB_KIDS" | "YTKIDS" => "76",
            "TVHTML5_SIMPLY_EMBEDDED_PLAYER" | "TV_EMBEDDED" => "85",
            "VISIONOS" => "101",
            _ => "1",
        }
    }

    /// Build standard header map for InnerTube requests.
    pub fn build_innertube_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();

        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("*"));
        headers.insert(ORIGIN, HeaderValue::from_static(YOUTUBE_BASE_URL));

        if let Ok(val) = HeaderValue::from_str(&self.context.client.user_agent) {
            headers.insert(USER_AGENT, val);
        }

        if let Some(ref vd) = self.context.client.visitor_data {
            if let Ok(val) = HeaderValue::from_str(vd) {
                headers.insert("X-Goog-Visitor-Id", val);
            }
        }

        let client_id = Self::client_name_id(&self.context.client.client_name);
        headers.insert("X-Youtube-Client-Name", HeaderValue::from_static(client_id));

        if let Ok(val) = HeaderValue::from_str(&self.context.client.client_version) {
            headers.insert("X-Youtube-Client-Version", val);
        }

        if let Some(ref cookie) = self.cookie {
            if let Ok(val) = HeaderValue::from_str(cookie) {
                headers.insert(COOKIE, val);
            }
        }

        headers
    }

    /// Whether this session has caller-supplied account credentials
    /// (cookie or OAuth2 tokens).
    ///
    /// This only establishes that credentials were configured; YouTube remains
    /// authoritative about whether they are valid for a particular request.
    pub fn is_authenticated(&self) -> bool {
        let has_cookie = self
            .cookie
            .as_deref()
            .is_some_and(|cookie| !cookie.trim().is_empty());
        let has_tokens = self
            .oauth_tokens
            .read()
            .map(|t| t.is_some())
            .unwrap_or(false);
        has_cookie || has_tokens
    }

    /// Sign in with caller-supplied OAuth2 tokens, mirroring legacy
    /// `Session.signIn(credentials)`: validates the tokens and refreshes the
    /// access token when expired.
    pub async fn sign_in_with_tokens(
        &self,
        tokens: crate::models::oauth::OAuth2Tokens,
    ) -> Result<()> {
        if !crate::core::oauth::OAuth2::validate_tokens(&tokens) {
            return Err(InnertubeError::OAuth2("Invalid tokens provided.".to_string()));
        }

        let tokens = if crate::core::oauth::OAuth2::should_refresh_token(&tokens) {
            let client = self.ensure_oauth_client().await?;
            crate::core::oauth::OAuth2::refresh_access_token(
                &self.http_client,
                &client,
                &tokens.refresh_token,
            )
            .await?
        } else {
            tokens
        };

        *self
            .oauth_tokens
            .write()
            .map_err(|e| InnertubeError::Other(format!("oauth token lock poisoned: {e}")))? =
            Some(tokens);

        Ok(())
    }

    /// Sign out, mirroring legacy `Session.signOut`: revokes OAuth2 tokens
    /// when present and clears the session's OAuth state.
    pub async fn sign_out(&self) -> Result<()> {
        if !self.is_authenticated() {
            return Err(InnertubeError::OAuth2(
                "You must be signed in to perform this operation.".to_string(),
            ));
        }

        let tokens = self
            .oauth_tokens
            .read()
            .map_err(|e| InnertubeError::Other(format!("oauth token lock poisoned: {e}")))?
            .clone();

        if let Some(tokens) = tokens {
            crate::core::oauth::OAuth2::revoke_credentials(&self.http_client, &tokens).await?;
            *self
                .oauth_tokens
                .write()
                .map_err(|e| InnertubeError::Other(format!("oauth token lock poisoned: {e}")))? =
                None;
        }

        Ok(())
    }

    /// Stored OAuth2 tokens, if any.
    pub fn oauth_tokens(&self) -> Option<crate::models::oauth::OAuth2Tokens> {
        self.oauth_tokens.read().ok().and_then(|t| t.clone())
    }

    /// Return the stored OAuth2 client identity, scraping YouTube TV when
    /// absent (legacy lazily fetches it in `refreshAccessToken`).
    async fn ensure_oauth_client(&self) -> Result<crate::models::oauth::OAuth2ClientID> {
        if let Some(client) = self
            .oauth_client
            .read()
            .map_err(|e| InnertubeError::Other(format!("oauth client lock poisoned: {e}")))?
            .clone()
        {
            return Ok(client);
        }

        let client = crate::core::oauth::OAuth2::get_client_id(&self.http_client).await?;
        *self
            .oauth_client
            .write()
            .map_err(|e| InnertubeError::Other(format!("oauth client lock poisoned: {e}")))? =
            Some(client.clone());
        Ok(client)
    }

    /// Apply authentication headers to an InnerTube request, mirroring the
    /// auth block of legacy `HTTPClient.fetch`: OAuth bearer (auto-refreshing
    /// expired tokens), then cookie SAPISIDHASH (which takes precedence),
    /// `X-Goog-Authuser`, and `X-Goog-PageId`. Skipped for YouTube Kids
    /// requests and anonymous sessions.
    pub async fn apply_auth_headers(
        &self,
        headers: &mut HeaderMap,
        is_web_kids: bool,
    ) -> Result<()> {
        self.apply_auth_headers_for_origin(headers, is_web_kids, YOUTUBE_BASE_URL)
            .await
    }

    /// Apply authentication headers using the request's actual origin. Music
    /// requests must be signed for `https://music.youtube.com`, not the WEB origin.
    pub async fn apply_auth_headers_for_origin(
        &self,
        headers: &mut HeaderMap,
        is_web_kids: bool,
        origin: &'static str,
    ) -> Result<()> {
        if !self.is_authenticated() || is_web_kids {
            return Ok(());
        }

        let tokens = self
            .oauth_tokens
            .read()
            .map_err(|e| InnertubeError::Other(format!("oauth token lock poisoned: {e}")))?
            .clone();

        if let Some(tokens) = tokens {
            let tokens = if crate::core::oauth::OAuth2::should_refresh_token(&tokens) {
                let client = self.ensure_oauth_client().await?;
                let refreshed = crate::core::oauth::OAuth2::refresh_access_token(
                    &self.http_client,
                    &client,
                    &tokens.refresh_token,
                )
                .await?;
                *self
                    .oauth_tokens
                    .write()
                    .map_err(|e| {
                        InnertubeError::Other(format!("oauth token lock poisoned: {e}"))
                    })? = Some(refreshed.clone());
                refreshed
            } else {
                tokens
            };

            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {}", tokens.access_token)) {
                headers.insert(reqwest::header::AUTHORIZATION, val);
            }
        }

        if let Some(ref cookie) = self.cookie {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or_default();
            if let Some(authorization) =
                sid_authorization(cookie, origin, timestamp, self.user_session_id.as_deref())
            {
                if let Ok(value) = HeaderValue::from_str(&authorization) {
                    headers.insert(AUTHORIZATION, value);
                    if let Ok(value) = HeaderValue::from_str(&self.account_index.to_string()) {
                        headers.insert("X-Goog-Authuser", value);
                    }
                    if let Ok(value) = HeaderValue::from_str(origin) {
                        headers.insert("X-Origin", value);
                    }
                    if self.user_session_id.is_some() {
                        headers.insert(
                            "X-Youtube-Bootstrap-Logged-In",
                            HeaderValue::from_static("true"),
                        );
                    }
                    if let Some(page_id) = self
                        .context
                        .user
                        .as_ref()
                        .and_then(|user| user.on_behalf_of_user.as_deref())
                    {
                        if let Ok(value) = HeaderValue::from_str(page_id) {
                            headers.insert("X-Goog-PageId", value);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Reject account mutations before they can be sent anonymously.
    pub fn ensure_authenticated(&self) -> Result<()> {
        if self.is_authenticated() {
            Ok(())
        } else {
            Err(InnertubeError::AuthenticationRequired(
                "provide an authenticated YouTube cookie when creating the Session".to_string(),
            ))
        }
    }

    pub(crate) async fn ensure_success(
        endpoint: &str,
        response: reqwest::Response,
    ) -> Result<reqwest::Response> {
        if response.status().is_success() {
            return Ok(response);
        }

        let status = response.status().to_string();
        let body = response.text().await.unwrap_or_default();
        let message: String = body.chars().take(8_192).collect();
        Err(InnertubeError::Api {
            status,
            message: format!("{endpoint}: {message}"),
        })
    }

    /// POST request to an InnerTube endpoint (e.g. `/browse`, `/search`, `/player`).
    pub async fn post_innertube(
        &self,
        endpoint: &str,
        mut payload: Value,
    ) -> Result<reqwest::Response> {
        let clean_endpoint = endpoint.trim_start_matches('/');
        let url = format!(
            "{INNERTUBE_API_BASE_URL}/{clean_endpoint}?prettyPrint=false&alt=json&key={}",
            self.api_key
        );

        if let Some(obj) = payload.as_object_mut() {
            if !obj.contains_key("context") {
                obj.insert("context".to_string(), serde_json::to_value(&self.context)?);
            }
        }

        let mut headers = self.build_innertube_headers();
        let is_web_kids = self.context.client.client_name == clients::WEB_KIDS_NAME;
        self.apply_auth_headers(&mut headers, is_web_kids).await?;

        let res = self
            .http_client
            .post(&url)
            .headers(headers)
            .json(&payload)
            .send()
            .await
            .map_err(InnertubeError::Network)?;

        Self::ensure_success(clean_endpoint, res).await
    }

    /// Adjust a context for a specific InnerTube client, mirroring
    /// `HTTPClient.#adjustContext` in YouTube.js. `client` accepts the legacy
    /// aliases from `SUPPORTED_CLIENTS` (e.g. `YTMUSIC`, `YTKIDS`, `TV`).
    pub fn adjust_context(context: &mut InnerTubeContext, client: &str) -> Result<()> {
        let client_upper = client.to_uppercase();

        if !SUPPORTED_CLIENTS.contains(&client_upper.as_str()) {
            return Err(InnertubeError::Other(format!(
                "Invalid client: {client}. Available InnerTube clients: {}",
                SUPPORTED_CLIENTS.join(", ")
            )));
        }

        if client_upper != "WEB" {
            context.client.config_info = None;
        }

        if matches!(
            client_upper.as_str(),
            "ANDROID" | "YTMUSIC_ANDROID" | "YTSTUDIO_ANDROID"
        ) {
            context.client.android_sdk_version = Some(clients::ANDROID_SDK_VERSION);
            context.client.user_agent = clients::ANDROID_USER_AGENT.to_string();
            context.client.os_name = "Android".to_string();
            context.client.os_version = "13".to_string();
            context.client.platform = "MOBILE".to_string();
        }

        match client_upper.as_str() {
            "MWEB" => {
                context.client.client_version = clients::MWEB_VERSION.to_string();
                context.client.client_name = clients::MWEB_NAME.to_string();
                context.client.client_form_factor = "SMALL_FORM_FACTOR".to_string();
                context.client.platform = "MOBILE".to_string();
            }
            "IOS" => {
                context.client.device_make = Some("Apple".to_string());
                context.client.device_model = Some(clients::IOS_DEVICE_MODEL.to_string());
                context.client.client_version = clients::IOS_VERSION.to_string();
                context.client.client_name = clients::IOS_NAME.to_string();
                context.client.platform = "MOBILE".to_string();
                context.client.os_name = clients::IOS_OS_NAME.to_string();
                context.client.os_version = clients::IOS_OS_VERSION.to_string();
                context.client.browser_name = None;
                context.client.browser_version = None;
            }
            "YTMUSIC" => {
                context.client.client_version = clients::WEB_REMIX_VERSION.to_string();
                context.client.client_name = clients::WEB_REMIX_NAME.to_string();
            }
            "ANDROID" => {
                context.client.client_version = clients::ANDROID_VERSION.to_string();
                context.client.client_form_factor = "SMALL_FORM_FACTOR".to_string();
                context.client.client_name = clients::ANDROID_NAME.to_string();
            }
            "ANDROID_VR" => {
                context.client.android_sdk_version = Some(clients::ANDROID_VR_SDK_VERSION);
                context.client.os_name = "Android".to_string();
                context.client.os_version = "12L".to_string();
                context.client.platform = "MOBILE".to_string();
                context.client.user_agent = clients::ANDROID_VR_USER_AGENT.to_string();
                context.client.device_make =
                    Some(clients::ANDROID_VR_DEVICE_MAKE.to_string());
                context.client.device_model =
                    Some(clients::ANDROID_VR_DEVICE_MODEL.to_string());
                context.client.client_version = clients::ANDROID_VR_VERSION.to_string();
                context.client.client_form_factor = "SMALL_FORM_FACTOR".to_string();
                context.client.client_name = clients::ANDROID_VR_NAME.to_string();
            }
            "VISIONOS" => {
                context.client.device_make = Some(clients::VISIONOS_DEVICE_MAKE.to_string());
                context.client.device_model =
                    Some(clients::VISIONOS_DEVICE_MODEL.to_string());
                context.client.client_version = clients::VISIONOS_VERSION.to_string();
                context.client.client_name = clients::VISIONOS_NAME.to_string();
                context.client.platform = "MOBILE".to_string();
                context.client.os_name = clients::VISIONOS_OS_NAME.to_string();
                context.client.os_version = clients::VISIONOS_OS_VERSION.to_string();
                context.client.user_agent = clients::VISIONOS_USER_AGENT.to_string();
                context.client.browser_name = None;
                context.client.browser_version = None;
            }
            "YTMUSIC_ANDROID" => {
                context.client.client_version = clients::ANDROID_MUSIC_VERSION.to_string();
                context.client.client_form_factor = "SMALL_FORM_FACTOR".to_string();
                context.client.client_name = clients::ANDROID_MUSIC_NAME.to_string();
            }
            "YTSTUDIO_ANDROID" => {
                context.client.client_version = clients::ANDROID_CREATOR_VERSION.to_string();
                context.client.client_form_factor = "SMALL_FORM_FACTOR".to_string();
                context.client.client_name = clients::ANDROID_CREATOR_NAME.to_string();
            }
            "TV" => {
                context.client.client_version = clients::TV_VERSION.to_string();
                context.client.client_name = clients::TV_NAME.to_string();
                context.client.user_agent = clients::TV_USER_AGENT.to_string();
            }
            "TV_SIMPLY" => {
                context.client.client_version = clients::TV_SIMPLY_VERSION.to_string();
                context.client.client_name = clients::TV_SIMPLY_NAME.to_string();
            }
            "TV_EMBEDDED" => {
                context.client.client_name = clients::TV_EMBEDDED_NAME.to_string();
                context.client.client_version = clients::TV_EMBEDDED_VERSION.to_string();
                context.client.client_screen = Some("EMBED".to_string());
                context.third_party = Some(ThirdPartyContext {
                    embed_url: YOUTUBE_BASE_URL.to_string(),
                });
            }
            "YTKIDS" => {
                context.client.client_version = clients::WEB_KIDS_VERSION.to_string();
                context.client.client_name = clients::WEB_KIDS_NAME.to_string();
                context.client.kids_app_info = Some(KidsAppInfo {
                    category_settings: KidsCategorySettings {
                        enabled_categories: [
                            "approved_for_you",
                            "black_joy",
                            "camp",
                            "collections",
                            "earth",
                            "explore",
                            "favorites",
                            "gaming",
                            "halloween",
                            "hero",
                            "learning",
                            "move",
                            "music",
                            "reading",
                            "shared_by_parents",
                            "shows",
                            "soccer",
                            "sports",
                            "spotlight",
                            "winter",
                        ]
                        .iter()
                        .map(ToString::to_string)
                        .collect(),
                    },
                    content_settings: KidsContentSettings {
                        corpus_preference: "KIDS_CORPUS_PREFERENCE_YOUNGER".to_string(),
                        kids_no_search_mode: "YT_KIDS_NO_SEARCH_MODE_OFF".to_string(),
                    },
                });
            }
            "WEB_EMBEDDED" => {
                context.client.client_name = clients::WEB_EMBEDDED_NAME.to_string();
                context.client.client_version = clients::WEB_EMBEDDED_VERSION.to_string();
                context.client.client_screen = Some("EMBED".to_string());
                context.third_party = Some(ThirdPartyContext {
                    embed_url: GOOGLE_SEARCH_BASE_URL.to_string(),
                });
            }
            "WEB_CREATOR" => {
                context.client.client_name = clients::WEB_CREATOR_NAME.to_string();
                context.client.client_version = clients::WEB_CREATOR_VERSION.to_string();
            }
            _ => {}
        }

        Ok(())
    }

    /// Apply per-client header overrides after context adjustment, mirroring
    /// the adjusted-client checks in `HTTPClient.fetch`.
    fn apply_client_header_overrides(headers: &mut HeaderMap, adjusted_client_name: &str) {
        match adjusted_client_name {
            name if name == clients::ANDROID_NAME || name == clients::ANDROID_MUSIC_NAME => {
                headers.insert(
                    USER_AGENT,
                    HeaderValue::from_static(clients::ANDROID_USER_AGENT),
                );
                headers.insert("X-GOOG-API-FORMAT-VERSION", HeaderValue::from_static("2"));
            }
            name if name == clients::IOS_NAME => {
                headers.insert(USER_AGENT, HeaderValue::from_static(clients::IOS_USER_AGENT));
            }
            name if name == clients::ANDROID_VR_NAME => {
                headers.insert(
                    USER_AGENT,
                    HeaderValue::from_static(clients::ANDROID_VR_USER_AGENT),
                );
            }
            name if name == clients::VISIONOS_NAME => {
                headers.insert(
                    USER_AGENT,
                    HeaderValue::from_static(clients::VISIONOS_USER_AGENT),
                );
            }
            _ => {}
        }
    }

    /// POST a raw protobuf body to an InnerTube endpoint, mirroring the
    /// `application/x-protobuf` branch of `HTTPClient.fetch` (assumed Android:
    /// Android UA, `X-GOOG-API-FORMAT-VERSION: 2`, no client-version header).
    pub async fn post_innertube_protobuf(
        &self,
        endpoint: &str,
        body: Vec<u8>,
    ) -> Result<reqwest::Response> {
        let clean_endpoint = endpoint.trim_start_matches('/');
        let url = format!(
            "{INNERTUBE_API_BASE_URL}/{clean_endpoint}?prettyPrint=false&alt=json&key={}",
            self.api_key
        );

        let mut headers = self.build_innertube_headers();
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/x-protobuf"),
        );
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static(clients::ANDROID_USER_AGENT),
        );
        headers.insert("X-GOOG-API-FORMAT-VERSION", HeaderValue::from_static("2"));
        headers.remove("X-Youtube-Client-Version");
        self.apply_auth_headers(&mut headers, false).await?;

        let res = self
            .http_client
            .post(&url)
            .headers(headers)
            .body(body)
            .send()
            .await
            .map_err(InnertubeError::Network)?;

        Self::ensure_success(clean_endpoint, res).await
    }

    /// POST request to an InnerTube endpoint using a specific client type
    /// (e.g. `YTMUSIC`, `ANDROID`, `YTKIDS`; see `SUPPORTED_CLIENTS`).
    pub async fn post_innertube_client(
        &self,
        client_name: &str,
        endpoint: &str,
        payload: Value,
    ) -> Result<reqwest::Response> {
        self.post_innertube_client_continuation(client_name, endpoint, payload, None)
            .await
    }

    /// POST request using a specific client while preserving an opaque continuation in the query.
    pub async fn post_innertube_client_continuation(
        &self,
        client_name: &str,
        endpoint: &str,
        mut payload: Value,
        continuation: Option<&str>,
    ) -> Result<reqwest::Response> {
        let clean_endpoint = endpoint.trim_start_matches('/');
        let request_origin = client_origin(client_name);
        let url = build_innertube_url(request_origin, &self.api_key, clean_endpoint, continuation)?;

        let mut adjusted_context = self.context.clone();
        Self::adjust_context(&mut adjusted_context, client_name)?;

        if let Some(obj) = payload.as_object_mut() {
            obj.remove("client");
            obj.insert(
                "context".to_string(),
                serde_json::to_value(&adjusted_context)?,
            );
        }

        let mut headers = self.build_innertube_headers();
        headers.insert(ORIGIN, HeaderValue::from_static(request_origin));
        if request_origin == YOUTUBE_MUSIC_BASE_URL {
            headers.insert(
                REFERER,
                HeaderValue::from_static("https://music.youtube.com/"),
            );
        }
        let client_id = Self::client_name_id(&adjusted_context.client.client_name);
        headers.insert("X-Youtube-Client-Name", HeaderValue::from_static(client_id));
        if let Ok(val) = HeaderValue::from_str(&adjusted_context.client.client_version) {
            headers.insert("X-Youtube-Client-Version", val);
        }
        Self::apply_client_header_overrides(&mut headers, &adjusted_context.client.client_name);
        let is_web_kids = adjusted_context.client.client_name == clients::WEB_KIDS_NAME;
        self.apply_auth_headers_for_origin(&mut headers, is_web_kids, request_origin)
            .await?;

        let res = self
            .http_client
            .post(url)
            .headers(headers)
            .json(&payload)
            .send()
            .await
            .map_err(InnertubeError::Network)?;

        Self::ensure_success(clean_endpoint, res).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_with_cookie(cookie: Option<&str>) -> Session {
        let options = SessionOptions::default();
        Session {
            context: Session::build_default_context(&options),
            api_key: "test-key".to_string(),
            api_version: "v1".to_string(),
            account_index: 0,
            user_session_id: None,
            config_data: None,
            cookie: cookie.map(ToString::to_string),
            po_token: None,
            http_client: reqwest::Client::new(),
            oauth_tokens: std::sync::RwLock::new(None),
            oauth_client: std::sync::RwLock::new(None),
        }
    }

    #[test]
    fn anonymous_session_cannot_mutate_account_state() {
        let session = session_with_cookie(None);
        assert!(!session.is_authenticated());
        assert!(matches!(
            session.ensure_authenticated(),
            Err(InnertubeError::AuthenticationRequired(_))
        ));
    }

    #[test]
    fn configured_cookie_allows_authenticated_request_path() {
        let session = session_with_cookie(Some("SID=test"));
        assert!(session.is_authenticated());
        assert!(session.ensure_authenticated().is_ok());
    }

    #[test]
    fn modern_sid_authorization_uses_user_session_and_secure_cookies() {
        let authorization = sid_authorization(
            "SAPISID=s0; __Secure-1PAPISID=s1; __Secure-3PAPISID=s3",
            YOUTUBE_MUSIC_BASE_URL,
            1_700_000_000,
            Some("user_session"),
        )
        .expect("modern SID cookies should produce authorization");
        assert_eq!(
            authorization,
            "SAPISIDHASH 1700000000_e62c83785193599f21223e35ba49e8c78967aae2_u SAPISID1PHASH 1700000000_d203afad737b9b14c294fd43d9d5b66da64d72ec_u SAPISID3PHASH 1700000000_992fdea0264fba143edc391950741889005ca09e_u"
        );
    }

    #[test]
    fn extracts_user_session_id_from_data_sync_id() {
        assert_eq!(parse_data_sync_id("primary-user||").as_deref(), Some("primary-user"));
        assert_eq!(
            parse_data_sync_id("delegated-page||secondary-user").as_deref(),
            Some("secondary-user")
        );
        assert_eq!(
            extract_user_session_id(
                r#"<script>ytcfg.set({"LOGGED_IN":true,"DATASYNC_ID":"page||user"});</script>"#
            )
            .as_deref(),
            Some("user")
        );
    }

    #[test]
    fn ytmusic_uses_music_origin() {
        assert_eq!(client_origin("YTMUSIC"), YOUTUBE_MUSIC_BASE_URL);
        assert_eq!(client_origin("WEB_REMIX"), YOUTUBE_MUSIC_BASE_URL);
        assert_eq!(client_origin("WEB"), YOUTUBE_BASE_URL);
    }

    #[tokio::test]
    async fn sapisid_cookie_produces_sapisidhash_auth_headers() {
        let session = session_with_cookie(Some("SID=abc; SAPISID=test-sapisid-value; HSID=zzz"));
        let mut headers = HeaderMap::new();
        session.apply_auth_headers(&mut headers, false).await.unwrap();

        let auth = headers
            .get(reqwest::header::AUTHORIZATION)
            .expect("Authorization header")
            .to_str()
            .unwrap()
            .to_string();
        assert!(auth.starts_with("SAPISIDHASH "), "{auth}");
        let digest_part = auth.split('_').nth(1).expect("hash suffix");
        assert_eq!(digest_part.len(), 40, "sha1 hex digest expected");
        assert_eq!(
            headers.get("X-Goog-Authuser").unwrap().to_str().unwrap(),
            "0"
        );
        assert!(headers.get("X-Goog-PageId").is_none());
    }

    #[tokio::test]
    async fn on_behalf_of_user_sets_goog_page_id() {
        let mut session = session_with_cookie(Some("SAPISID=test-sapisid-value"));
        session
            .context
            .user
            .as_mut()
            .unwrap()
            .on_behalf_of_user = Some("123456789".to_string());
        let mut headers = HeaderMap::new();
        session.apply_auth_headers(&mut headers, false).await.unwrap();
        assert_eq!(
            headers.get("X-Goog-PageId").unwrap().to_str().unwrap(),
            "123456789"
        );
    }

    #[tokio::test]
    async fn web_kids_requests_skip_auth_headers() {
        let session = session_with_cookie(Some("SAPISID=test-sapisid-value"));
        let mut headers = HeaderMap::new();
        session.apply_auth_headers(&mut headers, true).await.unwrap();
        assert!(headers.get(reqwest::header::AUTHORIZATION).is_none());
        assert!(headers.get("X-Goog-Authuser").is_none());
    }

    #[tokio::test]
    async fn anonymous_sessions_get_no_auth_headers() {
        let session = session_with_cookie(None);
        let mut headers = HeaderMap::new();
        session.apply_auth_headers(&mut headers, false).await.unwrap();
        assert!(headers.get(reqwest::header::AUTHORIZATION).is_none());
    }

    #[tokio::test]
    async fn valid_oauth_tokens_set_bearer_and_mark_authenticated() {
        let session = session_with_cookie(None);
        assert!(!session.is_authenticated());

        let tokens = crate::models::oauth::OAuth2Tokens {
            access_token: "ya29.test".to_string(),
            refresh_token: "refresh-test".to_string(),
            expiry_date: (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                + 3600)
            .to_string(),
            token_type: Some("Bearer".to_string()),
            scope: None,
        };

        session.sign_in_with_tokens(tokens).await.unwrap();
        assert!(session.is_authenticated());

        let mut headers = HeaderMap::new();
        session.apply_auth_headers(&mut headers, false).await.unwrap();
        assert_eq!(
            headers
                .get(reqwest::header::AUTHORIZATION)
                .unwrap()
                .to_str()
                .unwrap(),
            "Bearer ya29.test"
        );
    }

    #[tokio::test]
    async fn invalid_tokens_are_rejected_on_sign_in() {
        let session = session_with_cookie(None);
        let tokens = crate::models::oauth::OAuth2Tokens {
            access_token: String::new(),
            refresh_token: String::new(),
            expiry_date: String::new(),
            token_type: None,
            scope: None,
        };
        assert!(matches!(
            session.sign_in_with_tokens(tokens).await,
            Err(InnertubeError::OAuth2(_))
        ));
        assert!(!session.is_authenticated());
    }

    #[tokio::test]
    async fn sign_out_requires_authentication() {
        let session = session_with_cookie(None);
        assert!(matches!(
            session.sign_out().await,
            Err(InnertubeError::OAuth2(_))
        ));
    }

    #[test]
    fn oauth_poll_error_mapping_matches_legacy() {
        assert!(crate::core::oauth::map_poll_error("authorization_pending").is_none());
        assert!(crate::core::oauth::map_poll_error("slow_down").is_none());
        assert_eq!(
            crate::core::oauth::map_poll_error("access_denied")
                .unwrap()
                .to_string(),
            "OAuth2 error: Access was denied."
        );
        assert_eq!(
            crate::core::oauth::map_poll_error("expired_token")
                .unwrap()
                .to_string(),
            "OAuth2 error: The device code has expired."
        );
        assert_eq!(
            crate::core::oauth::map_poll_error("something_new")
                .unwrap()
                .to_string(),
            "OAuth2 error: Server returned an unexpected error."
        );
    }

    #[test]
    fn should_refresh_token_compares_expiry() {
        use crate::core::oauth::OAuth2;
        use crate::models::oauth::OAuth2Tokens;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let valid = OAuth2Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            expiry_date: (now + 3600).to_string(),
            token_type: None,
            scope: None,
        };
        assert!(!OAuth2::should_refresh_token(&valid));
        assert!(OAuth2::validate_tokens(&valid));

        let expired = OAuth2Tokens {
            expiry_date: (now - 10).to_string(),
            ..valid.clone()
        };
        assert!(OAuth2::should_refresh_token(&expired));

        let invalid = OAuth2Tokens {
            refresh_token: String::new(),
            ..valid
        };
        assert!(!OAuth2::validate_tokens(&invalid));
    }

    #[test]
    fn continuation_url_preserves_opaque_token_in_both_query_parameters() {
        let token = "opaque+token/with=padding%3D";
        let url = build_innertube_url(YOUTUBE_BASE_URL, "test-key", "/next", Some(token))
            .expect("continuation URL should build");
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();

        assert_eq!(pairs.get("ctoken").map(String::as_str), Some(token));
        assert_eq!(pairs.get("continuation").map(String::as_str), Some(token));
        assert_eq!(pairs.get("key").map(String::as_str), Some("test-key"));
    }
}
