use serde_json::{json, Value};

use crate::core::session::Session;
use crate::error::{InnertubeError, Result};
use crate::models::account::{
    AccountNotification, AccountNotificationsResponse, HistoryFeed, LibraryFeed,
};
use crate::parser::nodes::misc::text::TextNode;
use crate::parser::nodes::misc::thumbnail::ThumbnailListNode;
use crate::parser::nodes::video::VideoNode;
use crate::parser::{NodeListExt, Parser};

use std::collections::HashMap;
use crate::parser::nodes::misc::navigation::NavigationEndpointNode;

/// Parse a watch history `/browse` response including feed controls, search box,
/// and per-video remove endpoints (`History.ts`).
pub fn parse_history_feed(raw: &Value) -> HistoryFeed {
    let parsed_tree = Parser::parse_tree(raw);
    let videos = parsed_tree.find_videos().into_iter().cloned().collect();
    let continuation_token = parsed_tree.find_continuation_token();

    let mut search_endpoint = None;
    let mut clear_endpoint = None;
    let mut pause_endpoint = None;
    let mut resume_endpoint = None;
    let mut remove_endpoints = HashMap::new();

    fn walk_history_controls(
        val: &Value,
        search_endpoint: &mut Option<NavigationEndpointNode>,
        clear_endpoint: &mut Option<NavigationEndpointNode>,
        pause_endpoint: &mut Option<NavigationEndpointNode>,
        resume_endpoint: &mut Option<NavigationEndpointNode>,
        remove_endpoints: &mut HashMap<String, NavigationEndpointNode>,
    ) {
        match val {
            Value::Object(map) => {
                if let Some(actions) = map.get("browseFeedActionsRenderer") {
                    if let Some(contents) = actions.get("contents").and_then(Value::as_array) {
                        for content in contents {
                            if search_endpoint.is_none() {
                                if let Some(ep) = content
                                    .pointer("/searchBoxRenderer/endpoint")
                                    .and_then(NavigationEndpointNode::from_value)
                                {
                                    *search_endpoint = Some(ep);
                                }
                            }
                            if let Some(btn) = content.get("buttonRenderer") {
                                let icon_type = btn.pointer("/icon/iconType").and_then(Value::as_str);
                                let confirm_ep = btn
                                    .pointer("/navigationEndpoint/confirmDialogEndpoint/content/confirmDialogRenderer/confirmButton/buttonRenderer/command")
                                    .or_else(|| btn.pointer("/navigationEndpoint/confirmDialogEndpoint/content/confirmDialogRenderer/confirmButton/buttonRenderer/serviceEndpoint"))
                                    .or_else(|| btn.pointer("/serviceEndpoint/confirmDialogEndpoint/content/confirmDialogRenderer/confirmButton/buttonRenderer/command"))
                                    .and_then(NavigationEndpointNode::from_value);
                                match (icon_type, confirm_ep) {
                                    (Some("DELETE"), Some(ep)) if clear_endpoint.is_none() => {
                                        *clear_endpoint = Some(ep);
                                    }
                                    (Some("PAUSE_OUTLINED"), Some(ep))
                                        if pause_endpoint.is_none() =>
                                    {
                                        *pause_endpoint = Some(ep);
                                    }
                                    (Some("PLAY_OUTLINED"), Some(ep))
                                        if resume_endpoint.is_none() =>
                                    {
                                        *resume_endpoint = Some(ep);
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }

                if let Some(video) = map.get("videoRenderer") {
                    if let Some(video_id) = video.get("videoId").and_then(Value::as_str) {
                        if let Some(items) = video
                            .pointer("/menu/menuRenderer/items")
                            .and_then(Value::as_array)
                        {
                            for item in items {
                                let is_delete = item
                                    .pointer("/menuServiceItemRenderer/icon/iconType")
                                    .and_then(Value::as_str)
                                    == Some("DELETE");
                                if is_delete {
                                    if let Some(ep) = item
                                        .pointer("/menuServiceItemRenderer/serviceEndpoint")
                                        .and_then(NavigationEndpointNode::from_value)
                                    {
                                        remove_endpoints.entry(video_id.to_string()).or_insert(ep);
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(lockup) = map.get("lockupViewModel") {
                    if let Some(video_id) = lockup.get("contentId").and_then(Value::as_str) {
                        if let Some(list_items) = lockup
                            .pointer("/metadata/lockupMetadataViewModel/menuButton/buttonViewModel/onTap/innertubeCommand/showSheetCommand/panelLoadingStrategy/inlineContent/sheetViewModel/content/listViewModel/listItems")
                            .and_then(Value::as_array)
                        {
                            for item in list_items {
                                let image_name = item
                                    .pointer("/listItemViewModel/leadingImage/sources/0/clientResource/imageName")
                                    .and_then(Value::as_str);
                                if image_name == Some("DELETE") {
                                    let on_tap = item.pointer(
                                        "/listItemViewModel/rendererContext/commandContext/onTap/innertubeCommand",
                                    );
                                    let ep_val = on_tap.and_then(|cmd| {
                                        if cmd.get("feedbackEndpoint").is_some() {
                                            Some(cmd)
                                        } else {
                                            cmd.pointer(
                                                "/confirmDialogEndpoint/content/confirmDialogRenderer/confirmButton/buttonRenderer/command",
                                            )
                                            .or_else(|| {
                                                cmd.pointer(
                                                    "/confirmDialogEndpoint/content/confirmDialogRenderer/confirmButton/buttonRenderer/serviceEndpoint",
                                                )
                                            })
                                        }
                                    });
                                    if let Some(ep) =
                                        ep_val.and_then(NavigationEndpointNode::from_value)
                                    {
                                        remove_endpoints.entry(video_id.to_string()).or_insert(ep);
                                    }
                                }
                            }
                        }
                    }
                }

                for v in map.values() {
                    walk_history_controls(
                        v,
                        search_endpoint,
                        clear_endpoint,
                        pause_endpoint,
                        resume_endpoint,
                        remove_endpoints,
                    );
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    walk_history_controls(
                        item,
                        search_endpoint,
                        clear_endpoint,
                        pause_endpoint,
                        resume_endpoint,
                        remove_endpoints,
                    );
                }
            }
            _ => {}
        }
    }

    walk_history_controls(
        raw,
        &mut search_endpoint,
        &mut clear_endpoint,
        &mut pause_endpoint,
        &mut resume_endpoint,
        &mut remove_endpoints,
    );

    let is_paused = resume_endpoint.is_some();

    HistoryFeed {
        videos,
        continuation_token,
        is_paused,
        search_endpoint,
        clear_endpoint,
        pause_endpoint,
        resume_endpoint,
        remove_endpoints,
    }
}

/// Fetch authenticated user watch history (`FEhistory`).
pub async fn get_history(session: &Session, continuation_token: Option<&str>) -> Result<HistoryFeed> {
    let payload = if let Some(token) = continuation_token {
        json!({
            "continuation": token,
        })
    } else {
        json!({
            "browseId": "FEhistory",
        })
    };

    let resp = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await.map_err(InnertubeError::Network)?;

    Ok(parse_history_feed(&raw))
}

/// Submit a watch history feedback endpoint (pause, resume, clear, remove).
pub async fn submit_history_action(
    session: &Session,
    endpoint: Option<&NavigationEndpointNode>,
    missing_msg: &str,
) -> Result<bool> {
    session.ensure_authenticated()?;
    let ep = endpoint.ok_or_else(|| InnertubeError::Other(missing_msg.to_string()))?;
    let api_path = ep.api_path.as_deref().unwrap_or("/feedback");
    let body = if api_path == "/feedback" && ep.payload.get("feedbackTokens").is_none() {
        if let Some(tok) = ep.payload.get("feedbackToken").and_then(Value::as_str) {
            json!({ "feedbackTokens": [tok] })
        } else {
            ep.payload.clone()
        }
    } else {
        ep.payload.clone()
    };
    let resp = session.post_innertube(api_path, body).await?;
    let raw: Value = resp.json().await.map_err(InnertubeError::Network)?;
    Ok(raw
        .pointer("/feedbackResponses/0/isProcessed")
        .and_then(Value::as_bool)
        .unwrap_or(false))
}

/// Search watch history using an already-parsed feed's search box endpoint.
pub async fn search_history_with_feed(
    session: &Session,
    feed: &HistoryFeed,
    query: &str,
) -> Result<HistoryFeed> {
    let endpoint = feed.search_endpoint.as_ref().ok_or_else(|| {
        InnertubeError::Other("Search box not found in watch history feed actions".to_string())
    })?;
    let api_path = endpoint.api_path.as_deref().unwrap_or("/browse");
    let mut payload = endpoint.payload.clone();
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("query".to_string(), json!(query));
    }
    let resp = session.post_innertube(api_path, payload).await?;
    let raw: Value = resp.json().await.map_err(InnertubeError::Network)?;
    Ok(parse_history_feed(&raw))
}

/// Search authenticated watch history (`FEhistory`).
pub async fn search_history(session: &Session, query: &str) -> Result<HistoryFeed> {
    let feed = get_history(session, None).await?;
    search_history_with_feed(session, &feed, query).await
}

/// Pause authenticated watch history recording.
pub async fn pause_watch_history(session: &Session) -> Result<bool> {
    session.ensure_authenticated()?;
    let feed = get_history(session, None).await?;
    feed.pause_watch_history(session).await
}

/// Resume authenticated watch history recording.
pub async fn resume_watch_history(session: &Session) -> Result<bool> {
    session.ensure_authenticated()?;
    let feed = get_history(session, None).await?;
    feed.resume_watch_history(session).await
}

/// Clear the entire authenticated watch history.
pub async fn clear_watch_history(session: &Session) -> Result<bool> {
    session.ensure_authenticated()?;
    let feed = get_history(session, None).await?;
    feed.clear_watch_history(session).await
}

/// Remove a video from watch history by scanning up to `pages_to_load` pages.
pub async fn remove_history_video_from_feed(
    session: &Session,
    initial_feed: &HistoryFeed,
    video_id: &str,
    pages_to_load: usize,
) -> Result<bool> {
    session.ensure_authenticated()?;
    let max_pages = pages_to_load.max(1);
    let mut current_remove = initial_feed.remove_endpoints.get(video_id).cloned();
    let mut continuation = initial_feed.continuation_token.clone();

    for page_idx in 0..max_pages {
        if let Some(ep) = current_remove {
            return submit_history_action(
                session,
                Some(&ep),
                "Watch history remove endpoint not found",
            )
            .await;
        }
        if page_idx + 1 >= max_pages {
            break;
        }
        let Some(token) = continuation else {
            break;
        };
        let next = get_history(session, Some(&token)).await?;
        current_remove = next.remove_endpoints.get(video_id).cloned();
        continuation = next.continuation_token;
    }

    Err(InnertubeError::NotFound(format!(
        "Video not found in watch history (ID: {video_id})"
    )))
}

/// Remove a video from authenticated watch history starting from the first page.
pub async fn remove_history_video(
    session: &Session,
    video_id: &str,
    pages_to_load: usize,
) -> Result<bool> {
    session.ensure_authenticated()?;
    let feed = get_history(session, None).await?;
    remove_history_video_from_feed(session, &feed, video_id, pages_to_load).await
}

/// Fetch authenticated user library (`FElibrary`).
///
/// Videos are grouped by their shelf (legacy `Library` sections keyed by
/// shelf icon type) instead of positional splits.
pub async fn get_library(session: &Session) -> Result<LibraryFeed> {
    let payload = json!({
        "browseId": "FElibrary",
    });

    let resp = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await.map_err(InnertubeError::Network)?;

    let sections = parse_library_sections(&raw);

    let by_icon = |needle: &str| -> Vec<VideoNode> {
        sections
            .iter()
            .find(|s| {
                s.icon_type
                    .as_deref()
                    .is_some_and(|i| i.contains(needle))
                    || s.title.contains(needle)
            })
            .map(|s| s.videos.clone())
            .unwrap_or_default()
    };

    Ok(LibraryFeed {
        history_videos: by_icon("HISTORY"),
        watch_later_videos: by_icon("WATCH_LATER"),
        liked_videos: by_icon("LIKE"),
        playlists_count: Parser::parse_tree(&raw).find_playlists().len(),
        sections,
    })
}

/// Parse library shelves preserving grouping (legacy `Library.sections`).
fn parse_library_sections(raw: &Value) -> Vec<crate::models::account::LibrarySection> {
    let mut sections = Vec::new();

    fn walk(v: &Value, out: &mut Vec<crate::models::account::LibrarySection>) {
        // Modern library layout: richSectionRenderer.content.richShelfRenderer
        // (history / watch later / liked videos / playlists).
        if let Some(shelf) = v.get("richShelfRenderer") {
            let title = TextNode::from_value(shelf.get("title").unwrap_or(&Value::Null))
                .map(|t| t.text)
                .unwrap_or_default();
            let icon_type = shelf
                .pointer("/icon/iconType")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let items = shelf
                .get("contents")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            let videos = shelf_videos(&items);
            out.push(crate::models::account::LibrarySection {
                title,
                icon_type,
                videos,
            });
            return;
        }

        if let Some(shelf) = v.get("shelfRenderer") {
            let title = TextNode::from_value(shelf.get("title").unwrap_or(&Value::Null))
                .map(|t| t.text)
                .unwrap_or_default();
            let icon_type = shelf
                .pointer("/icon/iconType")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let items = shelf
                .pointer("/content/horizontalListRenderer/items")
                .or_else(|| shelf.pointer("/content/verticalListRenderer/items"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            let videos = shelf_videos(&items);
            out.push(crate::models::account::LibrarySection {
                title,
                icon_type,
                videos,
            });
            return;
        }
        match v {
            Value::Object(map) => map.values().for_each(|x| walk(x, out)),
            Value::Array(items) => items.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }

    walk(raw, &mut sections);
    sections
}

/// Parse video items from a library shelf, skipping playlist lockups.
fn shelf_videos(items: &[Value]) -> Vec<VideoNode> {
    let mut videos = Vec::new();
    for item in items {
        let content = item.pointer("/richItemRenderer/content").unwrap_or(item);
        if let Some(lockup) = content.get("lockupViewModel") {
            let is_video = lockup
                .get("contentType")
                .and_then(Value::as_str)
                .map(|kind| kind.contains("VIDEO"))
                .unwrap_or(true);
            if !is_video {
                continue;
            }
        }
        if let Some(video) = VideoNode::from_value(item) {
            videos.push(video);
        }
    }
    videos
}

/// Fetch account notifications (`POST /notification/get_notification_menu`).
pub async fn get_notifications(session: &Session) -> Result<AccountNotificationsResponse> {
    let payload = json!({
        "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX"
    });

    let resp = session.post_innertube("/notification/get_notification_menu", payload).await?;
    let raw: Value = resp.json().await.map_err(InnertubeError::Network)?;

    let mut notifications = Vec::new();

    if let Some(items) = raw.pointer("/actions/0/openPopupAction/popup/multiPageMenuRenderer/sections/0/multiPageMenuNotificationSectionRenderer/items").and_then(|i| i.as_array()) {
        for item in items {
            if let Some(nr) = item.get("notificationRenderer") {
                let id = nr.get("notificationId").and_then(Value::as_str).unwrap_or("").to_string();
                let title = TextNode::from_value(nr.get("shortMessage").unwrap_or(&Value::Null))
                    .map(|t| t.text)
                    .unwrap_or_default();
                let sent_time = TextNode::from_value(nr.get("sentTimeText").unwrap_or(&Value::Null))
                    .map(|t| t.text);
                let thumbnail = ThumbnailListNode::from_value(nr.get("thumbnail").unwrap_or(nr)).best_url().map(|u| u.to_string());
                let video_id = nr.pointer("/navigationEndpoint/watchEndpoint/videoId")
                    .or_else(|| nr.pointer("/navigationEndpoint/commandExecutorCommand/commands/0/watchEndpoint/videoId"))
                    .and_then(Value::as_str)
                    .map(|s| s.to_string());
                let is_read = nr.get("read").and_then(Value::as_bool).unwrap_or(false);

                if !title.is_empty() {
                    notifications.push(AccountNotification {
                        id,
                        title,
                        sent_time,
                        thumbnail,
                        video_id,
                        is_read,
                    });
                }
            }
        }
    }

    let continuation_token = raw
        .pointer("/actions/0/openPopupAction/popup/multiPageMenuRenderer/sections/0/multiPageMenuNotificationSectionRenderer/items")
        .and_then(|items| Parser::parse_tree(items).find_continuation_token());

    Ok(AccountNotificationsResponse {
        notifications,
        continuation_token,
    })
}

/// Fetch the number shown by YouTube's unread-notifications indicator.
pub async fn get_unseen_notifications_count(session: &Session) -> Result<u64> {
    let response = session
        .post_innertube("/notification/get_unseen_count", json!({}))
        .await?;
    let raw: Value = response.json().await.map_err(InnertubeError::Network)?;
    Ok(parse_unseen_notifications_count(&raw))
}

/// Parse both response layouts accepted by the legacy implementation.
pub fn parse_unseen_notifications_count(raw: &Value) -> u64 {
    raw.get("unseenCount")
        .or_else(|| raw.pointer("/actions/0/updateNotificationsUnseenCountAction/unseenCount"))
        .and_then(value_as_u64)
        .unwrap_or(0)
}

fn value_as_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|count| count.parse().ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_top_level_unseen_count() {
        assert_eq!(parse_unseen_notifications_count(&json!({ "unseenCount": 4 })), 4);
    }

    #[test]
    fn parses_action_unseen_count_and_defaults_to_zero() {
        let action_response = json!({
            "actions": [{
                "updateNotificationsUnseenCountAction": { "unseenCount": "7" }
            }]
        });

        assert_eq!(parse_unseen_notifications_count(&action_response), 7);
        assert_eq!(parse_unseen_notifications_count(&json!({})), 0);
    }

    #[test]
    fn parses_modern_rich_shelf_videos_with_progress() {
        let raw = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "richGridRenderer": {
                                    "contents": [{
                                        "richSectionRenderer": {
                                            "content": {
                                                "richShelfRenderer": {
                                                    "title": { "runs": [{ "text": "History" }] },
                                                    "contents": [
                                                        {
                                                            "richItemRenderer": {
                                                                "content": {
                                                                    "lockupViewModel": {
                                                                        "contentId": "vid123",
                                                                        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                                                                        "metadata": {
                                                                            "lockupMetadataViewModel": {
                                                                                "title": { "content": "Watched video" }
                                                                            }
                                                                        },
                                                                        "contentImage": {
                                                                            "thumbnailViewModel": {
                                                                                "overlays": [{
                                                                                    "thumbnailBottomOverlayViewModel": {
                                                                                        "progressBar": {
                                                                                            "thumbnailOverlayProgressBarViewModel": {
                                                                                                "startPercent": 55
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }]
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        },
                                                        {
                                                            "richItemRenderer": {
                                                                "content": {
                                                                    "lockupViewModel": {
                                                                        "contentId": "PL123",
                                                                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                                                                        "metadata": {
                                                                            "lockupMetadataViewModel": {
                                                                                "title": { "content": "Playlist card" }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let sections = parse_library_sections(&raw);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].title, "History");
        assert_eq!(sections[0].videos.len(), 1, "playlist lockups must be skipped");
        assert_eq!(sections[0].videos[0].id, "vid123");
        assert_eq!(sections[0].videos[0].progress_percent, Some(55));
    }

    #[test]
    fn keeps_empty_modern_shelf_like_legacy() {
        let raw = json!({
            "contents": {
                "richGridRenderer": {
                    "contents": [{
                        "richSectionRenderer": {
                            "content": {
                                "richShelfRenderer": {
                                    "title": { "runs": [{ "text": "Playlists" }] },
                                    "contents": [{
                                        "richItemRenderer": {
                                            "content": {
                                                "lockupViewModel": {
                                                    "contentId": "PL123",
                                                    "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                                                    "metadata": {
                                                        "lockupMetadataViewModel": {
                                                            "title": { "content": "Playlist card" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let sections = parse_library_sections(&raw);
        assert_eq!(sections.len(), 1, "empty shelves are retained for parity with legacy");
        assert_eq!(sections[0].title, "Playlists");
        assert!(sections[0].videos.is_empty(), "playlist lockups are skipped");
    }

    #[test]
    fn parses_history_controls_search_box_and_remove_endpoints() {
        let raw = json!({
            "header": {
                "browseFeedActionsRenderer": {
                    "contents": [
                        {
                            "searchBoxRenderer": {
                                "endpoint": {
                                    "browseEndpoint": { "browseId": "FEhistory" },
                                    "commandMetadata": { "webCommandMetadata": { "apiUrl": "/youtubei/v1/browse" } }
                                }
                            }
                        },
                        {
                            "buttonRenderer": {
                                "icon": { "iconType": "DELETE" },
                                "navigationEndpoint": {
                                    "confirmDialogEndpoint": {
                                        "content": {
                                            "confirmDialogRenderer": {
                                                "confirmButton": {
                                                    "buttonRenderer": {
                                                        "command": {
                                                            "feedbackEndpoint": { "feedbackToken": "clear_tok" },
                                                            "commandMetadata": { "webCommandMetadata": { "apiUrl": "/youtubei/v1/feedback" } }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        {
                            "buttonRenderer": {
                                "icon": { "iconType": "PLAY_OUTLINED" },
                                "navigationEndpoint": {
                                    "confirmDialogEndpoint": {
                                        "content": {
                                            "confirmDialogRenderer": {
                                                "confirmButton": {
                                                    "buttonRenderer": {
                                                        "command": {
                                                            "feedbackEndpoint": { "feedbackToken": "resume_tok" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            },
            "contents": {
                "itemSectionRenderer": {
                    "contents": [
                        {
                            "videoRenderer": {
                                "videoId": "vid_legacy",
                                "title": { "simpleText": "Legacy Video" },
                                "menu": {
                                    "menuRenderer": {
                                        "items": [{
                                            "menuServiceItemRenderer": {
                                                "icon": { "iconType": "DELETE" },
                                                "serviceEndpoint": {
                                                    "feedbackEndpoint": { "feedbackToken": "rm_legacy" }
                                                }
                                            }
                                        }]
                                    }
                                }
                            }
                        },
                        {
                            "lockupViewModel": {
                                "contentId": "vid_modern",
                                "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                                "metadata": {
                                    "lockupMetadataViewModel": {
                                        "title": { "content": "Modern Lockup Video" },
                                        "menuButton": {
                                            "buttonViewModel": {
                                                "onTap": {
                                                    "innertubeCommand": {
                                                        "showSheetCommand": {
                                                            "panelLoadingStrategy": {
                                                                "inlineContent": {
                                                                    "sheetViewModel": {
                                                                        "content": {
                                                                            "listViewModel": {
                                                                                "listItems": [{
                                                                                    "listItemViewModel": {
                                                                                        "leadingImage": {
                                                                                            "sources": [{ "clientResource": { "imageName": "DELETE" } }]
                                                                                        },
                                                                                        "rendererContext": {
                                                                                            "commandContext": {
                                                                                                "onTap": {
                                                                                                    "innertubeCommand": {
                                                                                                        "feedbackEndpoint": { "feedbackToken": "rm_modern" }
                                                                                                    }
                                                                                                }
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }]
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });

        let feed = parse_history_feed(&raw);
        assert!(feed.is_watch_history_paused());
        assert!(feed.search_endpoint.is_some());
        assert_eq!(
            feed.clear_endpoint.as_ref().and_then(|e| e.payload.get("feedbackToken")).and_then(Value::as_str),
            Some("clear_tok")
        );
        assert_eq!(
            feed.resume_endpoint.as_ref().and_then(|e| e.payload.get("feedbackToken")).and_then(Value::as_str),
            Some("resume_tok")
        );
        assert_eq!(
            feed.remove_endpoints.get("vid_legacy").and_then(|e| e.payload.get("feedbackToken")).and_then(Value::as_str),
            Some("rm_legacy")
        );
        assert_eq!(
            feed.remove_endpoints.get("vid_modern").and_then(|e| e.payload.get("feedbackToken")).and_then(Value::as_str),
            Some("rm_modern")
        );
    }
}
