use serde::{Deserialize, Serialize};

/// A channel belonging to the signed-in account (legacy `AccountItem`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountChannelItem {
    pub account_name: String,
    pub account_photo: Option<String>,
    pub is_selected: bool,
}
use std::collections::HashMap;
use crate::parser::nodes::misc::navigation::NavigationEndpointNode;
use crate::parser::nodes::video::VideoNode;

/// User watch history feed (`History.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFeed {
    pub videos: Vec<VideoNode>,
    pub continuation_token: Option<String>,
    #[serde(default)]
    pub is_paused: bool,
    #[serde(default)]
    pub search_endpoint: Option<NavigationEndpointNode>,
    #[serde(default)]
    pub clear_endpoint: Option<NavigationEndpointNode>,
    #[serde(default)]
    pub pause_endpoint: Option<NavigationEndpointNode>,
    #[serde(default)]
    pub resume_endpoint: Option<NavigationEndpointNode>,
    #[serde(default)]
    pub remove_endpoints: HashMap<String, NavigationEndpointNode>,
}

impl HistoryFeed {
    /// Whether watch history recording is currently paused (`is_watch_history_paused`).
    pub fn is_watch_history_paused(&self) -> bool {
        self.is_paused
    }

    /// Search within this watch history feed (`History.search`).
    pub async fn search(
        &self,
        session: &crate::core::session::Session,
        query: &str,
    ) -> crate::error::Result<HistoryFeed> {
        crate::endpoints::account::search_history_with_feed(session, self, query).await
    }

    /// Pause watch history recording (`History.pauseWatchHistory`).
    pub async fn pause_watch_history(
        &self,
        session: &crate::core::session::Session,
    ) -> crate::error::Result<bool> {
        crate::endpoints::account::submit_history_action(
            session,
            self.pause_endpoint.as_ref(),
            "Watch history pause control was not found in feed actions",
        )
        .await
    }

    /// Resume watch history recording (`History.resumeWatchHistory`).
    pub async fn resume_watch_history(
        &self,
        session: &crate::core::session::Session,
    ) -> crate::error::Result<bool> {
        crate::endpoints::account::submit_history_action(
            session,
            self.resume_endpoint.as_ref(),
            "Watch history resume control was not found in feed actions",
        )
        .await
    }

    /// Clear the entire watch history (`History.clearWatchHistory`).
    pub async fn clear_watch_history(
        &self,
        session: &crate::core::session::Session,
    ) -> crate::error::Result<bool> {
        crate::endpoints::account::submit_history_action(
            session,
            self.clear_endpoint.as_ref(),
            "Watch history clear control was not found in feed actions",
        )
        .await
    }

    /// Remove a video from watch history, scanning up to `pages_to_load` pages (`History.removeVideo`).
    pub async fn remove_video(
        &self,
        session: &crate::core::session::Session,
        video_id: &str,
        pages_to_load: usize,
    ) -> crate::error::Result<bool> {
        crate::endpoints::account::remove_history_video_from_feed(
            session,
            self,
            video_id,
            pages_to_load,
        )
        .await
    }
}

/// A shelf section of the library page (legacy `Library.sections`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySection {
    pub title: String,
    pub icon_type: Option<String>,
    pub videos: Vec<VideoNode>,
}

/// User library feed (`Library.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFeed {
    pub history_videos: Vec<VideoNode>,
    pub watch_later_videos: Vec<VideoNode>,
    pub liked_videos: Vec<VideoNode>,
    pub playlists_count: usize,
    /// Shelf-grouped sections (legacy `Library.sections`).
    pub sections: Vec<LibrarySection>,
}

/// Account notification item (`Notification.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountNotification {
    pub id: String,
    pub title: String,
    pub sent_time: Option<String>,
    pub thumbnail: Option<String>,
    pub video_id: Option<String>,
    pub is_read: bool,
}

/// List of account notifications (`Notifications.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountNotificationsResponse {
    pub notifications: Vec<AccountNotification>,
    pub continuation_token: Option<String>,
}
