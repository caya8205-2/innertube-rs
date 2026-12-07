use serde_json::json;
use serde_json::Value;

use crate::core::session::Session;
use crate::error::Result;
use crate::models::channel::{
    ChannelAbout, ChannelShortItem, ChannelShortsResponse, ChannelShowItem, ChannelShowsResponse,
    ChannelVideoItem, ChannelVideosResponse,
};
use crate::parser::nodes::channel::ChannelHeaderNode;
use crate::parser::{NodeListExt, Parser};

/// Follow a `navigateAction` redirect on a browse response (legacy
/// `Innertube.getChannel` / `Actions.execute` redirect handling).
async fn follow_channel_redirect(session: &Session, raw: Value) -> Result<Value> {
    crate::core::actions::follow_navigate_redirect(session, raw).await
}

/// Fetch channel profile and about details.
pub async fn get_channel_about(session: &Session, channel_id: &str) -> Result<ChannelAbout> {
    let payload = json!({
        "browseId": channel_id,
    });

    let resp: reqwest::Response = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await?;
    let raw = follow_channel_redirect(session, raw).await?;

    parse_channel_about_response(channel_id, &raw)
}

/// Fetch channel videos (Videos tab) with pagination support.
pub async fn get_channel_videos(
    session: &Session,
    channel_id: &str,
    continuation_token: Option<&str>,
) -> Result<ChannelVideosResponse> {
    let payload = if let Some(token) = continuation_token {
        json!({
            "continuation": token,
        })
    } else {
        json!({
            "browseId": channel_id,
            "params": "EgZ2aWRlb3PyBgQKAjoA", // Videos tab
        })
    };

    let resp: reqwest::Response = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await?;
    let raw = if continuation_token.is_none() {
        follow_channel_redirect(session, raw).await?
    } else {
        raw
    };

    parse_channel_videos_response(channel_id, &raw)
}

/// Fetch channel shorts (Shorts tab) with pagination support.
pub async fn get_channel_shorts(
    session: &Session,
    channel_id: &str,
    continuation_token: Option<&str>,
) -> Result<ChannelShortsResponse> {
    let payload = if let Some(token) = continuation_token {
        json!({
            "continuation": token,
        })
    } else {
        json!({
            "browseId": channel_id,
            "params": "EgZzaG9ydHPyBgUKA5oBAA==", // Shorts tab
        })
    };

    let resp: reqwest::Response = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await?;
    let raw = if continuation_token.is_none() {
        follow_channel_redirect(session, raw).await?
    } else {
        raw
    };

    parse_channel_shorts_response(channel_id, &raw)
}

/// Parse channel about / header response using modular AST node.
pub fn parse_channel_about_response(channel_id: &str, raw: &Value) -> Result<ChannelAbout> {
    let header_node = ChannelHeaderNode::from_value(raw);

    let mut about = ChannelAbout {
        channel_id: channel_id.to_string(),
        title: header_node.as_ref().map(|h| h.title.clone()).unwrap_or_else(|| "Unknown Channel".to_string()),
        subscriber_count: header_node.as_ref().and_then(|h| h.subscriber_count.clone()),
        custom_url: header_node.as_ref().and_then(|h| h.handle.clone()),
        description: header_node.as_ref().and_then(|h| h.description.clone()),
        avatar: header_node.as_ref().and_then(|h| h.avatar.best_url()).map(|s| s.to_string()),
        banner: header_node.as_ref().and_then(|h| h.banner.best_url()).map(|s| s.to_string()),
        ..Default::default()
    };

    // Microformat / metadata fallback
    if let Some(micro) = raw.pointer("/microformat/microformatDataRenderer") {
        if about.title.is_empty() || about.title == "Unknown Channel" {
            if let Some(t) = micro.get("title").and_then(|t| t.as_str()) {
                about.title = t.to_string();
            }
        }
        if about.description.is_none() {
            about.description = micro.get("description").and_then(|d| d.as_str()).map(|s| s.to_string());
        }
    }

    Ok(about)
}

/// Parse channel videos response into `ChannelVideosResponse` using modular AST nodes.
pub fn parse_channel_videos_response(channel_id: &str, raw: &Value) -> Result<ChannelVideosResponse> {
    let parsed_tree = Parser::parse_tree(raw);
    let mut resp = ChannelVideosResponse {
        channel_id: channel_id.to_string(),
        ..Default::default()
    };

    for v in parsed_tree.find_videos() {
        resp.videos.push(ChannelVideoItem {
            video_id: v.id.clone(),
            title: v.title.clone(),
            published_time: v.published_time.clone(),
            duration: v.duration.clone(),
            views: v.view_count.clone(),
            thumbnail: v.thumbnails.best_url().map(|s| s.to_string()),
            progress_percent: v.progress_percent,
        });
    }

    resp.continuation_token = parsed_tree.find_continuation_token();
    Ok(resp)
}

/// Parse channel shorts response into `ChannelShortsResponse` using modular AST nodes.
pub fn parse_channel_shorts_response(channel_id: &str, raw: &Value) -> Result<ChannelShortsResponse> {
    let parsed_tree = Parser::parse_tree(raw);
    let mut resp = ChannelShortsResponse {
        channel_id: channel_id.to_string(),
        ..Default::default()
    };

    for node in &parsed_tree {
        match node {
            crate::parser::YTNode::Short(s) => {
                resp.shorts.push(ChannelShortItem {
                    video_id: s.id.clone(),
                    title: s.title.clone(),
                    views: s.view_count.clone(),
                    thumbnail: s.thumbnails.best_url().map(|u| u.to_string()),
                });
            }
            crate::parser::YTNode::ShortsLockupView(slv) => {
                let id = slv.on_tap_endpoint
                    .as_ref()
                    .and_then(|v| {
                        v.pointer("/reelWatchEndpoint/videoId")
                            .or_else(|| v.pointer("/innertubeCommand/reelWatchEndpoint/videoId"))
                            .and_then(|i| i.as_str())
                    })
                    .map(String::from)
                    .or_else(|| slv.entity_id.clone())
                    .unwrap_or_default();
                let title = slv.overlay_primary_text.as_ref().map(|t| t.text.clone()).unwrap_or_default();
                let views = slv.overlay_secondary_text.as_ref().map(|t| t.text.clone());
                resp.shorts.push(ChannelShortItem {
                    video_id: id,
                    title,
                    views,
                    thumbnail: slv.thumbnail.best_url().map(|u| u.to_string()),
                });
            }
            _ => {}
        }
    }

    resp.continuation_token = parsed_tree.find_continuation_token();
    Ok(resp)
}

/// Fetch channel community posts (Community tab) with pagination support.
pub async fn get_channel_community(
    session: &Session,
    channel_id: &str,
    continuation_token: Option<&str>,
) -> Result<crate::models::post::CommunityPostsResponse> {
    let payload = if let Some(token) = continuation_token {
        json!({
            "continuation": token,
        })
    } else {
        json!({
            "browseId": channel_id,
            "params": "Egljb21tdW5pdHkyBgQKAjoA", // Community tab
        })
    };

    let resp: reqwest::Response = session.post_innertube("/browse", payload).await?;
    let raw: Value = resp.json().await?;
    let raw = if continuation_token.is_none() {
        follow_channel_redirect(session, raw).await?
    } else {
        raw
    };

    parse_channel_community_response(&raw)
}

/// Find the Shows tab endpoint params in a channel browse response.
fn find_shows_tab_params(raw: &Value) -> (bool, Option<String>) {
    let Some(tabs) = raw
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return (false, None);
    };

    for tab in tabs {
        let Some(tr) = tab.get("tabRenderer") else {
            continue;
        };
        let url = tr
            .pointer("/endpoint/commandMetadata/webCommandMetadata/url")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if url.ends_with("/shows") {
            let selected = tr.get("selected").and_then(Value::as_bool).unwrap_or(false);
            let params = tr
                .pointer("/endpoint/browseEndpoint/params")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            return (selected, params);
        }
    }
    (false, None)
}

/// Fetch channel shows (Shows tab) with pagination support (`Channel.getShows`).
pub async fn get_channel_shows(
    session: &Session,
    channel_id: &str,
    continuation_token: Option<&str>,
) -> Result<ChannelShowsResponse> {
    if let Some(token) = continuation_token {
        let resp = session
            .post_innertube("/browse", json!({ "continuation": token }))
            .await?;
        let raw: Value = resp.json().await?;
        return parse_channel_shows_response(channel_id, &raw);
    }

    let initial_resp = session
        .post_innertube("/browse", json!({ "browseId": channel_id }))
        .await?;
    let initial_raw: Value = initial_resp.json().await?;
    let initial_raw = follow_channel_redirect(session, initial_raw).await?;

    let (selected, tab_params) = find_shows_tab_params(&initial_raw);
    if selected {
        return parse_channel_shows_response(channel_id, &initial_raw);
    }

    let params = tab_params.as_deref().unwrap_or("EgVzaG93cw==");
    let resp = session
        .post_innertube(
            "/browse",
            json!({
                "browseId": channel_id,
                "params": params,
            }),
        )
        .await?;
    let raw: Value = resp.json().await?;
    parse_channel_shows_response(channel_id, &raw)
}

/// Parse channel shows response into [`ChannelShowsResponse`].
pub fn parse_channel_shows_response(
    channel_id: &str,
    raw: &Value,
) -> Result<ChannelShowsResponse> {
    let parsed_tree = Parser::parse_tree(raw);
    let mut resp = ChannelShowsResponse {
        channel_id: channel_id.to_string(),
        ..Default::default()
    };

    for node in &parsed_tree {
        match node {
            crate::parser::YTNode::GridShow(show) => {
                let id = show
                    .endpoint
                    .as_ref()
                    .and_then(|ep| ep.pointer("/browseEndpoint/browseId").and_then(Value::as_str))
                    .unwrap_or_default()
                    .to_string();
                let thumbnail = show.thumbnail_renderer.as_ref().and_then(|tr| {
                    crate::parser::nodes::misc::thumbnail::ThumbnailListNode::from_value(
                        tr.pointer("/showCustomThumbnailRenderer/thumbnail")
                            .unwrap_or(tr),
                    )
                    .best_url()
                    .map(ToString::to_string)
                });
                resp.shows.push(ChannelShowItem {
                    id,
                    title: show.title.clone().unwrap_or_else(|| "Untitled Show".to_string()),
                    episode_count: None,
                    thumbnail,
                });
            }
            crate::parser::YTNode::GridPlaylist(pl) => {
                resp.shows.push(ChannelShowItem {
                    id: pl.id.clone().unwrap_or_default(),
                    title: pl.title.clone().unwrap_or_else(|| "Untitled Show".to_string()),
                    episode_count: pl.video_count_short.clone().or_else(|| pl.video_count.clone()),
                    thumbnail: pl.thumbnails.as_ref().and_then(|t| t.best_url()).map(ToString::to_string),
                });
            }
            crate::parser::YTNode::Playlist(pl) => {
                resp.shows.push(ChannelShowItem {
                    id: pl.id.clone(),
                    title: pl.title.clone(),
                    episode_count: pl.video_count.map(|c| c.to_string()),
                    thumbnail: pl.thumbnails.best_url().map(ToString::to_string),
                });
            }
            crate::parser::YTNode::LockupView(lv)
                if lv.content_type.as_deref() == Some("SHOW")
                    || lv.content_type.as_deref() == Some("PLAYLIST") =>
            {
                let id = lv.content_id.clone().unwrap_or_default();
                let title = lv
                    .metadata
                    .as_ref()
                    .and_then(|m| {
                        m.pointer("/lockupMetadataViewModel/title/content")
                            .or_else(|| m.pointer("/title/content"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or("Untitled Show")
                    .to_string();
                let thumbnail = lv
                    .content_image
                    .as_ref()
                    .and_then(|ci| {
                        ci.pointer("/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/image/sources/0/url")
                            .or_else(|| ci.pointer("/thumbnailViewModel/image/sources/0/url"))
                            .and_then(Value::as_str)
                    })
                    .map(ToString::to_string);
                resp.shows.push(ChannelShowItem {
                    id,
                    title,
                    episode_count: None,
                    thumbnail,
                });
            }
            _ => {}
        }
    }

    resp.continuation_token = parsed_tree.find_continuation_token();
    Ok(resp)
}

/// Parse channel community posts response into `CommunityPostsResponse` using modular AST nodes.
pub fn parse_channel_community_response(raw: &Value) -> Result<crate::models::post::CommunityPostsResponse> {
    let parsed_tree = Parser::parse_tree(raw);
    let mut resp = crate::models::post::CommunityPostsResponse::default();

    for p in parsed_tree.find_posts() {
        resp.posts.push(p.post.clone());
    }

    resp.continuation_token = parsed_tree.find_continuation_token();
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_channel_about_fixture() {
        let fixture = json!({
            "header": {
                "c4TabbedHeaderRenderer": {
                    "title": "YOASOBI",
                    "subscriberCountText": { "simpleText": "6.5M subscribers" },
                    "avatar": { "thumbnails": [{ "url": "https://avatar.jpg" }] },
                    "banner": { "thumbnails": [{ "url": "https://banner.jpg" }] }
                }
            },
            "microformat": {
                "microformatDataRenderer": {
                    "description": "Official YOASOBI Channel."
                }
            }
        });

        let about = parse_channel_about_response("UCbqY3RHKkPS8dJCrfAfSk6Q", &fixture).unwrap();
        assert_eq!(about.title, "YOASOBI");
        assert_eq!(about.subscriber_count.as_deref(), Some("6.5M subscribers"));
        assert_eq!(about.description.as_deref(), Some("Official YOASOBI Channel."));
        assert_eq!(about.avatar.as_deref(), Some("https://avatar.jpg"));
        assert_eq!(about.banner.as_deref(), Some("https://banner.jpg"));
    }

    #[test]
    fn test_parse_channel_shows_fixture() {
        let fixture = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "selected": true,
                            "endpoint": {
                                "commandMetadata": { "webCommandMetadata": { "url": "/@creator/shows" } },
                                "browseEndpoint": { "params": "EgVzaG93cw==" }
                            },
                            "content": {
                                "richGridRenderer": {
                                    "contents": [
                                        {
                                            "gridShowRenderer": {
                                                "showId": "show_1",
                                                "title": { "simpleText": "Season 1" },
                                                "thumbnailRenderer": {
                                                    "showCustomThumbnailRenderer": {
                                                        "thumbnail": { "thumbnails": [{ "url": "https://show1.jpg" }] }
                                                    }
                                                }
                                            }
                                        },
                                        {
                                            "lockupViewModel": {
                                                "contentId": "show_2",
                                                "contentType": "LOCKUP_CONTENT_TYPE_SHOW",
                                                "metadata": {
                                                    "lockupMetadataViewModel": {
                                                        "title": { "content": "Season 2" }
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
        });

        let (selected, params) = find_shows_tab_params(&fixture);
        assert!(selected);
        assert_eq!(params.as_deref(), Some("EgVzaG93cw=="));

        let shows = parse_channel_shows_response("UC_test", &fixture).unwrap();
        assert_eq!(shows.shows.len(), 2);
        assert_eq!(shows.shows[0].title, "Season 1");
        assert_eq!(shows.shows[1].id, "show_2");
        assert_eq!(shows.shows[1].title, "Season 2");
    }
}
