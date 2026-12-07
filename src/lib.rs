//! # innertube-rs
//!
//! A fast, lightweight, and asynchronous pure Rust client for YouTube's internal API (InnerTube).
//!
//! `innertube-rs` provides direct access to YouTube metadata extraction, audio/video streaming URL
//! resolution (with automated signature & n-token deciphering via embedded QuickJS), search queries,
//! and channel/playlist scraping.
//!
//! ## Quick Start
//!
//! Add `innertube-rs` to your `Cargo.toml`:
//!
//! ```toml
//! [dependencies]
//! innertube-rs = { git = "https://github.com/caya8205-2/innertube-rs" }
//! tokio = { version = "1", features = ["full"] }
//! ```
//!
//! ### 1. Fetch Video Metadata & Streaming URLs
//!
//! ```no_run
//! use innertube_rs::{Innertube, FormatFilter, FormatType, QualityPreference};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Initialize client (bootstraps session & decipher engine)
//!     let yt = Innertube::new().await?;
//!
//!     // Fetch metadata
//!     let video_info = yt.get_video_info("dQw4w9WgXcQ").await?;
//!     if let Some(details) = video_info.video_details {
//!         println!("Title: {}", details.title);
//!         println!("Duration: {}s", details.length_seconds);
//!     }
//!
//!     // Resolve highest quality audio-only stream URL (e.g. for music players)
//!     let audio_filter = FormatFilter {
//!         format_type: FormatType::AudioOnly,
//!         quality: QualityPreference::Highest,
//!         container: None,
//!     };
//!
//!     let audio_url = yt.get_stream_url("dQw4w9WgXcQ", &audio_filter).await?;
//!     println!("Playable Audio Stream URL: {}", audio_url);
//!
//!     Ok(())
//! }
//! ```
//!
//! ### 2. Search Videos, Channels, and Playlists
//!
//! ```no_run
//! use innertube_rs::{Innertube, SearchResultItem};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let yt = Innertube::new().await?;
//!     let results = yt.search("rick astley", None).await?;
//!
//!     for item in results.items {
//!         match item {
//!             SearchResultItem::Video(v) => println!("Video: {} ({})", v.title, v.video_id),
//!             SearchResultItem::Channel(c) => println!("Channel: {} ({})", c.title, c.channel_id),
//!             SearchResultItem::Playlist(p) => println!("Playlist: {} ({})", p.title, p.playlist_id),
//!         }
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! ### 3. Browse Channels & Playlists
//!
//! ```no_run
//! use innertube_rs::Innertube;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let yt = Innertube::new().await?;
//!
//!     // Fetch channel details & top tracks
//!     let channel = yt.get_channel("@RickAstleyYT").await?;
//!     println!("Channel Name: {}", channel.name);
//!     println!("Top tracks: {}", channel.top_tracks.len());
//!
//!     // Fetch playlist videos
//!     let playlist = yt.get_playlist("PLlaN88a7y2_plecYoJxeQNnWiiN01LUcZ").await?;
//!     println!("Playlist Title: {}", playlist.title);
//!     println!("Videos: {}", playlist.videos.len());
//!
//!     Ok(())
//! }
//! ```

pub mod proto {
    pub mod misc {
        include!(concat!(env!("OUT_DIR"), "/misc.rs"));
    }
    pub mod youtube {
        pub mod api {
            pub mod pfiinnertube {
                include!(concat!(env!("OUT_DIR"), "/youtube.api.pfiinnertube.rs"));
            }
        }
    }
}

pub mod constants;
pub mod core;
pub mod endpoints;
pub mod error;
pub mod log;
pub mod models;
pub mod parser;
pub mod utils;

use std::sync::Arc;

// Re-exports for convenient top-level access
pub use core::actions::Actions;
pub use core::actions::ApiResponse;
pub use core::managers::{
    AccountManager, InteractionManager, KidsManager, MusicManager, PlaylistManager,
};
pub use core::oauth::OAuth2;
pub use core::player::Player;
pub use core::session::{Session, SessionOptions};
pub use error::{InnertubeError, Result};
pub use models::account::{
    AccountNotification, AccountNotificationsResponse, HistoryFeed, LibraryFeed,
};
pub use models::actions::{
    ActionResult, CreateCommentResult, CreatePlaylistResult, NotificationPreferenceType,
    PlaylistPrivacyStatus,
};
pub use models::channel::{
    ChannelAbout, ChannelArtistView, ChannelPlaylist, ChannelShortItem, ChannelShortsResponse,
    ChannelShowItem, ChannelShowsResponse, ChannelTrack, ChannelVideoItem, ChannelVideosResponse,
    YouTubePlaylistView,
};
pub use models::comments::{Comment, CommentThread, CommentsResult, PostCommentSort};
pub use models::feed::{
    BrowseFeed, Feed, FilterChip, HashtagFeed, HomeFeed, TrendingFeed, TrendingTab,
};
pub use models::format::{
    DownloadOptions, DownloadRange, FormatFilter, FormatOptions, FormatType, QualityPreference,
    StreamingFormat,
};
pub use models::guide::{GuideItem, GuideResponse, GuideSection};
pub use models::live_chat::{
    LiveChatMembership, LiveChatMessage, LiveChatResponse, LiveChatSuperChat, LiveChatTextMessage,
};
pub use models::manifest::{ManifestStream, ParsedManifest};
pub use models::music::{
    MusicAlbumItem, MusicAlbumRef, MusicAlbumView, MusicArtistItem, MusicArtistPage,
    MusicArtistRef, MusicExplore, MusicHistory, MusicHistoryEntry, MusicHomeFeed, MusicHomeItem,
    MusicLibraryKind, MusicLibraryPage, MusicLikeStatus, MusicLyrics, MusicPlaylistItem,
    MusicPlaylistPage, MusicPlaylistView, MusicSearchFilter, MusicSearchResults, MusicShelf,
    MusicTrackItem, MusicWatchPage,
};
pub use models::next::{
    AutoplayVideo, PlaylistPanelItem, RelatedVideo, VideoChapter, WatchNextResults,
};
pub use models::oauth::{DeviceAndUserCode, OAuth2ClientID, OAuth2Tokens};
pub use models::playlist::{PlaylistContinuation, PlaylistVideoItem, PlaylistView};
pub use models::post::{
    CommunityPoll, CommunityPost, CommunityPostsResponse, PollChoice, PostImage,
};
pub use models::search::{
    DurationFilter, FeatureFilter, SearchChannelItem, SearchFilters, SearchPlaylistItem,
    SearchPrioritize, SearchResultItem, SearchResults, SearchTypeFilter, SearchVideoItem,
    UploadDateFilter,
};
pub use models::suggestions::{SearchSuggestion, SearchSuggestionsResult};
pub use models::transcript::{Transcript, TranscriptSegment, TranscriptTrack};
pub use models::video::{
    GetVideoInfoOptions, HeartbeatParams, PlayabilityStatus, PlayerHeartbeatResponse,
    PlayerResponse, ShortFormVideoInfo, StreamingData, Thumbnail, VideoDetails, VideoInfo,
};
pub use parser::{
    AboutChannelNode, AboutChannelViewNode, AccessibilityContextNode, AccessibilityDataNode,
    AccountChannelNode, AccountItemNode, AccountItemSectionHeaderNode, AccountItemSectionNode,
    AccountSectionListNode, ActiveAccountHeaderNode, AddBannerToLiveChatCommandNode,
    AddChatItemActionNode, AddLiveChatTickerItemActionNode, AddToPlaylistCommandNode,
    AddToPlaylistEndpointNode, AddToPlaylistNode, AddToPlaylistServiceEndpointNode, AlertNode,
    AlertWithButtonNode, AnchoredSectionNode, AnimatedThumbnailOverlayViewNode,
    AppendContinuationItemsActionNode, AttributionViewNode, AudioOnlyPlayabilityNode,
    AuthorCommentBadgeNode, AutomixPreviewVideoNode, AvatarStackViewNode, AvatarViewNode,
    BackgroundPromoNode, BackstageImageNode, BackstagePostNode, BackstagePostThreadNode,
    BadgeViewNode, BrowseEndpointNode, BrowseFeedActionsNode, BrowserMediaSessionNode,
    BumperUserEduContentViewNode, ButtonCardViewNode, ButtonNode, ButtonViewNode,
    C4TabbedHeaderNode, CallToActionButtonNode, CardCollectionNode, CardNode, CarouselHeaderNode,
    CarouselItemNode, CarouselItemViewNode, CarouselLockupNode, CarouselTitleViewNode,
    ChangeEngagementPanelVisibilityActionNode, ChannelAboutFullMetadataNode, ChannelAgeGateNode,
    ChannelCardNode, ChannelExternalLinkViewNode, ChannelFeaturedContentNode,
    ChannelHeaderLinksNode, ChannelHeaderLinksViewNode, ChannelHeaderNode, ChannelMetadataNode,
    ChannelMobileHeaderNode, ChannelNode, ChannelOptionsNode, ChannelOwnerEmptyStateNode,
    ChannelSubMenuNode, ChannelSwitcherHeaderNode, ChannelSwitcherPageNode, ChannelTaglineNode,
    ChannelThumbnailWithLinkNode, ChannelVideoPlayerNode, ChapterNode, ChildElementNode,
    ChildVideoNode, ChipBarViewNode, ChipCloudChipNode, ChipCloudNode, ChipViewNode,
    ClarificationNode, ClientSideToggleMenuItemNode, ClipAdStateNode, ClipCreationNode,
    ClipCreationScrubberNode, ClipCreationTextInputNode, ClipSectionNode,
    CollaboratorInfoCardContentNode, CollageHeroImageNode, CollectionThumbnailViewNode,
    CommandContextNode, CommandExecutorCommandNode, CommentActionButtonsNode, CommentDialogNode,
    CommentNode, CommentRepliesNode, CommentReplyDialogNode, CommentSimpleboxNode,
    CommentThreadNode, CommentViewNode, CommentsContinuationNode, CommentsEntryPointHeaderNode,
    CommentsEntryPointTeaserNode, CommentsHeaderNode, CommentsSimpleboxNode, CompactChannelNode,
    CompactLinkNode, CompactMixNode, CompactMovieNode, CompactPlaylistNode, CompactStationNode,
    CompactVideoNode, CompositeVideoPrimaryInfoNode, ConfirmDialogNode, ContainerKind,
    ContentListItemViewNode, ContentMetadataViewNode, ContentPreviewImageViewNode,
    ContinuationCommandNode, ContinuationEndpointNode, ContinuationItemNode,
    ContinuationItemViewNode, ConversationBarNode, CopyLinkNode, CreateCommentEndpointNode,
    CreatePlaylistDialogFormViewNode, CreatePlaylistDialogNode, CreatePlaylistServiceEndpointNode,
    CreatorHeartNode, CreatorHeartViewNode, DecoratedAvatarViewNode, DecoratedPlayerBarNode,
    DefaultPromoPanelNode, DeletePlaylistEndpointNode, DescriptionPreviewViewNode,
    DialogHeaderViewNode, DialogNode, DialogViewNode, DidYouMeanNode, DimChatItemActionNode,
    DislikeButtonViewNode, DismissableDialogContentSectionNode, DismissableDialogNode,
    DownloadButtonNode, DownloadListItemViewNode, DropdownItemNode, DropdownNode, DropdownViewNode,
    DynamicTextViewNode, ElementKind, ElementNode, EmergencyOneboxNode,
    EmojiPickerCategoryButtonNode, EmojiPickerCategoryNode, EmojiPickerNode,
    EmojiPickerUpsellCategoryNode, EmojiRunNode, EndScreenPlaylistNode, EndScreenVideoNode,
    EndpointKind, EndscreenElementNode, EndscreenNode, EngagementPanelSectionListNode,
    EngagementPanelTitleHeaderNode, EomSettingsDisclaimerNode, ExpandableMetadataNode,
    ExpandableTabNode, ExpandableVideoDescriptionBodyNode, ExpandedShelfContentsNode, FactoidNode,
    FancyDismissibleDialogNode, FeedFilterChipBarNode, FeedNudgeNode, FeedTabbedHeaderNode,
    FeedbackEndpointNode, FlexibleActionsViewNode, FormFooterViewNode, FormNode, FormPopupNode,
    FormatNode, GameCardNode, GameDetailsNode, GetAccountsListInnertubeEndpointNode,
    GetKidsBlocklistPickerCommandNode, GetMultiPageMenuActionNode, GridChannelNode, GridHeaderNode,
    GridMixNode, GridMovieNode, GridNode, GridPlaylistNode, GridShelfViewNode, GridShowNode,
    GridVideoNode, GuideCollapsibleEntryNode, GuideCollapsibleSectionEntryNode,
    GuideDownloadsEntryNode, GuideEntryNode, GuideSectionNode, GuideSubscriptionsSectionNode,
    HashtagHeaderNode, HashtagTileNode, HeatMarkerNode, HeatmapNode, HeroPlaylistThumbnailNode,
    HideEngagementPanelEndpointNode, HighlightsCarouselNode, HistorySuggestionNode,
    HorizontalCardListNode, HorizontalListNode, HorizontalMovieListNode,
    HowThisWasMadeSectionViewNode, HypeFanCreditsSectionViewNode, HypePointsFactoidNode,
    IconLinkNode, ImageBannerViewNode, IncludingResultsForNode, InfoPanelContainerNode,
    InfoPanelContentNode, InfoRowNode, InteractiveTabbedHeaderNode, ItemSectionHeaderNode,
    ItemSectionNode, ItemSectionTabNode, ItemSectionTabbedHeaderNode, KidsBlocklistPickerItemNode,
    KidsBlocklistPickerNode, KidsCategoriesHeaderNode, KidsCategoryTabNode, KidsHomeScreenNode,
    KidsKind, LegacyClassMeta, LikeButtonNode, LikeButtonViewNode, LikeEndpointNode,
    ListItemViewNode, ListViewNode, LiveChatActionPanelNode, LiveChatAuthorBadgeNode,
    LiveChatAutoModMessageNode, LiveChatBannerChatSummaryNode, LiveChatBannerHeaderNode,
    LiveChatBannerNode, LiveChatBannerPollNode, LiveChatBannerRedirectNode, LiveChatDialogNode,
    LiveChatHeaderNode, LiveChatItemBumperViewNode, LiveChatItemContextMenuEndpointNode,
    LiveChatItemListNode, LiveChatMembershipItemNode, LiveChatMessageInputNode,
    LiveChatMessageNode, LiveChatModeChangeMessageNode, LiveChatPaidMessageNode,
    LiveChatPaidStickerNode, LiveChatParticipantNode, LiveChatParticipantsListNode,
    LiveChatPlaceholderItemNode, LiveChatProductItemNode, LiveChatRestrictedParticipationNode,
    LiveChatSponsorshipsGiftPurchaseAnnouncementNode,
    LiveChatSponsorshipsGiftRedemptionAnnouncementNode, LiveChatSponsorshipsHeaderNode,
    LiveChatTextMessageNode, LiveChatTickerPaidMessageItemNode, LiveChatTickerPaidStickerItemNode,
    LiveChatTickerSponsorItemNode, LiveChatViewerEngagementMessageNode, LockupMetadataViewNode,
    LockupViewNode, MacroMarkersInfoItemNode, MacroMarkersListEntityNode, MacroMarkersListItemNode,
    MacroMarkersListNode, MarkChatItemAsDeletedActionNode,
    MarkChatItemsByAuthorAsDeletedActionNode, MenuFlexibleItemNode, MenuItemNode,
    MenuNavigationItemNode, MenuNode, MenuPopupNode, MenuServiceItemDownloadNode,
    MenuServiceItemNode, MenuTitleNode, MerchandiseItemNode, MerchandiseShelfNode, MessageNode,
    MetadataBadgeNode, MetadataRowContainerNode, MetadataRowHeaderNode, MetadataRowNode,
    MetadataScreenNode, MicroformatDataNode, MixNode, MobileTopbarNode,
    ModalWithTitleAndButtonNode, ModifyChannelNotificationPreferenceEndpointNode, MovieNode,
    MovingThumbnailNode, MultiMarkersPlayerBarNode, MultiPageMenuNode,
    MultiPageMenuNotificationSectionNode, MultiPageMenuSectionNode, MusicAutoplayNode,
    MusicCardShelfHeaderBasicNode, MusicCardShelfNode, MusicCarouselShelfBasicHeaderNode,
    MusicCarouselShelfNode, MusicDescriptionShelfNode, MusicDetailHeaderNode,
    MusicDownloadStateBadgeNode, MusicEditablePlaylistDetailHeaderNode, MusicElementHeaderNode,
    MusicHeaderNode, MusicImmersiveHeaderNode, MusicInlineBadgeNode, MusicItemThumbnailOverlayNode,
    MusicLargeCardItemCarouselNode, MusicMenuItemDividerNode, MusicMultiRowListItemNode,
    MusicMultiSelectMenuItemNode, MusicMultiSelectMenuNode, MusicNavigationButtonNode,
    MusicPlayButtonNode, MusicPlaylistEditHeaderNode, MusicPlaylistShelfNode, MusicQueueNode,
    MusicResponsiveHeaderNode, MusicResponsiveListItemFixedColumnNode,
    MusicResponsiveListItemFlexColumnNode, MusicResponsiveListItemNode, MusicShelfNode,
    MusicSideAlignedItemNode, MusicSortFilterButtonNode, MusicTastebuilderShelfNode,
    MusicTastebuilderShelfThumbnailNode, MusicThumbnailNode, MusicTwoRowItemNode,
    MusicVisualHeaderNode, NavigateActionNode, NavigationEndpointNode, NodeListExt,
    NotificationActionNode, NotificationNode, OpenOnePickAddVideoModalCommandNode,
    OpenPopupActionNode, PageHeaderNode, PageHeaderViewNode, PageIndicatorViewNode,
    PageIntroductionNode, PanelFooterViewNode, Parser, ParserCategory, ParserDispatchTarget,
    ParserRegistry, PdgCommentChipNode, PdgReplyButtonViewNode, PerformCommentActionEndpointNode,
    PivotBarItemNode, PivotBarNode, PivotButtonNode, PlayerAnnotationsExpandedNode,
    PlayerCaptchaViewNode, PlayerCaptionsTracklistNode, PlayerControlsOverlayNode,
    PlayerErrorMessageNode, PlayerLegacyDesktopYpcOfferNode, PlayerLegacyDesktopYpcTrailerNode,
    PlayerLiveStoryboardSpecNode, PlayerMicroformatNode, PlayerOverflowNode,
    PlayerOverlayAutoplayNode, PlayerOverlayNode, PlayerOverlayVideoDetailsNode,
    PlayerStoryboardSpecNode, PlaylistAddToOptionNode, PlaylistCollaborationFormDataNode,
    PlaylistCollaborationFormSchemaNode,
    PlaylistCollaborationViewModelPlaylistCollaboratorDataNode, PlaylistCollaborationViewNode,
    PlaylistCustomThumbnailNode, PlaylistEditEndpointNode, PlaylistHeaderNode,
    PlaylistInfoCardContentNode, PlaylistMetadataNode, PlaylistNode, PlaylistPanelNode,
    PlaylistPanelVideoNode, PlaylistPanelVideoWrapperNode, PlaylistSidebarNode,
    PlaylistSidebarPrimaryInfoNode, PlaylistSidebarSecondaryInfoNode, PlaylistThumbnailOverlayNode,
    PlaylistVideoListNode, PlaylistVideoNode, PlaylistVideoThumbnailNode, PollHeaderNode, PollNode,
    PostMultiImageNode, PostNode, PrefetchWatchCommandNode, PremiereTrailerBadgeNode,
    ProductListHeaderNode, ProductListItemNode, ProductListNode, ProfileColumnNode,
    ProfileColumnStatsEntryNode, ProfileColumnStatsNode, ProfileColumnUserInfoNode, QuizNode,
    RecognitionShelfNode, ReelItemNode, ReelPlayerHeaderNode, ReelPlayerOverlayNode, ReelShelfNode,
    ReelWatchEndpointNode, RelatedChipCloudNode, RemoveBannerForLiveChatCommandNode,
    RemoveChatItemActionNode, RemoveChatItemByAuthorActionNode, RendererContextNode,
    ReplaceChatItemActionNode, ReplaceLiveChatActionNode, ReplayChatItemActionNode, RichGridNode,
    RichItemNode, RichListHeaderNode, RichMetadataNode, RichMetadataRowNode, RichSectionNode,
    RichShelfNode, RunAttestationCommandNode, SearchBoxNode, SearchFilterGroupNode,
    SearchFilterNode, SearchFilterOptionsDialogNode, SearchHeaderNode, SearchRefinementCardNode,
    SearchSubMenuNode, SearchSuggestionNode, SearchSuggestionsSectionNode,
    SecondarySearchContainerNode, SectionHeaderViewNode, SectionListNode,
    SegmentedLikeDislikeButtonNode, SegmentedLikeDislikeButtonViewNode, SendFeedbackActionNode,
    SettingBooleanNode, SettingsCheckboxNode, SettingsOptionsNode, SettingsSidebarNode,
    SettingsSwitchNode, ShareEndpointNode, ShareEntityEndpointNode, ShareEntityServiceEndpointNode,
    SharePanelHeaderNode, SharePanelTitleV15Node, ShareTargetNode, SharedPostNode, SheetViewNode,
    ShelfNode, ShortNode, ShortsLockupViewNode, ShowCustomThumbnailNode, ShowDialogCommandNode,
    ShowEngagementPanelActionNode, ShowEngagementPanelEndpointNode, ShowLiveChatActionNode,
    ShowLiveChatActionPanelActionNode, ShowLiveChatDialogActionNode,
    ShowLiveChatTooltipCommandNode, ShowSheetCommandNode, ShowingResultsForNode, SignalActionNode,
    SignalServiceEndpointNode, SimpleCardContentNode, SimpleCardTeaserNode, SimpleMenuHeaderNode,
    SimpleTextSectionNode, SingleActionEmergencySupportNode, SingleColumnBrowseResultsNode,
    SingleColumnMusicWatchNextResultsNode, SingleHeroImageNode, SlimOwnerNode,
    SlimVideoMetadataNode, SortFilterHeaderNode, SortFilterSubMenuNode, SponsorCommentBadgeNode,
    StartAtNode, StructuredDescriptionContentNode, StructuredDescriptionPlaylistLockupNode,
    SubFeedOptionNode, SubFeedSelectorNode, SubscribeButtonNode, SubscribeButtonViewNode,
    SubscribeEndpointNode, SubscriptionButtonNode, SubscriptionNotificationToggleButtonNode,
    TabNode, TabbedNode, TabbedSearchResultsNode, TextCarouselItemViewNode, TextFieldViewNode,
    TextHeaderNode, TextNode, TextRunNode, ThirdPartyShareTargetSectionNode,
    ThumbnailBadgeViewNode, ThumbnailBottomOverlayViewNode,
    ThumbnailHoverOverlayToggleActionsViewNode, ThumbnailHoverOverlayViewNode,
    ThumbnailLandscapePortraitNode, ThumbnailListNode, ThumbnailNode,
    ThumbnailOverlayAvatarStackViewNode, ThumbnailOverlayBadgeViewNode,
    ThumbnailOverlayBottomPanelNode, ThumbnailOverlayEndorsementNode,
    ThumbnailOverlayHoverTextNode, ThumbnailOverlayInlineUnplayableNode,
    ThumbnailOverlayLoadingPreviewNode, ThumbnailOverlayNowPlayingNode,
    ThumbnailOverlayPinkingNode, ThumbnailOverlayPlaybackStatusNode,
    ThumbnailOverlayProgressBarNode, ThumbnailOverlayProgressBarViewNode,
    ThumbnailOverlayResumePlaybackNode, ThumbnailOverlaySidePanelNode,
    ThumbnailOverlayTimeStatusNode, ThumbnailOverlayTitleViewNode,
    ThumbnailOverlayToggleButtonNode, ThumbnailViewNode, TicketEventNode, TicketShelfNode,
    TimedMarkerDecorationNode, TitleAndButtonListHeaderNode, ToggleButtonNode,
    ToggleButtonViewNode, ToggleFormFieldNode, ToggleMenuServiceItemNode, TooltipNode,
    TopbarMenuButtonNode, TopicChannelDetailsNode, TranscriptFooterNode, TranscriptNode,
    TranscriptSearchBoxNode, TranscriptSearchPanelNode, TranscriptSectionHeaderNode,
    TranscriptSegmentListNode, TranscriptSegmentNode, TwoColumnBrowseResultsNode,
    TwoColumnSearchResultsNode, TwoColumnWatchNextResultsNode, UnifiedSharePanelNode,
    UniversalWatchCardNode, UnsubscribeEndpointNode, UpdateChannelSwitcherPageActionNode,
    UpdateDateTextActionNode, UpdateDescriptionActionNode, UpdateEngagementPanelActionNode,
    UpdateEngagementPanelContentCommandNode, UpdateLiveChatPollActionNode,
    UpdateSubscribeButtonActionNode, UpdateTitleActionNode, UpdateToggleButtonTextActionNode,
    UpdateViewershipActionNode, UploadTimeFactoidNode, UpsellDialogNode, VerticalListNode,
    VerticalWatchCardListNode, VideoAttributeViewNode, VideoAttributesSectionViewNode,
    VideoCardNode, VideoDescriptionCourseSectionNode, VideoDescriptionHeaderNode,
    VideoDescriptionInfocardsSectionNode, VideoDescriptionMusicSectionNode,
    VideoDescriptionTranscriptSectionNode, VideoDescriptionYouchatSectionViewNode,
    VideoDetailsNode, VideoInfoCardContentNode, VideoMetadataCarouselViewNode, VideoNode,
    VideoOwnerNode, VideoPrimaryInfoNode, VideoSecondaryInfoNode, VideoSummaryContentViewNode,
    VideoSummaryParagraphViewNode, VideoViewCountNode, ViewCountFactoidNode, ViewCountNode,
    VoiceReplyContainerViewNode, WatchCardCompactVideoNode, WatchCardHeroVideoNode,
    WatchCardRichHeaderNode, WatchCardSectionSequenceNode, WatchEndpointNode,
    WatchNextEndScreenNode, WatchNextEndpointNode, WatchNextTabbedResultsNode, YTNode,
    YTNodeVariant, YpcTrailerNode,
    CommentImageAttachmentViewNode, CompactInfocardNode, CourseProgressViewNode,
    InterstitialViewNode, LinearLayoutViewNode, LiveStreamOfflineSlateNode, LiveStreamabilityNode,
    LockupDuration, LockupStyling, MediaLockupNode, MenuCustomIconItemNode,
    PlayerInterstitialNode, StructuredDescriptionVideoLockupNode, ToggleableListItemViewNode,
    VideoDescriptionGamingSectionNode, VideoTitleHeaderViewNode,
};

use crate::endpoints::account::{
    clear_watch_history, get_history, get_library, get_notifications,
    get_unseen_notifications_count, pause_watch_history, remove_history_video,
    resume_watch_history, search_history,
};
use crate::endpoints::attestation::get_attestation_challenge;
use crate::endpoints::browse::get_channel;
use crate::endpoints::channel::{
    get_channel_about, get_channel_community, get_channel_shorts, get_channel_shows,
    get_channel_videos,
};
use crate::endpoints::comments::{get_comment_replies, get_comments, get_comments_with_options};
use crate::endpoints::feed::{
    get_browse_feed, get_hashtag_feed, get_home_feed, get_home_feed_continuation, get_trending,
};
use crate::endpoints::guide::get_guide;
use crate::endpoints::live_chat::{extract_live_chat_continuation_token, get_live_chat};
use crate::endpoints::music::{
    get_music_album, get_music_artist, get_music_explore, get_music_history, get_music_home,
    get_music_library_page, get_music_lyrics, get_music_playlist_continuation,
    get_music_playlist_page, get_music_radio_page, get_music_shuffled_playlist_page, search_music,
    search_music_continuation,
};
use crate::endpoints::navigation::resolve_url;
use crate::endpoints::next::get_watch_next;
use crate::endpoints::player::{
    fetch_player_heartbeat, fetch_player_response, fetch_player_response_with_options,
    fetch_shorts_video_info, resolve_stream_url, select_format, select_format_with_options,
};
use crate::endpoints::playlist::{get_playlist, get_playlist_continuation};
use crate::endpoints::post::{get_post, get_post_comments};
use crate::endpoints::search::{search, search_with_filters};
use crate::endpoints::suggestions::{get_search_suggestions, get_search_suggestions_with_options};
use crate::endpoints::transcript::{get_transcript, get_transcript_tracks};

/// Main high-level Innertube client.
///
/// Holds the HTTP session state, API keys, client context, and the player decipher engine.
#[derive(Clone)]
pub struct Innertube {
    /// InnerTube session state and HTTP client.
    pub session: Arc<Session>,
    /// Player manager and signature/n-token decipher engine.
    pub player: Arc<Player>,
}

impl Innertube {
    /// Initialize a new `Innertube` client with default options.
    ///
    /// Bootstraps session data from YouTube (`sw.js_data`) and downloads the latest
    /// player script to initialize the QuickJS decipher engine.
    pub async fn new() -> Result<Self> {
        Self::with_options(SessionOptions::default()).await
    }

    /// Initialize a new `Innertube` client with custom session options.
    pub async fn with_options(options: SessionOptions) -> Result<Self> {
        let session = Session::create(options).await?;
        let player = Player::create(&session.http_client, None).await?;

        Ok(Self {
            session: Arc::new(session),
            player: Arc::new(player),
        })
    }

    /// Fetch metadata and available streaming formats for a YouTube video ID.
    pub async fn get_video_info(&self, video_id: &str) -> Result<PlayerResponse> {
        fetch_player_response(
            &self.session,
            video_id,
            Some(self.player.decipherer.signature_timestamp),
        )
        .await
    }

    /// Fetch complete parsed video metadata, player response, and Watch Next results concurrently.
    ///
    /// This is the "everything" call: it issues `/player` and `/next` in
    /// parallel. Prefer [`Innertube::get_basic_info`] when Watch Next data is
    /// not needed.
    ///
    /// The YouTube.js `Innertube.getInfo(video_id, options)` name is preserved
    /// by the [`Innertube::get_info`] alias.
    pub async fn get_full_info(
        &self,
        video_id: &str,
        options: Option<&GetVideoInfoOptions>,
    ) -> Result<VideoInfo> {
        let sig_ts = Some(self.player.decipherer.signature_timestamp);
        let player_future =
            fetch_player_response_with_options(&self.session, video_id, sig_ts, options);
        let next_future = get_watch_next(&self.session, video_id, None, None, None);

        let (player_response, watch_next_res) = tokio::join!(player_future, next_future);
        let player_response = player_response?;
        let watch_next = watch_next_res.ok();
        let cpn = crate::utils::proto::generate_random_string(16);

        Ok(VideoInfo {
            player_response,
            watch_next,
            cpn,
            po_token: self.session.po_token.clone(),
        })
    }

    /// YouTube.js `Innertube.getInfo` parity alias for
    /// [`Innertube::get_full_info`].
    pub async fn get_info(
        &self,
        video_id: &str,
        options: Option<&GetVideoInfoOptions>,
    ) -> Result<VideoInfo> {
        self.get_full_info(video_id, options).await
    }

    /// Fetch player-only metadata and streaming formats for a video ID with options.
    pub async fn get_basic_info(
        &self,
        video_id: &str,
        options: Option<&GetVideoInfoOptions>,
    ) -> Result<VideoInfo> {
        let player_response = fetch_player_response_with_options(
            &self.session,
            video_id,
            Some(self.player.decipherer.signature_timestamp),
            options,
        )
        .await?;
        let cpn = crate::utils::proto::generate_random_string(16);
        Ok(VideoInfo {
            player_response,
            watch_next: None,
            cpn,
            po_token: self.session.po_token.clone(),
        })
    }

    /// Publish the initial playback event for a YouTube Music track.
    pub async fn add_music_to_watch_history(&self, info: &VideoInfo) -> Result<reqwest::Response> {
        info.add_to_music_watch_history(&self.session).await
    }

    /// Publish a YouTube Music watch-time update for an already-fetched track.
    pub async fn update_music_watch_time(
        &self,
        info: &VideoInfo,
        start_time: f64,
    ) -> Result<reqwest::Response> {
        info.update_music_watch_time(&self.session, start_time)
            .await
    }

    /// Fetch Shorts video metadata and reel watch sequence navigation.
    pub async fn get_shorts_video_info(
        &self,
        video_id: &str,
        client: Option<&str>,
    ) -> Result<ShortFormVideoInfo> {
        fetch_shorts_video_info(&self.session, video_id, client).await
    }

    /// Retrieve a decrypted, playable streaming URL matching the specified filter.
    ///
    /// Automatically applies signature deciphering and n-token transformations to ensure
    /// the returned URL is not throttled or forbidden (403).
    pub async fn get_stream_url(&self, video_id: &str, filter: &FormatFilter) -> Result<String> {
        let player_res = self.get_video_info(video_id).await?;
        let format = select_format(&player_res, filter)?;
        crate::endpoints::player::resolve_stream_url_full(
            format,
            &self.player.decipherer,
            self.session.po_token.as_deref(),
            None,
        )
    }

    /// Resolve a YouTube Music stream through the `YTMUSIC` client alias used by
    /// YouTube.js `Music.getInfo()` instead of the generic video-player fallback chain.
    pub async fn get_music_stream_url(
        &self,
        video_id: &str,
        filter: &FormatFilter,
    ) -> Result<String> {
        let options = GetVideoInfoOptions {
            client: Some(crate::constants::clients::YTMUSIC_NAME.to_string()),
            ..Default::default()
        };
        let info = self.get_basic_info(video_id, Some(&options)).await?;
        let format = select_format(&info.player_response, filter)?;
        resolve_stream_url(format, &self.player.decipherer)
    }

    /// Retrieve the selected YouTube Music stream format with its deciphered, playable URL.
    pub async fn get_music_streaming_data(
        &self,
        video_id: &str,
        filter: &FormatFilter,
    ) -> Result<StreamingFormat> {
        let options = GetVideoInfoOptions {
            client: Some(crate::constants::clients::YTMUSIC_NAME.to_string()),
            ..Default::default()
        };
        let info = self.get_basic_info(video_id, Some(&options)).await?;
        let mut format = select_format(&info.player_response, filter)?.clone();
        format.url = Some(resolve_stream_url(&format, &self.player.decipherer)?);
        format.signature_cipher = None;
        format.cipher = None;
        Ok(format)
    }

    /// Retrieve the selected stream format with its deciphered, playable URL.
    pub async fn get_streaming_data(
        &self,
        video_id: &str,
        filter: &FormatFilter,
    ) -> Result<StreamingFormat> {
        let player_res = self.get_video_info(video_id).await?;
        let mut format = select_format(&player_res, filter)?.clone();
        format.url = Some(crate::endpoints::player::resolve_stream_url_full(
            &format,
            &self.player.decipherer,
            self.session.po_token.as_deref(),
            None,
        )?);
        format.signature_cipher = None;
        format.cipher = None;
        Ok(format)
    }

    /// Retrieve the selected stream format matching rich `FormatOptions` with deciphered URL.
    pub async fn get_streaming_data_with_options(
        &self,
        video_id: &str,
        options: &FormatOptions,
    ) -> Result<StreamingFormat> {
        let player_res = fetch_player_response_with_options(
            &self.session,
            video_id,
            Some(self.player.decipherer.signature_timestamp),
            None,
        )
        .await?;
        let mut format = select_format_with_options(&player_res, options)?.clone();
        format.url = Some(crate::endpoints::player::resolve_stream_url_full(
            &format,
            &self.player.decipherer,
            self.session.po_token.as_deref(),
            None,
        )?);
        format.signature_cipher = None;
        format.cipher = None;
        Ok(format)
    }

    /// Open the selected media stream for incremental consumption.
    ///
    /// The returned `reqwest::Response` is the Rust equivalent of the legacy
    /// readable stream; callers can consume it with `bytes_stream()`.
    pub async fn download(
        &self,
        video_id: &str,
        filter: &FormatFilter,
    ) -> Result<reqwest::Response> {
        let format = self.get_streaming_data(video_id, filter).await?;
        let url = format.url.ok_or_else(|| {
            InnertubeError::Format("Resolved stream format did not contain a URL".to_string())
        })?;
        let response = self
            .session
            .http_client
            .get(url)
            .send()
            .await
            .map_err(InnertubeError::Network)?;
        Session::ensure_success("stream download", response).await
    }

    /// Open the selected media stream with download options including byte ranges.
    pub async fn download_with_options(
        &self,
        video_id: &str,
        options: &DownloadOptions,
    ) -> Result<reqwest::Response> {
        let format = self
            .get_streaming_data_with_options(video_id, &options.format_options)
            .await?;
        let url = format.url.ok_or_else(|| {
            InnertubeError::Format("Resolved stream format did not contain a URL".to_string())
        })?;
        let mut req = self.session.http_client.get(url);
        if let Some(range) = options.range {
            req = req.header("Range", format!("bytes={}-{}", range.start, range.end));
        }
        let response = req.send().await.map_err(InnertubeError::Network)?;
        Session::ensure_success("stream download", response).await
    }

    /// Call an InnerTube endpoint with a caller-supplied JSON payload.
    ///
    /// This is the raw compatibility escape hatch for legacy `call()` users;
    /// typed endpoint wrappers should be preferred whenever available.
    pub async fn call(
        &self,
        endpoint: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let response = self.session.post_innertube(endpoint, payload).await?;
        response.json().await.map_err(InnertubeError::Network)
    }

    /// Call a parsed legacy `NavigationEndpoint`, optionally extending its payload.
    pub async fn call_navigation_endpoint(
        &self,
        endpoint: &NavigationEndpointNode,
        extra_payload: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let path = endpoint.api_path.as_deref().ok_or_else(|| {
            InnertubeError::NotFound(
                "Navigation endpoint does not define an InnerTube API path".to_string(),
            )
        })?;
        let mut payload = endpoint.payload.clone();
        let payload_object = payload.as_object_mut().ok_or_else(|| {
            InnertubeError::Format("Navigation endpoint payload is not a JSON object".to_string())
        })?;
        let extra_object = extra_payload.as_object().ok_or_else(|| {
            InnertubeError::Format(
                "Navigation endpoint extra payload is not a JSON object".to_string(),
            )
        })?;
        payload_object.extend(extra_object.clone());
        self.call(path, payload).await
    }

    /// Execute a search query for videos, channels, and playlists.
    pub async fn search(
        &self,
        query: &str,
        continuation_token: Option<&str>,
    ) -> Result<SearchResults> {
        search(&self.session, query, continuation_token).await
    }

    /// Execute a search query with optional filters and continuation token.
    pub async fn search_with_filters(
        &self,
        query: &str,
        filters: Option<&SearchFilters>,
        continuation_token: Option<&str>,
    ) -> Result<SearchResults> {
        search_with_filters(&self.session, query, filters, continuation_token).await
    }

    /// Fetch channel profile, videos, and playlists by channel ID or handle (e.g. `@RickAstleyYT` or `UC...`).
    pub async fn get_channel(&self, channel_id_or_handle: &str) -> Result<ChannelArtistView> {
        get_channel(&self.session, channel_id_or_handle).await
    }

    /// Fetch search autocomplete suggestions for YouTube or YouTube Music.
    pub async fn get_search_suggestions(
        &self,
        query: &str,
        is_music: bool,
    ) -> Result<SearchSuggestionsResult> {
        get_search_suggestions(&self.session, query, is_music).await
    }

    /// Fetch search autocomplete suggestions with optional previous query support.
    pub async fn get_search_suggestions_with_options(
        &self,
        query: &str,
        previous_query: Option<&str>,
        is_music: bool,
    ) -> Result<SearchSuggestionsResult> {
        get_search_suggestions_with_options(&self.session, query, previous_query, is_music).await
    }

    /// Fetch full YouTube playlist metadata and videos.
    pub async fn get_playlist(&self, playlist_id: &str) -> Result<PlaylistView> {
        get_playlist(&self.session, playlist_id).await
    }

    /// Fetch next page of playlist videos using a continuation token.
    pub async fn get_playlist_continuation(
        &self,
        continuation_token: &str,
    ) -> Result<PlaylistContinuation> {
        get_playlist_continuation(&self.session, continuation_token).await
    }

    /// Fetch channel profile and about details.
    pub async fn get_channel_about(&self, channel_id: &str) -> Result<ChannelAbout> {
        get_channel_about(&self.session, channel_id).await
    }

    /// Fetch channel videos (Videos tab) with pagination support.
    pub async fn get_channel_videos(
        &self,
        channel_id: &str,
        continuation_token: Option<&str>,
    ) -> Result<ChannelVideosResponse> {
        get_channel_videos(&self.session, channel_id, continuation_token).await
    }

    /// Fetch channel shorts (Shorts tab) with pagination support.
    pub async fn get_channel_shorts(
        &self,
        channel_id: &str,
        continuation_token: Option<&str>,
    ) -> Result<ChannelShortsResponse> {
        get_channel_shorts(&self.session, channel_id, continuation_token).await
    }

    /// Fetch channel community posts (Community tab) with pagination support.
    pub async fn get_channel_community(
        &self,
        channel_id: &str,
        continuation_token: Option<&str>,
    ) -> Result<CommunityPostsResponse> {
        get_channel_community(&self.session, channel_id, continuation_token).await
    }

    /// Fetch channel shows (Shows tab) with pagination support (`Channel.getShows`).
    pub async fn get_channel_shows(
        &self,
        channel_id: &str,
        continuation_token: Option<&str>,
    ) -> Result<ChannelShowsResponse> {
        get_channel_shows(&self.session, channel_id, continuation_token).await
    }

    /// Poll `/youtubei/v1/player/heartbeat` for a live broadcast or premiere's live status.
    pub async fn get_player_heartbeat(
        &self,
        video_id: &str,
        heartbeat_token: &str,
    ) -> Result<PlayerHeartbeatResponse> {
        fetch_player_heartbeat(&self.session, video_id, heartbeat_token).await
    }

    /// Fetch watch next details including recommended/related videos, autoplay, and playlist queue.
    pub async fn get_watch_next(&self, video_id: &str) -> Result<WatchNextResults> {
        get_watch_next(&self.session, video_id, None, None, None).await
    }

    /// Fetch recommended related videos for a given video ID.
    pub async fn get_related_videos(&self, video_id: &str) -> Result<Vec<RelatedVideo>> {
        let next_res = self.get_watch_next(video_id).await?;
        Ok(next_res.related_videos)
    }

    /// Fetch watch next details when playing within a playlist.
    pub async fn get_playlist_watch_next(
        &self,
        video_id: &str,
        playlist_id: &str,
        playlist_index: Option<usize>,
    ) -> Result<WatchNextResults> {
        get_watch_next(
            &self.session,
            video_id,
            Some(playlist_id),
            playlist_index,
            None,
        )
        .await
    }

    /// Fetch continuation results for watch next recommendations using a continuation token.
    pub async fn get_watch_next_continuation(
        &self,
        continuation_token: &str,
    ) -> Result<WatchNextResults> {
        get_watch_next(&self.session, "", None, None, Some(continuation_token)).await
    }

    /// Fetch available caption tracks for a video.
    pub async fn get_transcript_tracks(&self, video_id: &str) -> Result<Vec<TranscriptTrack>> {
        get_transcript_tracks(&self.session, video_id).await
    }

    /// Fetch timed transcript/subtitles for a video in the specified language (or first available).
    pub async fn get_transcript(&self, video_id: &str, lang: Option<&str>) -> Result<Transcript> {
        get_transcript(&self.session, video_id, lang).await
    }

    /// Fetch top comment threads for a video ID or continuation token.
    pub async fn get_comments(&self, video_id: &str) -> Result<CommentsResult> {
        get_comments(&self.session, video_id, None).await
    }

    /// Fetch comments with sort option, specific comment ID, or continuation token.
    pub async fn get_comments_with_options(
        &self,
        video_id: &str,
        sort_by: Option<PostCommentSort>,
        comment_id: Option<&str>,
        continuation_token: Option<&str>,
    ) -> Result<CommentsResult> {
        get_comments_with_options(
            &self.session,
            video_id,
            sort_by,
            comment_id,
            continuation_token,
        )
        .await
    }

    /// Fetch next page of comments using a continuation token.
    pub async fn get_comments_continuation(
        &self,
        continuation_token: &str,
    ) -> Result<CommentsResult> {
        get_comments(&self.session, "", Some(continuation_token)).await
    }

    /// Fetch child replies for a specific comment thread.
    pub async fn get_comment_replies(&self, continuation_token: &str) -> Result<Vec<Comment>> {
        get_comment_replies(&self.session, continuation_token).await
    }

    /// Perform a filtered search on YouTube Music (`WEB_REMIX`).
    pub async fn search_music(
        &self,
        query: &str,
        filter: Option<MusicSearchFilter>,
    ) -> Result<MusicSearchResults> {
        search_music(&self.session, query, filter).await
    }

    /// Fetch a continuation page of filtered YouTube Music search results.
    pub async fn search_music_continuation(
        &self,
        query: &str,
        filter: Option<MusicSearchFilter>,
        continuation_token: &str,
    ) -> Result<MusicSearchResults> {
        search_music_continuation(&self.session, query, filter, continuation_token).await
    }

    /// Fetch song lyrics from YouTube Music for a given video ID.
    pub async fn get_music_lyrics(&self, video_id: &str) -> Result<MusicLyrics> {
        get_music_lyrics(&self.session, video_id).await
    }

    /// Fetch one page from a persistent YouTube Music recommendation radio.
    pub async fn get_music_radio_page(
        &self,
        video_id: &str,
        continuation: Option<&str>,
    ) -> Result<MusicWatchPage> {
        get_music_radio_page(&self.session, video_id, continuation).await
    }

    /// Fetch one page from YouTube Music's shuffled playlist queue.
    pub async fn get_music_shuffled_playlist_page(
        &self,
        playlist_id: &str,
        continuation: Option<&str>,
    ) -> Result<MusicWatchPage> {
        get_music_shuffled_playlist_page(&self.session, playlist_id, continuation).await
    }

    /// Fetch YouTube Music album details and tracklist by browse ID (e.g. `MPREb_...`).
    pub async fn get_music_album(&self, browse_id: &str) -> Result<MusicAlbumView> {
        get_music_album(&self.session, browse_id).await
    }

    /// Fetch YouTube Music explore and trending page data.
    pub async fn get_music_explore(&self) -> Result<MusicExplore> {
        get_music_explore(&self.session).await
    }

    /// Fetch YouTube Music dedicated Artist Page by channel/artist ID (e.g. `UC...`).
    pub async fn get_music_artist(&self, artist_id: &str) -> Result<MusicArtistPage> {
        get_music_artist(&self.session, artist_id).await
    }

    /// Fetch one native page from a YouTube Music library destination.
    pub async fn get_music_library_page(
        &self,
        kind: MusicLibraryKind,
        continuation_token: Option<&str>,
    ) -> Result<MusicLibraryPage> {
        get_music_library_page(&self.session, kind, continuation_token).await
    }

    /// Fetch the complete authenticated YouTube Music playback history.
    pub async fn get_music_history(&self) -> Result<MusicHistory> {
        get_music_history(&self.session).await
    }

    /// Fetch YouTube Music Home Feed with dynamic shelves (`FEmusic_home`).
    pub async fn get_music_home(&self) -> Result<MusicHomeFeed> {
        get_music_home(&self.session).await
    }

    /// Fetch a continuation page of the YouTube Music Home Feed.
    pub async fn get_music_home_continuation(
        &self,
        continuation_token: &str,
    ) -> Result<MusicHomeFeed> {
        crate::endpoints::music::get_music_home_continuation(&self.session, continuation_token)
            .await
    }

    /// Fetch the first native typed page of a YouTube Music playlist.
    pub async fn get_music_playlist_page(&self, playlist_id: &str) -> Result<MusicPlaylistPage> {
        get_music_playlist_page(&self.session, playlist_id).await
    }

    /// Fetch a continuation page of a YouTube Music playlist.
    pub async fn get_music_playlist_continuation(
        &self,
        continuation_token: &str,
        is_collaborative: bool,
    ) -> Result<MusicPlaylistPage> {
        get_music_playlist_continuation(&self.session, continuation_token, is_collaborative).await
    }

    /// Fetch YouTube Music playlist details and the native initial track window.
    pub async fn get_music_playlist_details(
        &self,
        playlist_id: &str,
    ) -> Result<crate::models::music::MusicPlaylistView> {
        crate::endpoints::music::get_music_playlist_details(&self.session, playlist_id).await
    }

    /// Fetch the main YouTube Home Feed (`FEwhat_to_watch`).
    pub async fn get_home_feed(&self, params: Option<&str>) -> Result<HomeFeed> {
        get_home_feed(&self.session, params).await
    }

    /// Fetch continuation page of the YouTube Home Feed.
    pub async fn get_home_feed_continuation(&self, continuation_token: &str) -> Result<HomeFeed> {
        get_home_feed_continuation(&self.session, continuation_token).await
    }

    /// Fetch YouTube Trending Feed (`FEtrending`).
    pub async fn get_trending(&self, tab_params: Option<&str>) -> Result<TrendingFeed> {
        get_trending(&self.session, tab_params).await
    }

    /// Fetch videos for a specific hashtag (`FEhashtag`).
    pub async fn get_hashtag_feed(&self, tag: &str) -> Result<HashtagFeed> {
        get_hashtag_feed(&self.session, tag).await
    }

    /// Fetch the Courses browse destination (`FEcourses_destination`).
    pub async fn get_courses(&self) -> Result<BrowseFeed> {
        get_browse_feed(&self.session, "FEcourses_destination").await
    }

    /// Fetch the subscriptions browse destination (`FEsubscriptions`).
    pub async fn get_subscriptions_feed(&self) -> Result<BrowseFeed> {
        get_browse_feed(&self.session, "FEsubscriptions").await
    }

    /// Fetch the subscribed channels browse destination (`FEchannels`).
    pub async fn get_channels_feed(&self) -> Result<BrowseFeed> {
        get_browse_feed(&self.session, "FEchannels").await
    }

    /// Fetch the authenticated playlist aggregation destination (`FEplaylist_aggregation`).
    pub async fn get_playlists(&self) -> Result<BrowseFeed> {
        get_browse_feed(&self.session, "FEplaylist_aggregation").await
    }

    /// Resolve a YouTube URL to its InnerTube navigation endpoint.
    pub async fn resolve_url(&self, url: &str) -> Result<NavigationEndpointNode> {
        resolve_url(&self.session, url).await
    }

    /// Fetch a Community Post detail page.
    pub async fn get_post(
        &self,
        post_id: &str,
        channel_id: &str,
    ) -> Result<CommunityPostsResponse> {
        get_post(&self.session, post_id, channel_id).await
    }

    /// Fetch comments attached to a Community Post.
    pub async fn get_post_comments(
        &self,
        post_id: &str,
        channel_id: &str,
        sort: PostCommentSort,
    ) -> Result<CommentsResult> {
        get_post_comments(&self.session, post_id, channel_id, sort).await
    }

    /// Request an attestation challenge for a BotGuard-compatible engagement flow.
    pub async fn get_attestation_challenge(
        &self,
        engagement_type: &str,
        ids: Option<serde_json::Value>,
    ) -> Result<serde_json::Value> {
        get_attestation_challenge(&self.session, engagement_type, ids).await
    }

    /// Fetch the YouTube Guide navigation menu (/guide endpoint).
    pub async fn get_guide(&self) -> Result<GuideResponse> {
        get_guide(&self.session).await
    }

    /// Fetch a batch of live chat messages using a live chat continuation token.
    pub async fn get_live_chat(&self, continuation_token: &str) -> Result<LiveChatResponse> {
        get_live_chat(&self.session, continuation_token).await
    }

    /// Extract live chat continuation token from a live stream video ID.
    pub async fn get_live_chat_token(&self, video_id: &str) -> Result<Option<String>> {
        let next_resp = self
            .session
            .post_innertube(
                "/next",
                serde_json::json!({
                    "videoId": video_id,
                }),
            )
            .await?;
        let raw: serde_json::Value = next_resp.json().await?;
        Ok(extract_live_chat_continuation_token(&raw))
    }

    /// Request an OAuth2 device and user code for Google TV authentication.
    pub async fn request_oauth_code(&self) -> Result<(OAuth2ClientID, DeviceAndUserCode)> {
        let client = OAuth2::get_client_id(&self.session.http_client).await?;
        let code =
            OAuth2::get_device_and_user_code(&self.session.http_client, &client.client_id).await?;
        Ok((client, code))
    }

    /// Poll for OAuth2 access tokens after user authorizes on `https://www.google.com/device`.
    pub async fn poll_oauth_token(
        &self,
        client: &OAuth2ClientID,
        code: &DeviceAndUserCode,
    ) -> Result<OAuth2Tokens> {
        OAuth2::poll_for_access_token(
            &self.session.http_client,
            client,
            &code.device_code,
            code.interval,
        )
        .await
    }

    /// Like a YouTube video (`POST /like/like`).
    pub async fn like(&self, video_id: &str) -> Result<ActionResult> {
        Actions::like(&self.session, video_id).await
    }

    /// Dislike a YouTube video (`POST /like/dislike`).
    pub async fn dislike(&self, video_id: &str) -> Result<ActionResult> {
        Actions::dislike(&self.session, video_id).await
    }

    /// Remove like/dislike rating from a video (`POST /like/removelike`).
    pub async fn remove_rating(&self, video_id: &str) -> Result<ActionResult> {
        Actions::remove_rating(&self.session, video_id).await
    }

    /// Subscribe to YouTube channels (`POST /subscription/subscribe`).
    pub async fn subscribe(&self, channel_ids: &[&str]) -> Result<ActionResult> {
        Actions::subscribe(&self.session, channel_ids).await
    }

    /// Unsubscribe from YouTube channels (`POST /subscription/unsubscribe`).
    pub async fn unsubscribe(&self, channel_ids: &[&str]) -> Result<ActionResult> {
        Actions::unsubscribe(&self.session, channel_ids).await
    }

    /// Create a new YouTube playlist (`POST /playlist/create`).
    pub async fn create_playlist(
        &self,
        title: &str,
        video_ids: Option<&[&str]>,
    ) -> Result<CreatePlaylistResult> {
        Actions::create_playlist(&self.session, title, video_ids).await
    }

    /// Create a new YouTube playlist with optional privacy status and description (`POST /playlist/create`).
    pub async fn create_playlist_with_options(
        &self,
        title: &str,
        video_ids: Option<&[&str]>,
        privacy_status: Option<PlaylistPrivacyStatus>,
        description: Option<&str>,
    ) -> Result<CreatePlaylistResult> {
        Actions::create_playlist_with_options(
            &self.session,
            title,
            video_ids,
            privacy_status,
            description,
        )
        .await
    }

    /// Delete a YouTube playlist (`POST /playlist/delete`).
    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<ActionResult> {
        Actions::delete_playlist(&self.session, playlist_id).await
    }

    /// Add videos to an existing playlist (`POST /browse/edit_playlist`).
    pub async fn add_to_playlist(
        &self,
        playlist_id: &str,
        video_ids: &[&str],
    ) -> Result<ActionResult> {
        Actions::add_to_playlist(&self.session, playlist_id, video_ids).await
    }

    /// Remove videos from an existing playlist (`POST /browse/edit_playlist`).
    pub async fn remove_from_playlist(
        &self,
        playlist_id: &str,
        set_video_ids: &[&str],
    ) -> Result<ActionResult> {
        Actions::remove_from_playlist(&self.session, playlist_id, set_video_ids).await
    }

    /// Create a top-level comment on a video (`POST /comment/create_comment`).
    pub async fn create_comment(
        &self,
        video_id: &str,
        comment_text: &str,
    ) -> Result<CreateCommentResult> {
        Actions::create_comment(&self.session, video_id, comment_text).await
    }

    /// Set the title / name of a playlist (`POST /browse/edit_playlist`).
    pub async fn set_playlist_name(&self, playlist_id: &str, name: &str) -> Result<ActionResult> {
        Actions::set_playlist_name(&self.session, playlist_id, name).await
    }

    /// Set the description of a playlist (`POST /browse/edit_playlist`).
    pub async fn set_playlist_description(
        &self,
        playlist_id: &str,
        description: &str,
    ) -> Result<ActionResult> {
        Actions::set_playlist_description(&self.session, playlist_id, description).await
    }

    /// Move a video to after another video in a playlist (`POST /browse/edit_playlist`).
    pub async fn move_playlist_video(
        &self,
        playlist_id: &str,
        set_video_id: &str,
        predecessor_set_video_id: &str,
    ) -> Result<ActionResult> {
        Actions::move_playlist_video(
            &self.session,
            playlist_id,
            set_video_id,
            predecessor_set_video_id,
        )
        .await
    }

    /// Add a playlist to the user's library (`POST /like/like`).
    pub async fn add_playlist_to_library(&self, playlist_id: &str) -> Result<ActionResult> {
        Actions::add_playlist_to_library(&self.session, playlist_id).await
    }

    /// Remove a playlist from the user's library (`POST /like/removelike`).
    pub async fn remove_playlist_from_library(&self, playlist_id: &str) -> Result<ActionResult> {
        Actions::remove_playlist_from_library(&self.session, playlist_id).await
    }

    /// Modify notification preferences for a channel (`POST /notification/modify_channel_preference`).
    pub async fn set_notification_preferences(
        &self,
        channel_id: &str,
        pref_type: NotificationPreferenceType,
    ) -> Result<ActionResult> {
        Actions::set_notification_preferences(&self.session, channel_id, pref_type).await
    }

    /// Fetch authenticated user watch history (`FEhistory`).
    pub async fn get_history(&self, continuation_token: Option<&str>) -> Result<HistoryFeed> {
        get_history(&self.session, continuation_token).await
    }

    /// Search authenticated user watch history (`History.search`).
    pub async fn search_history(&self, query: &str) -> Result<HistoryFeed> {
        search_history(&self.session, query).await
    }

    /// Pause authenticated user watch history recording (`History.pauseWatchHistory`).
    pub async fn pause_watch_history(&self) -> Result<bool> {
        pause_watch_history(&self.session).await
    }

    /// Resume authenticated user watch history recording (`History.resumeWatchHistory`).
    pub async fn resume_watch_history(&self) -> Result<bool> {
        resume_watch_history(&self.session).await
    }

    /// Clear all items from authenticated user watch history (`History.clearWatchHistory`).
    pub async fn clear_watch_history(&self) -> Result<bool> {
        clear_watch_history(&self.session).await
    }

    /// Remove a video from authenticated user watch history (`History.removeVideo`).
    pub async fn remove_from_history(&self, video_id: &str, pages_to_load: usize) -> Result<bool> {
        remove_history_video(&self.session, video_id, pages_to_load).await
    }

    /// Fetch authenticated user library (`FElibrary`).
    pub async fn get_library(&self) -> Result<LibraryFeed> {
        get_library(&self.session).await
    }

    /// Fetch account notifications.
    pub async fn get_notifications(&self) -> Result<AccountNotificationsResponse> {
        get_notifications(&self.session).await
    }

    /// Return the number shown by YouTube's unread-notifications indicator.
    pub async fn get_unseen_notifications_count(&self) -> Result<u64> {
        get_unseen_notifications_count(&self.session).await
    }

    /// Access YouTube Music manager (`client.music()`).
    pub fn music(&self) -> MusicManager<'_> {
        MusicManager::new(&self.session)
    }

    /// Access playlist manager (`client.playlist()`).
    pub fn playlist(&self) -> PlaylistManager<'_> {
        PlaylistManager::new(&self.session)
    }

    /// Access interaction and mutation manager (`client.interact()`).
    pub fn interact(&self) -> InteractionManager<'_> {
        InteractionManager::new(&self.session)
    }

    /// Access actions manager (`client.actions()`). Alias for `interact()`.
    pub fn actions(&self) -> InteractionManager<'_> {
        InteractionManager::new(&self.session)
    }

    /// Access account manager (`client.account()`).
    pub fn account(&self) -> AccountManager<'_> {
        AccountManager::new(&self.session)
    }

    /// Access YouTube Kids manager (`client.kids()`).
    pub fn kids(&self) -> KidsManager<'_> {
        KidsManager::new(&self.session)
    }

    /// Access YouTube Studio manager (`client.studio()`).
    pub fn studio(&self) -> crate::core::managers::StudioManager<'_> {
        crate::core::managers::StudioManager::new(&self.session)
    }
}
