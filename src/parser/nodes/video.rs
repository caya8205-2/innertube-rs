use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::parser::nodes::misc::author::AuthorNode;
use crate::parser::nodes::misc::navigation::NavigationEndpointNode;
use crate::parser::nodes::misc::text::TextNode;
use crate::parser::nodes::misc::thumbnail::ThumbnailListNode;

/// Represents a video item across search, browse, playlists, and recommendations.
/// (1:1 port consolidating `Video.ts`, `CompactVideo.ts`, `GridVideo.ts`, `LockupView.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VideoNode {
    pub id: String,
    pub title: String,
    pub description_snippet: Option<String>,
    pub author: Option<AuthorNode>,
    pub duration: Option<String>,
    pub duration_ms: Option<u64>,
    pub view_count: Option<String>,
    pub published_time: Option<String>,
    pub thumbnails: ThumbnailListNode,
    pub endpoint: Option<NavigationEndpointNode>,
    pub is_live: bool,
    pub is_upcoming: bool,
    pub badges: Vec<String>,
    /// Watch progress reported by YouTube as a percentage (`0`–`100`).
    ///
    /// Present on cards that show the red resume bar (home "continue
    /// watching", history, library, search, …). `None` when YouTube does not
    /// report progress for the item.
    #[serde(default)]
    pub progress_percent: Option<u32>,
}

impl VideoNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        if val.is_null() {
            return None;
        }

        // Unwrap container wrapper if present
        let target = val
            .get("videoRenderer")
            .or_else(|| val.get("compactVideoRenderer"))
            .or_else(|| val.get("gridVideoRenderer"))
            .or_else(|| val.get("lockupViewModel"))
            .or_else(|| val.pointer("/richItemRenderer/content/videoRenderer"))
            .or_else(|| val.pointer("/richItemRenderer/content/lockupViewModel"))
            .unwrap_or(val);

        // 1. Check lockupViewModel (modern ViewModel)
        if target.get("contentType").is_some()
            || target
                .pointer("/metadata/lockupMetadataViewModel")
                .is_some()
        {
            return parse_lockup_view_model(target);
        }

        // 2. Standard videoRenderer / compactVideoRenderer / gridVideoRenderer
        let id = target
            .get("videoId")
            .and_then(|v| v.as_str())
            .or_else(|| {
                target
                    .pointer("/navigationEndpoint/watchEndpoint/videoId")
                    .and_then(|v| v.as_str())
            })
            .map(|s| s.to_string())?;

        let title = TextNode::from_value(target.get("title").unwrap_or(&Value::Null))
            .map(|t| t.text)
            .unwrap_or_else(|| "Untitled".to_string());

        let description_snippet = target
            .get("descriptionSnippet")
            .or_else(|| target.get("detailedMetadataSnippets"))
            .and_then(TextNode::from_value)
            .map(|t| t.text);

        let author = target
            .get("ownerText")
            .or_else(|| target.get("shortBylineText"))
            .or_else(|| target.get("longBylineText"))
            .and_then(AuthorNode::from_value);

        let duration = target
            .pointer("/lengthText/simpleText")
            .or_else(|| target.pointer("/lengthText/runs/0/text"))
            .and_then(|d| d.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                // Check thumbnail overlays for duration
                target
                    .get("thumbnailOverlays")
                    .and_then(|o| o.as_array())
                    .and_then(|arr| {
                        arr.iter().find_map(|item| {
                            item.pointer("/thumbnailOverlayTimeStatusRenderer/text/simpleText")
                                .or_else(|| {
                                    item.pointer(
                                        "/thumbnailOverlayTimeStatusRenderer/text/runs/0/text",
                                    )
                                })
                                .and_then(|t| t.as_str())
                                .map(|s| s.to_string())
                        })
                    })
            });

        let duration_ms = target
            .get("lengthSeconds")
            .and_then(|s| s.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|sec| sec * 1000)
            .or_else(|| duration.as_deref().and_then(parse_duration_string_to_ms));

        let view_count = target
            .pointer("/viewCountText/simpleText")
            .or_else(|| target.pointer("/viewCountText/runs/0/text"))
            .or_else(|| target.pointer("/shortViewCountText/simpleText"))
            .or_else(|| target.pointer("/shortViewCountText/runs/0/text"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let published_time = target
            .pointer("/publishedTimeText/simpleText")
            .or_else(|| target.pointer("/publishedTimeText/runs/0/text"))
            .and_then(|p| p.as_str())
            .map(|s| s.to_string());

        let thumbnails = ThumbnailListNode::from_value(target.get("thumbnail").unwrap_or(target));
        let endpoint = target
            .get("navigationEndpoint")
            .and_then(NavigationEndpointNode::from_value);

        let mut badges = Vec::new();
        if let Some(badge_arr) = target.get("badges").and_then(|b| b.as_array()) {
            for b in badge_arr {
                if let Some(label) = b
                    .pointer("/metadataBadgeRenderer/label")
                    .and_then(|l| l.as_str())
                {
                    badges.push(label.to_string());
                }
            }
        }

        let is_upcoming = target.get("upcomingEventData").is_some()
            || badges
                .iter()
                .any(|b| b.eq_ignore_ascii_case("PREMIERE") || b.eq_ignore_ascii_case("UPCOMING"));

        let overlays_arr = target.get("thumbnailOverlays").and_then(|o| o.as_array());
        let time_status_style = overlays_arr.and_then(|arr| {
            arr.iter().find_map(|item| {
                item.pointer("/thumbnailOverlayTimeStatusRenderer/style")
                    .and_then(|s| s.as_str())
            })
        });
        let has_time_status_overlay = overlays_arr.is_some_and(|arr| {
            arr.iter()
                .any(|item| item.get("thumbnailOverlayTimeStatusRenderer").is_some())
        });

        let is_live = badges
            .iter()
            .any(|b| b.eq_ignore_ascii_case("LIVE") || b.eq_ignore_ascii_case("LIVE NOW"))
            || time_status_style == Some("LIVE")
            || (overlays_arr.is_some()
                && !has_time_status_overlay
                && duration.is_none()
                && !is_upcoming
                && target.pointer("/upcomingEventData").is_none());

        let progress_percent = extract_progress_percent(target);

        Some(Self {
            id,
            title,
            description_snippet,
            author,
            duration,
            duration_ms,
            view_count,
            published_time,
            thumbnails,
            endpoint,
            is_live,
            is_upcoming,
            badges,
            progress_percent,
        })
    }
}

fn parse_lockup_view_model(lvm: &Value) -> Option<VideoNode> {
    let id = lvm
        .pointer("/rendererContext/commandContext/onTap/innertubeCommand/watchEndpoint/videoId")
        .or_else(|| lvm.get("contentId"))
        .and_then(|v| v.as_str())?
        .to_string();

    let title = lvm
        .pointer("/metadata/lockupMetadataViewModel/title/content")
        .or_else(|| lvm.pointer("/title/content"))
        .and_then(|t| t.as_str())
        .unwrap_or("Untitled")
        .to_string();

    let meta_rows = lvm
        .pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows")
        .and_then(|r| r.as_array());

    let mut author: Option<AuthorNode> = None;
    let mut view_count = None;
    let mut published_time = None;

    if let Some(rows) = meta_rows {
        // Collect all parts from all rows
        let mut all_parts = Vec::new();
        for row in rows {
            if let Some(parts) = row.get("metadataParts").and_then(|p| p.as_array()) {
                for part in parts {
                    all_parts.push(part);
                }
            }
        }

        let is_view_part_fn = |part: &Value| -> bool {
            let content = part
                .pointer("/text/content")
                .or_else(|| part.pointer("/text/runs/0/text"))
                .or_else(|| part.get("text"))
                .and_then(|t| t.as_str());
            let a11y = part.get("accessibilityLabel").and_then(|a| a.as_str());

            part.pointer("/leadingIcon/name").and_then(|n| n.as_str())
                == Some("PLAY_ARROW_OUTLINED")
                || a11y
                    .map(|a| {
                        let l = a.to_lowercase();
                        l.contains("view") || l.contains("watching") || l.contains("กำลังดู") || l.contains("ครั้ง")
                    })
                    .unwrap_or(false)
                || content
                    .map(|c| {
                        let l = c.to_lowercase();
                        l.contains("view") || l.contains("watching") || l.contains("กำลังดู") || l.contains("ครั้ง")
                    })
                    .unwrap_or(false)
        };

        let is_time_part_fn = |part: &Value| -> bool {
            let content = part
                .pointer("/text/content")
                .or_else(|| part.pointer("/text/runs/0/text"))
                .or_else(|| part.get("text"))
                .and_then(|t| t.as_str());
            let a11y = part.get("accessibilityLabel").and_then(|a| a.as_str());

            a11y
                .map(|a| {
                    let lower = a.to_lowercase();
                    lower.contains("ago") || lower.contains("streamed") || lower.contains("ที่แล้ว") || lower.contains("ถ่ายทอดสดเมื่อ")
                })
                .unwrap_or(false)
                || content
                    .map(|c| {
                        let lower = c.to_lowercase();
                        lower.contains("ago") || lower.contains("streamed") || lower.contains("ที่แล้ว") || lower.contains("ถ่ายทอดสดเมื่อ")
                    })
                    .unwrap_or(false)
        };

        let part0_is_stats = all_parts.first().map(|p| is_view_part_fn(p) || is_time_part_fn(p)).unwrap_or(false);

        let parts_to_scan = if part0_is_stats {
            // No author part (e.g. channel page videos tab where part0 is view count)
            &all_parts[..]
        } else {
            // 1. Author: usually the first part
            if let Some(part0) = all_parts.first() {
                if let Some(txt_val) = part0.get("text") {
                    author = AuthorNode::from_value(txt_val);
                }
                if let Some(ref mut auth) = author {
                    if part0
                        .pointer("/icon/accessibilityLabel")
                        .and_then(|s| s.as_str())
                        == Some("Verified")
                        || part0.pointer("/icon/name").and_then(|s| s.as_str())
                            == Some("CHECK_CIRCLE_FILLED")
                    {
                        auth.is_verified = true;
                    }
                }
            }
            if all_parts.len() > 1 {
                &all_parts[1..]
            } else {
                &[]
            }
        };

        // 2. Iterate parts to detect views and published time
        for part in parts_to_scan {
            let content = part
                .pointer("/text/content")
                .or_else(|| part.pointer("/text/runs/0/text"))
                .or_else(|| part.get("text"))
                .and_then(|t| t.as_str());
            let a11y = part.get("accessibilityLabel").and_then(|a| a.as_str());

            let is_view_part = is_view_part_fn(part);

            if is_view_part && view_count.is_none() {
                if let Some(cnt) = content {
                    view_count = Some(cnt.to_string());
                } else if let Some(label) = a11y {
                    view_count = Some(label.to_string());
                }
                continue;
            }

            let is_time_part = a11y
                .map(|a| {
                    let lower = a.to_lowercase();
                    lower.contains("ago") || lower.contains("streamed")
                })
                .unwrap_or(false)
                || content
                    .map(|c| {
                        let lower = c.to_lowercase();
                        lower.contains("ago") || lower.contains("streamed")
                    })
                    .unwrap_or(false);

            if is_time_part && published_time.is_none() {
                if let Some(cnt) = content {
                    published_time = Some(cnt.to_string());
                } else if let Some(label) = a11y {
                    published_time = Some(label.to_string());
                }
                continue;
            }
        }

        // 3. Fallback for two-row layout (Row 1 has [views, published_time])
        if (view_count.is_none() || published_time.is_none()) && rows.len() > 1 {
            if let Some(row1) = rows.get(1) {
                if let Some(parts) = row1.get("metadataParts").and_then(|p| p.as_array()) {
                    if view_count.is_none() {
                        if let Some(p0) = parts
                            .first()
                            .and_then(|p| p.pointer("/text/content"))
                            .and_then(|t| t.as_str())
                        {
                            view_count = Some(p0.to_string());
                        }
                    }
                    if published_time.is_none() {
                        if let Some(p1) = parts
                            .get(1)
                            .and_then(|p| p.pointer("/text/content"))
                            .and_then(|t| t.as_str())
                        {
                            published_time = Some(p1.to_string());
                        }
                    }
                }
            }
        }
    }

    // Channel Avatar: decoratedAvatarViewModel, avatarStackViewModel (collaborations), or avatarViewModel
    let avatar_image = lvm.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel/image")
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image/avatarStackViewModel/avatars/0/avatarViewModel/image"))
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image/avatarViewModel/image"))
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel"))
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image/avatarViewModel"))
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image"));

    if let Some(img) = avatar_image {
        let avatar_thumbnails = ThumbnailListNode::from_value(img);
        if !avatar_thumbnails.is_empty() {
            if let Some(ref mut auth) = author {
                auth.thumbnails = avatar_thumbnails;
            } else if let Some(channel_name) = lvm
                .pointer(
                    "/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/a11yLabel",
                )
                .and_then(|s| s.as_str())
                .map(|s| s.trim_start_matches("Go to channel ").to_string())
            {
                author = Some(AuthorNode {
                    name: channel_name,
                    thumbnails: avatar_thumbnails,
                    ..Default::default()
                });
            }
        }
    }

    let channel_id = lvm.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/rendererContext/commandContext/onTap/innertubeCommand/browseEndpoint/browseId")
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/commandRuns/0/onTap/innertubeCommand/browseEndpoint/browseId"))
        .and_then(|id| id.as_str())
        .map(|s| s.to_string());

    let channel_url = lvm.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/rendererContext/commandContext/onTap/innertubeCommand/browseEndpoint/canonicalBaseUrl")
        .or_else(|| lvm.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/rendererContext/commandContext/onTap/innertubeCommand/commandMetadata/webCommandMetadata/url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    if let Some(ref mut auth) = author {
        if auth.id.is_none() {
            auth.id = channel_id;
        }
        if auth.url.is_none() {
            auth.url = channel_url;
        }
    }

    // Overlays: check overlays array for duration and live status
    let overlays = lvm.pointer("/contentImage/thumbnailViewModel/overlays")
        .or_else(|| lvm.pointer("/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/overlays"))
        .and_then(|o| o.as_array());

    let mut is_live = false;
    let mut duration = None;

    if let Some(arr) = overlays {
        for item in arr {
            let badge_style = item.pointer("/thumbnailBottomOverlayViewModel/badges/0/thumbnailBadgeViewModel/badgeStyle")
                .or_else(|| item.pointer("/thumbnailOverlayBadgeViewModel/thumbnailBadges/0/thumbnailBadgeViewModel/badgeStyle"))
                .and_then(|s| s.as_str());
            let badge_text = item.pointer("/thumbnailBottomOverlayViewModel/badges/0/thumbnailBadgeViewModel/text")
                .or_else(|| item.pointer("/thumbnailOverlayBadgeViewModel/thumbnailBadges/0/thumbnailBadgeViewModel/text"))
                .or_else(|| item.pointer("/thumbnailOverlayTimeStatusRenderer/text/simpleText"))
                .or_else(|| item.pointer("/thumbnailOverlayTimeStatusRenderer/text/runs/0/text"))
                .and_then(|t| t.as_str());

            if badge_style == Some("THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE")
                || badge_text == Some("LIVE")
            {
                is_live = true;
            } else if duration.is_none() {
                if let Some(text) = badge_text {
                    duration = Some(text.to_string());
                }
            }
        }
    }

    // Direct pointer fallback for duration if overlays array didn't match
    if duration.is_none() && !is_live {
        duration = lvm.pointer("/contentImage/thumbnailViewModel/overlays/0/thumbnailBottomOverlayViewModel/badges/0/thumbnailBadgeViewModel/text")
            .or_else(|| lvm.pointer("/contentImage/thumbnailViewModel/overlays/0/thumbnailOverlayBadgeViewModel/thumbnailBadges/0/thumbnailBadgeViewModel/text"))
            .or_else(|| lvm.pointer("/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/overlays/0/thumbnailOverlayBadgeViewModel/thumbnailBadges/0/thumbnailBadgeViewModel/text"))
            .and_then(|d| d.as_str())
            .map(|s| s.to_string());
    }

    let duration_ms = duration.as_deref().and_then(parse_duration_string_to_ms);

    let thumbnails = ThumbnailListNode::from_value(
        lvm.pointer(
            "/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/image",
        )
        .or_else(|| lvm.pointer("/contentImage/thumbnailViewModel/image"))
        .unwrap_or(lvm),
    );

    let endpoint = lvm
        .pointer("/rendererContext/commandContext/onTap")
        .and_then(NavigationEndpointNode::from_value);

    let progress_percent = extract_progress_percent(lvm);

    Some(VideoNode {
        id,
        title,
        description_snippet: None,
        author,
        duration,
        duration_ms,
        view_count,
        published_time,
        thumbnails,
        endpoint,
        is_live,
        is_upcoming: false,
        badges: Vec::new(),
        progress_percent,
    })
}

/// Extracts the watch-progress percentage (`0`–`100`) from a video or lockup node.
///
/// YouTube reports progress in a few different shapes depending on the surface:
/// - `thumbnailOverlayResumePlaybackRenderer.percentDurationWatched` (legacy
///   `videoRenderer` cards, e.g. search results)
/// - `thumbnailBottomOverlayViewModel.progressBar.thumbnailOverlayProgressBarViewModel.startPercent`
///   (modern `lockupViewModel` cards: home "continue watching", history, library)
pub(crate) fn extract_progress_percent(target: &Value) -> Option<u32> {
    const OVERLAY_PATHS: [&str; 3] = [
        "/thumbnailOverlays",
        "/contentImage/thumbnailViewModel/overlays",
        "/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/overlays",
    ];

    OVERLAY_PATHS
        .iter()
        .filter_map(|path| target.pointer(path))
        .filter_map(Value::as_array)
        .flatten()
        .find_map(|overlay| {
            overlay
                .pointer("/thumbnailOverlayResumePlaybackRenderer/percentDurationWatched")
                .or_else(|| {
                    overlay.pointer("/thumbnailOverlayProgressBarRenderer/percentDurationWatched")
                })
                .or_else(|| {
                    overlay.pointer(
                        "/thumbnailBottomOverlayViewModel/progressBar/thumbnailOverlayProgressBarViewModel/startPercent",
                    )
                })
                .or_else(|| overlay.pointer("/thumbnailOverlayProgressBarView/startPercent"))
                .or_else(|| overlay.pointer("/thumbnailOverlayProgressBarViewModel/startPercent"))
                .and_then(Value::as_f64)
                .map(|percent| percent.round().clamp(0.0, 100.0) as u32)
        })
}

fn parse_duration_string_to_ms(d: &str) -> Option<u64> {
    let parts: Vec<&str> = d.split(':').collect();
    if parts.len() == 2 {
        let m: u64 = parts[0].parse().ok()?;
        let s: u64 = parts[1].parse().ok()?;
        Some((m * 60 + s) * 1000)
    } else if parts.len() == 3 {
        let h: u64 = parts[0].parse().ok()?;
        let m: u64 = parts[1].parse().ok()?;
        let s: u64 = parts[2].parse().ok()?;
        Some((h * 3600 + m * 60 + s) * 1000)
    } else {
        None
    }
}

/// Primary video metadata (`VideoPrimaryInfo.ts` / `videoPrimaryInfoRenderer`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VideoPrimaryInfoNode {
    pub title: String,
    pub view_count: Option<String>,
    pub published_date: Option<String>,
    pub relative_date: Option<String>,
}

impl VideoPrimaryInfoNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let target = val.get("videoPrimaryInfoRenderer").unwrap_or(val);
        if target.get("title").is_none() && target.get("viewCount").is_none() {
            return None;
        }

        let title = target
            .get("title")
            .and_then(TextNode::from_value)
            .map(|t| t.text)
            .unwrap_or_default();

        let view_count = target
            .pointer("/viewCount/videoViewCountRenderer/viewCount")
            .and_then(TextNode::from_value)
            .map(|t| t.text)
            .or_else(|| {
                target
                    .get("viewCount")
                    .and_then(TextNode::from_value)
                    .map(|t| t.text)
            });

        let published_date = target
            .get("dateText")
            .and_then(TextNode::from_value)
            .map(|t| t.text);

        let relative_date = target
            .get("relativeDateText")
            .and_then(TextNode::from_value)
            .map(|t| t.text);

        Some(Self {
            title,
            view_count,
            published_date,
            relative_date,
        })
    }
}

/// Secondary video metadata and channel owner (`VideoSecondaryInfo.ts` / `videoSecondaryInfoRenderer`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VideoSecondaryInfoNode {
    pub owner_name: Option<String>,
    pub owner_channel_id: Option<String>,
    /// Channel avatar parsed from `owner.videoOwnerRenderer.thumbnail`.
    pub owner_avatar: Option<String>,
    pub subscriber_count: Option<String>,
    pub description: Option<String>,
}

impl VideoSecondaryInfoNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let target = val.get("videoSecondaryInfoRenderer").unwrap_or(val);
        if target.get("owner").is_none() && target.get("description").is_none() {
            return None;
        }

        let owner_name = target
            .pointer("/owner/videoOwnerRenderer/title")
            .and_then(TextNode::from_value)
            .map(|t| t.text);

        let owner_channel_id = target
            .pointer("/owner/videoOwnerRenderer/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let owner_avatar = target
            .pointer("/owner/videoOwnerRenderer/thumbnail")
            .map(ThumbnailListNode::from_value)
            .and_then(|list| list.largest_url().map(ToString::to_string));

        let subscriber_count = target
            .pointer("/owner/videoOwnerRenderer/subscriberCountText")
            .and_then(TextNode::from_value)
            .map(|t| t.text);

        let description = target
            .get("description")
            .and_then(TextNode::from_value)
            .map(|t| t.text)
            .or_else(|| {
                target
                    .get("attributedDescription")
                    .and_then(|v| v.get("content"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
            });

        Some(Self {
            owner_name,
            owner_channel_id,
            owner_avatar,
            subscriber_count,
            description,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lockup_progress_percent_is_extracted() {
        let val = json!({
            "lockupViewModel": {
                "contentId": "vid123",
                "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                "metadata": {
                    "lockupMetadataViewModel": {
                        "title": { "content": "Continue watching" }
                    }
                },
                "contentImage": {
                    "thumbnailViewModel": {
                        "overlays": [{
                            "thumbnailBottomOverlayViewModel": {
                                "progressBar": {
                                    "thumbnailOverlayProgressBarViewModel": {
                                        "startPercent": 42
                                    }
                                }
                            }
                        }]
                    }
                }
            }
        });

        let node = VideoNode::from_value(&val).expect("lockup video should parse");
        assert_eq!(node.progress_percent, Some(42));
    }

    #[test]
    fn legacy_resume_overlay_progress_percent_is_extracted() {
        let val = json!({
            "videoRenderer": {
                "videoId": "vid123",
                "title": { "simpleText": "Search result" },
                "thumbnailOverlays": [{
                    "thumbnailOverlayResumePlaybackRenderer": {
                        "percentDurationWatched": 7
                    }
                }]
            }
        });

        let node = VideoNode::from_value(&val).expect("videoRenderer should parse");
        assert_eq!(node.progress_percent, Some(7));
    }

    #[test]
    fn progress_percent_is_clamped_and_absent_by_default() {
        let clamped = json!({
            "videoRenderer": {
                "videoId": "vid123",
                "title": { "simpleText": "Over 100" },
                "thumbnailOverlays": [{
                    "thumbnailOverlayProgressBarView": { "startPercent": 150 }
                }]
            }
        });
        let node = VideoNode::from_value(&clamped).expect("videoRenderer should parse");
        assert_eq!(node.progress_percent, Some(100));

        let plain = json!({
            "videoRenderer": {
                "videoId": "vid123",
                "title": { "simpleText": "No progress" }
            }
        });
        let node = VideoNode::from_value(&plain).expect("videoRenderer should parse");
        assert_eq!(node.progress_percent, None);
    }

    #[test]
    fn is_live_detects_missing_time_status_overlay_and_non_zero_overlay_index() {
        let missing_time_status = json!({
            "videoRenderer": {
                "videoId": "live1",
                "title": { "simpleText": "24/7 Stream" },
                "thumbnailOverlays": [{
                    "thumbnailOverlayToggleButtonRenderer": {}
                }]
            }
        });
        let live_node = VideoNode::from_value(&missing_time_status).expect("videoRenderer should parse");
        assert!(live_node.is_live);

        let timed_overlay = json!({
            "videoRenderer": {
                "videoId": "vod1",
                "title": { "simpleText": "Regular Video" },
                "thumbnailOverlays": [{
                    "thumbnailOverlayToggleButtonRenderer": {}
                }, {
                    "thumbnailOverlayTimeStatusRenderer": {
                        "style": "DEFAULT",
                        "text": { "simpleText": "10:00" }
                    }
                }]
            }
        });
        let vod_node = VideoNode::from_value(&timed_overlay).expect("videoRenderer should parse");
        assert!(!vod_node.is_live);
    }
}
