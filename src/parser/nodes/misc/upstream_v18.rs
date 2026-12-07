use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::parser::nodes::misc::navigation::NavigationEndpointNode;
use crate::parser::nodes::misc::text::TextNode;
use crate::parser::nodes::misc::thumbnail::ThumbnailListNode;

/// UI layout hints for [`MediaLockupNode`] (`uiTweaks`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaLockupUiTweaks {
    pub use_zero_padding: Option<bool>,
    pub thumbnail_width: Option<u32>,
    pub thumbnail_height: Option<u32>,
}

/// Border processor settings for [`CommentImageAttachmentViewNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BorderImageProcessor {
    pub corner_radius: f64,
}

/// Image processor wrapper for [`CommentImageAttachmentViewNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CommentImageProcessor {
    pub border_image_processor: BorderImageProcessor,
}

/// Creator redirect configuration inside [`LiveStreamabilityNode`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStreamCreatorRedirect {
    pub hide_autoplay_toggle: Option<bool>,
}

/// Offline slate card displayed when a scheduled/live stream is offline (`liveStreamOfflineSlateRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStreamOfflineSlateNode {
    pub main_text: Option<TextNode>,
    pub subtitle_text: Option<TextNode>,
    pub thumbnail: ThumbnailListNode,
    pub action_buttons: Vec<Value>,
}

impl LiveStreamOfflineSlateNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("liveStreamOfflineSlateRenderer")
            .or_else(|| val.get("liveStreamOfflineSlate"))
            .unwrap_or(val);
        Some(Self {
            main_text: node.get("mainText").and_then(TextNode::from_value),
            subtitle_text: node.get("subtitleText").and_then(TextNode::from_value),
            thumbnail: ThumbnailListNode::from_value(node.get("thumbnail").unwrap_or(&Value::Null)),
            action_buttons: node
                .get("actionButtons")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        })
    }
}

/// Live streamability & transition metadata returned by `/player` and `/player/heartbeat` (`liveStreamabilityRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStreamabilityNode {
    pub video_id: String,
    pub broadcast_id: Option<String>,
    pub stream_transition_endpoint: Option<NavigationEndpointNode>,
    pub switch_streams_immediately: Option<bool>,
    pub display_endscreen: Option<bool>,
    pub poll_delay_ms: Option<String>,
    pub creator_redirect: Option<LiveStreamCreatorRedirect>,
    pub transition_timing: Option<String>,
    pub offline_slate: Option<LiveStreamOfflineSlateNode>,
    pub renderer_context: Option<Value>,
}

impl LiveStreamabilityNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("liveStreamabilityRenderer")
            .or_else(|| val.get("liveStreamability"))
            .unwrap_or(val);
        let creator_redirect = node.get("creatorRedirect").map(|cr| LiveStreamCreatorRedirect {
            hide_autoplay_toggle: cr.get("hideAutoplayToggle").and_then(Value::as_bool),
        });
        let offline_slate = node
            .get("offlineSlate")
            .and_then(LiveStreamOfflineSlateNode::from_value);
        Some(Self {
            video_id: node
                .get("videoId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            broadcast_id: node
                .get("broadcastId")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            stream_transition_endpoint: node
                .get("streamTransitionEndpoint")
                .and_then(NavigationEndpointNode::from_value),
            switch_streams_immediately: node
                .get("switchStreamsImmediately")
                .and_then(Value::as_bool),
            display_endscreen: node.get("displayEndscreen").and_then(Value::as_bool),
            poll_delay_ms: node
                .get("pollDelayMs")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            creator_redirect,
            transition_timing: node
                .get("transitionTiming")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            offline_slate,
            renderer_context: node.get("rendererContext").cloned(),
        })
    }
}

/// Strongly typed `VideoTitleHeaderView` AST node (`videoTitleHeaderViewModel` / `videoTitleHeaderView`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTitleHeaderViewNode {
    pub video_title: Option<TextNode>,
    pub header_button: Option<Value>,
    pub renderer_context: Option<Value>,
}

impl VideoTitleHeaderViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("videoTitleHeaderViewModel")
            .or_else(|| val.get("videoTitleHeaderView"))
            .unwrap_or(val);
        Some(Self {
            video_title: node.get("videoTitle").and_then(TextNode::from_value),
            header_button: node.get("headerButton").cloned(),
            renderer_context: node.get("rendererContext").cloned(),
        })
    }
}

/// Strongly typed `InterstitialView` AST node (`interstitialViewModel` / `interstitialView`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterstitialViewNode {
    pub title: Option<TextNode>,
    pub description: Option<TextNode>,
    pub icon: Option<ThumbnailListNode>,
    pub primary_button: Option<Value>,
}

impl InterstitialViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("interstitialViewModel")
            .or_else(|| val.get("interstitialView"))
            .unwrap_or(val);
        Some(Self {
            title: node.get("title").and_then(TextNode::from_value),
            description: node.get("description").and_then(TextNode::from_value),
            icon: node.get("icon").map(ThumbnailListNode::from_value),
            primary_button: node.get("primaryButton").cloned(),
        })
    }
}

/// Strongly typed `PlayerInterstitial` AST node (`playerInterstitialRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInterstitialNode {
    pub content: Option<InterstitialViewNode>,
    pub state_entity_store_key: Option<String>,
}

impl PlayerInterstitialNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("playerInterstitialRenderer")
            .or_else(|| val.get("playerInterstitial"))
            .unwrap_or(val);
        Some(Self {
            content: node
                .get("content")
                .and_then(InterstitialViewNode::from_value),
            state_entity_store_key: node
                .get("stateEntityStoreKey")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        })
    }
}

/// Image attachment rendered inside a [`CommentViewNode`](crate::parser::nodes::misc::channels_comments::CommentViewNode)
/// (`commentImageAttachmentViewModel`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentImageAttachmentViewNode {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub aspect_ratio: Option<f64>,
    pub image: ThumbnailListNode,
    pub image_content_mode: Option<String>,
    pub processor: Option<CommentImageProcessor>,
    pub image_format_hint: Option<String>,
    pub external_image_id: Option<String>,
    pub unavailable_text: Option<String>,
    pub unsupported_text: Option<String>,
    pub renderer_context: Option<Value>,
}

impl CommentImageAttachmentViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("commentImageAttachmentViewModel")
            .or_else(|| val.get("commentImageAttachmentView"))
            .unwrap_or(val);

        let image_obj = node.get("image");
        let image = ThumbnailListNode::from_value(image_obj.unwrap_or(&Value::Null));
        let image_content_mode = image_obj
            .and_then(|i| i.get("contentMode"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let image_format_hint = image_obj
            .and_then(|i| i.get("imageFormatHint"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let processor = image_obj
            .and_then(|i| i.pointer("/processor/borderImageProcessor/cornerRadius"))
            .and_then(Value::as_f64)
            .map(|corner_radius| CommentImageProcessor {
                border_image_processor: BorderImageProcessor { corner_radius },
            });

        Some(Self {
            width: node.get("width").and_then(Value::as_u64).map(|v| v as u32),
            height: node.get("height").and_then(Value::as_u64).map(|v| v as u32),
            aspect_ratio: node.get("aspectRatio").and_then(Value::as_f64),
            image,
            image_content_mode,
            processor,
            image_format_hint,
            external_image_id: node
                .get("externalImageId")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            unavailable_text: node
                .get("unavailableText")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            unsupported_text: node
                .get("unsupportedText")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            renderer_context: node.get("rendererContext").cloned(),
        })
    }
}

/// Strongly typed `ToggleableListItemView` AST node (`toggleableListItemViewModel`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleableListItemViewNode {
    pub default_list_item: Option<Value>,
    pub toggled_list_item: Option<Value>,
    pub is_toggled: bool,
    pub entity_key: Option<String>,
    pub entity_selector_type: Option<String>,
}

impl ToggleableListItemViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("toggleableListItemViewModel")
            .or_else(|| val.get("toggleableListItemView"))
            .unwrap_or(val);
        Some(Self {
            default_list_item: node.get("defaultListItem").cloned(),
            toggled_list_item: node.get("toggledListItem").cloned(),
            is_toggled: node
                .pointer("/initialState/isToggled")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            entity_key: node
                .get("entityKey")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            entity_selector_type: node
                .get("entitySelectorType")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        })
    }

    /// Return the list item matching `is_toggled`.
    pub fn list_item(&self) -> Option<&Value> {
        if self.is_toggled {
            self.toggled_list_item.as_ref()
        } else {
            self.default_list_item.as_ref()
        }
    }
}

/// Strongly typed `LinearLayoutView` AST node (`linearLayoutViewModel`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinearLayoutViewNode {
    pub items: Vec<Value>,
    pub renderer_context: Option<Value>,
}

impl LinearLayoutViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("linearLayoutViewModel")
            .or_else(|| val.get("linearLayoutView"))
            .unwrap_or(val);
        Some(Self {
            items: node
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            renderer_context: node.get("rendererContext").cloned(),
        })
    }
}

/// Strongly typed `MenuCustomIconItem` AST node (`menuCustomIconItemRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuCustomIconItemNode {
    pub action_text: Option<TextNode>,
    pub command: Option<NavigationEndpointNode>,
}

impl MenuCustomIconItemNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("menuCustomIconItemRenderer")
            .or_else(|| val.get("menuCustomIconItem"))
            .unwrap_or(val);
        Some(Self {
            action_text: node.get("actionText").and_then(TextNode::from_value),
            command: node
                .get("command")
                .and_then(NavigationEndpointNode::from_value),
        })
    }
}

/// Strongly typed `VideoDescriptionGamingSection` AST node (`videoDescriptionGamingSectionRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoDescriptionGamingSectionNode {
    pub media_lockups: Vec<Value>,
    pub section_title: Option<TextNode>,
    pub topic_link: Option<Value>,
}

impl VideoDescriptionGamingSectionNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("videoDescriptionGamingSectionRenderer")
            .or_else(|| val.get("videoDescriptionGamingSection"))
            .unwrap_or(val);
        Some(Self {
            media_lockups: node
                .get("mediaLockups")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            section_title: node.get("sectionTitle").and_then(TextNode::from_value),
            topic_link: node.get("topicLink").cloned(),
        })
    }
}

/// Strongly typed `CourseProgressView` AST node (`courseProgressViewModel`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseProgressViewNode {
    pub title: Option<TextNode>,
    pub progress_summary: Option<TextNode>,
    pub progress_percentage: Option<u32>,
    pub renderer_context: Option<Value>,
}

impl CourseProgressViewNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("courseProgressViewModel")
            .or_else(|| val.get("courseProgressView"))
            .unwrap_or(val);
        Some(Self {
            title: node.get("title").and_then(TextNode::from_value),
            progress_summary: node.get("progressSummary").and_then(TextNode::from_value),
            progress_percentage: node
                .get("progressPercentage")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            renderer_context: node.get("rendererContext").cloned(),
        })
    }
}

/// Strongly typed `CompactInfocard` AST node (`compactInfocardRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactInfocardNode {
    pub content: Option<Value>,
}

impl CompactInfocardNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("compactInfocardRenderer")
            .or_else(|| val.get("compactInfocard"))
            .unwrap_or(val);
        Some(Self {
            content: node.get("content").cloned(),
        })
    }
}

/// Strongly typed `MediaLockup` AST node (`mediaLockupRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaLockupNode {
    pub title: Option<TextNode>,
    pub subtitle: Option<TextNode>,
    pub thumbnail_details: ThumbnailListNode,
    pub endpoint: Option<NavigationEndpointNode>,
    pub enable_subtitle_launch_icon: bool,
    pub ui_tweaks: Option<MediaLockupUiTweaks>,
    pub max_lines_title: Option<u32>,
    pub max_lines_subtitle: Option<u32>,
    pub disable_endpoint: bool,
}

impl MediaLockupNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("mediaLockupRenderer")
            .or_else(|| val.get("mediaLockup"))
            .unwrap_or(val);
        let ui_tweaks = node.get("uiTweaks").map(|tw| MediaLockupUiTweaks {
            use_zero_padding: tw.get("useZeroPadding").and_then(Value::as_bool),
            thumbnail_width: tw
                .get("thumbnailWidth")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            thumbnail_height: tw
                .get("thumbnailHeight")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
        });
        Some(Self {
            title: node.get("title").and_then(TextNode::from_value),
            subtitle: node.get("subtitle").and_then(TextNode::from_value),
            thumbnail_details: ThumbnailListNode::from_value(
                node.get("thumbnailDetails").unwrap_or(&Value::Null),
            ),
            endpoint: node
                .get("endpoint")
                .and_then(NavigationEndpointNode::from_value),
            enable_subtitle_launch_icon: node
                .get("enableSubtitleLaunchIcon")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ui_tweaks,
            max_lines_title: node
                .get("maxLinesTitle")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            max_lines_subtitle: node
                .get("maxLinesSubtitle")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            disable_endpoint: node
                .get("disableEndpoint")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }
}

/// Strongly typed `StructuredDescriptionVideoLockup` AST node (`structuredDescriptionVideoLockupRenderer`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StructuredDescriptionVideoLockupNode {
    pub thumbnail: ThumbnailListNode,
    pub title: Option<TextNode>,
    pub short_byline_text: Option<TextNode>,
    pub metadata_details: Option<TextNode>,
    pub endpoint: Option<NavigationEndpointNode>,
    pub length_text: Option<TextNode>,
    pub is_live_video: bool,
    pub disable_navigation_endpoint: bool,
    pub max_lines_title: Option<u32>,
    pub max_lines_short_byline_text: Option<u32>,
    pub max_lines_metadata_details: Option<u32>,
    pub thumbnail_width: Option<u32>,
    pub aspect_ratio: Option<f64>,
    pub thumbnail_overlays: Vec<Value>,
}

impl StructuredDescriptionVideoLockupNode {
    pub fn from_value(val: &Value) -> Option<Self> {
        let node = val
            .get("structuredDescriptionVideoLockupRenderer")
            .or_else(|| val.get("structuredDescriptionVideoLockup"))
            .unwrap_or(val);
        Some(Self {
            thumbnail: ThumbnailListNode::from_value(
                node.get("thumbnail").unwrap_or(&Value::Null),
            ),
            title: node.get("title").and_then(TextNode::from_value),
            short_byline_text: node.get("shortBylineText").and_then(TextNode::from_value),
            metadata_details: node.get("metadataDetails").and_then(TextNode::from_value),
            endpoint: node
                .get("navigationEndpoint")
                .and_then(NavigationEndpointNode::from_value),
            length_text: node.get("lengthText").and_then(TextNode::from_value),
            is_live_video: node
                .get("isLiveVideo")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            disable_navigation_endpoint: node
                .get("disableNavigationEndpoint")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            max_lines_title: node
                .get("maxLinesTitle")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            max_lines_short_byline_text: node
                .get("maxLinesShortBylineText")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            max_lines_metadata_details: node
                .get("maxLinesMetadataDetails")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            thumbnail_width: node
                .get("thumbnailWidth")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            aspect_ratio: node.get("aspectRatio").and_then(Value::as_f64),
            thumbnail_overlays: node
                .get("thumbnailOverlays")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_upstream_v18_parser_nodes() {
        let live_node = LiveStreamabilityNode::from_value(&json!({
            "liveStreamabilityRenderer": {
                "videoId": "live123",
                "broadcastId": "b1",
                "pollDelayMs": "5000",
                "transitionTiming": "STREAM_TRANSITION_TIMING_AT_HEAD",
                "offlineSlate": {
                    "liveStreamOfflineSlateRenderer": {
                        "mainText": { "simpleText": "Live in 10 minutes" },
                        "subtitleText": { "simpleText": "Scheduled" }
                    }
                }
            }
        }))
        .unwrap();
        assert_eq!(live_node.video_id, "live123");
        assert_eq!(live_node.poll_delay_ms.as_deref(), Some("5000"));
        assert_eq!(
            live_node
                .offline_slate
                .as_ref()
                .and_then(|s| s.main_text.as_ref())
                .map(|t| t.text.as_str()),
            Some("Live in 10 minutes")
        );

        let comment_img = CommentImageAttachmentViewNode::from_value(&json!({
            "commentImageAttachmentViewModel": {
                "width": 640,
                "height": 480,
                "aspectRatio": 1.33,
                "externalImageId": "img1",
                "image": {
                    "contentMode": "CONTENT_MODE_SCALE_TO_FILL",
                    "processor": { "borderImageProcessor": { "cornerRadius": 8.0 } },
                    "sources": [{ "url": "https://img.jpg", "width": 640, "height": 480 }]
                }
            }
        }))
        .unwrap();
        assert_eq!(comment_img.width, Some(640));
        assert_eq!(
            comment_img.processor.as_ref().map(|p| p.border_image_processor.corner_radius),
            Some(8.0)
        );

        let toggle = ToggleableListItemViewNode::from_value(&json!({
            "toggleableListItemViewModel": {
                "defaultListItem": { "title": "Off" },
                "toggledListItem": { "title": "On" },
                "initialState": { "isToggled": true }
            }
        }))
        .unwrap();
        assert!(toggle.is_toggled);
        assert_eq!(toggle.list_item(), toggle.toggled_list_item.as_ref());

        let course = CourseProgressViewNode::from_value(&json!({
            "courseProgressViewModel": {
                "title": { "content": "Rust Course" },
                "progressSummary": { "content": "5/10 completed" },
                "progressPercentage": 50
            }
        }))
        .unwrap();
        assert_eq!(course.progress_percentage, Some(50));

        let interstitial = PlayerInterstitialNode::from_value(&json!({
            "playerInterstitialRenderer": {
                "stateEntityStoreKey": "key1",
                "content": {
                    "interstitialViewModel": {
                        "title": { "content": "Warning" },
                        "description": { "content": "Viewer discretion" }
                    }
                }
            }
        }))
        .unwrap();
        assert_eq!(interstitial.state_entity_store_key.as_deref(), Some("key1"));
        assert_eq!(
            interstitial.content.and_then(|c| c.title).map(|t| t.text),
            Some("Warning".to_string())
        );

        let media_lockup = MediaLockupNode::from_value(&json!({
            "mediaLockupRenderer": {
                "title": { "simpleText": "Track" },
                "subtitle": { "simpleText": "Artist" },
                "enableSubtitleLaunchIcon": true,
                "uiTweaks": { "thumbnailWidth": 48, "thumbnailHeight": 48 }
            }
        }))
        .unwrap();
        assert!(media_lockup.enable_subtitle_launch_icon);
        assert_eq!(media_lockup.ui_tweaks.and_then(|u| u.thumbnail_width), Some(48));

        let gaming = VideoDescriptionGamingSectionNode::from_value(&json!({
            "videoDescriptionGamingSectionRenderer": {
                "sectionTitle": { "simpleText": "Gaming" },
                "mediaLockups": [{ "mediaLockupRenderer": {} }]
            }
        }))
        .unwrap();
        assert_eq!(gaming.media_lockups.len(), 1);
    }
}
