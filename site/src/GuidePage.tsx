import { useEffect, useState } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  ExternalLink,
  FileCode,
  Terminal,
} from 'lucide-react';
import { renderHighlightedCode } from './highlight';

type ChapterId =
  | 'quickstart'
  | 'streams'
  | 'discovery'
  | 'music-live'
  | 'cli'
  | 'auth-errors';

interface ChapterMeta {
  id: ChapterId;
  label: string;
  summary: string;
}

const CHAPTERS: ChapterMeta[] = [
  {
    id: 'quickstart',
    label: 'Quickstart',
    summary:
      'Add innertube-rs and Tokio to Cargo.toml, bootstrap a client once, and run your first metadata and stream lookup.',
  },
  {
    id: 'streams',
    label: 'Streams and formats',
    summary:
      'Select audio, video, or muxed tracks with format filters, inspect bitrate and codecs, or stream bytes directly.',
  },
  {
    id: 'discovery',
    label: 'Search and browse',
    summary:
      'Query YouTube with typed filters, paginate with continuation tokens, and load channels, playlists, and chapters.',
  },
  {
    id: 'music-live',
    label: 'Music, live chat, and transcripts',
    summary:
      'Browse YouTube Music albums and artist pages, export timed captions to SRT or VTT, and poll live stream chat.',
  },
  {
    id: 'cli',
    label: 'CLI reference',
    summary:
      'Use the standalone innertube binary for JSON metadata lookups, stream URLs, playlist extraction, and downloads.',
  },
  {
    id: 'auth-errors',
    label: 'Auth and error handling',
    summary:
      'Configure cookies, proof-of-origin tokens, or OAuth2 device sign-in, and match structured errors for safe retries.',
  },
];

const CHAPTER_IDS = new Set<string>(CHAPTERS.map((chapter) => chapter.id));

function readChapterFromHash(): ChapterId {
  if (typeof window === 'undefined') {
    return 'quickstart';
  }
  const raw = window.location.hash.replace(/^#/, '');
  return CHAPTER_IDS.has(raw) ? (raw as ChapterId) : 'quickstart';
}

const INSTALL_SNIPPET = `# Add the library crate and Tokio runtime to your project
cargo add innertube-rs tokio --features tokio/full

# Or install the standalone CLI binary globally
cargo install innertube-rs`;

const QUICKSTART_MAIN_SNIPPET = `use innertube_rs::{FormatFilter, FormatType, Innertube, QualityPreference};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize the InnerTube client and embedded QuickJS decipherer once
    let yt = Innertube::new().await?;
    let video_id = "dQw4w9WgXcQ";

    // 1. Fetch video metadata and streaming formats
    let info = yt.get_video_info(video_id).await?;
    if let Some(details) = info.video_details {
        println!("Title: {}", details.title);
        println!("Author: {} ({}s)", details.author, details.length_seconds);
    }

    // 2. Resolve the highest-bitrate audio-only HTTPS stream URL
    let filter = FormatFilter {
        format_type: FormatType::AudioOnly,
        quality: QualityPreference::Highest,
        container: None,
    };

    let stream_url = yt.get_stream_url(video_id, &filter).await?;
    println!("Stream URL: {}", stream_url);

    Ok(())
}`;

const CLONE_CLIENT_SNIPPET = `// Share a single initialized client across tasks without re-fetching player JS
let worker_client = yt.clone();
tokio::spawn(async move {
    let _info = worker_client.get_video_info("rfscVS0vtbw").await;
});`;

const STREAMS_SNIPPET = `use innertube_rs::{FormatFilter, FormatType, Innertube, QualityPreference};
use tokio::io::AsyncWriteExt;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;
    let video_id = "dQw4w9WgXcQ";

    // Inspect the matched format metadata along with its deciphered URL
    let audio_filter = FormatFilter {
        format_type: FormatType::AudioOnly,
        quality: QualityPreference::Highest,
        container: Some("mp4".to_string()),
    };
    let audio = yt.get_streaming_data(video_id, &audio_filter).await?;
    println!("itag={} mime={} bitrate={}", audio.itag, audio.mime_type, audio.bitrate);

    // Or match a combined audio+video format and download the response body
    let muxed_filter = FormatFilter {
        format_type: FormatType::AudioVideo,
        quality: QualityPreference::Highest,
        container: None,
    };
    let mut response = yt.download(video_id, &muxed_filter).await?;
    let mut file = tokio::fs::File::create("video.mp4").await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
    }

    Ok(())
}`;

const SEARCH_FILTERS_SNIPPET = `use innertube_rs::{
    DurationFilter, Innertube, SearchFilters, SearchResultItem, SearchTypeFilter, UploadDateFilter,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    let filters = SearchFilters {
        search_type: Some(SearchTypeFilter::Video),
        upload_date: Some(UploadDateFilter::Month),
        duration: Some(DurationFilter::ThreeToTwentyMins),
        ..Default::default()
    };

    // Page 1 with filters
    let page1 = yt.search_with_filters("rust async", Some(&filters), None).await?;
    for item in &page1.items {
        if let SearchResultItem::Video(v) = item {
            println!("{} ({})", v.title, v.video_id);
        }
    }

    // Page 2 using the returned continuation token
    if let Some(token) = page1.continuation_token.as_deref() {
        let page2 = yt.search("rust async", Some(token)).await?;
        println!("Loaded {} more results", page2.items.len());
    }

    Ok(())
}`;

const BROWSE_ENTITIES_SNIPPET = `use innertube_rs::Innertube;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Resolve a channel by handle or UC... ID, plus its recent uploads and Shorts
    let channel = yt.get_channel("@RickAstleyYT").await?;
    let videos = yt.get_channel_videos(&channel.id, None).await?;
    let shorts = yt.get_channel_shorts(&channel.id, None).await?;
    println!("{}: {} videos, {} shorts", channel.name, videos.videos.len(), shorts.shorts.len());

    // Fetch playlist tracks and watch-next recommendations or chapters
    let playlist = yt.get_playlist("PLlaN88a7y2_plecYoJxeQNnWiiN01LUcZ").await?;
    let next = yt.get_watch_next("rfscVS0vtbw").await?;
    println!("{} ({} tracks, {} chapters)", playlist.title, playlist.videos.len(), next.chapters.len());

    Ok(())
}`;

const MUSIC_TRANSCRIPT_SNIPPET = `use innertube_rs::{Innertube, MusicSearchFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Search YouTube Music songs and load an artist or album page
    let songs = yt.search_music("never gonna give you up", Some(MusicSearchFilter::Songs)).await?;
    println!("Matched {} songs", songs.songs.len());

    if let Some(first) = songs.songs.first() {
        let lyrics = yt.get_music_lyrics(&first.video_id).await?;
        println!("Lyrics chars: {}", lyrics.lyrics_text.len());
    }

    // Fetch timed captions and export as SubRip (.srt) or WebVTT (.vtt)
    let transcript = yt.get_transcript("rfscVS0vtbw", Some("en")).await?;
    let _srt = transcript.to_srt();
    let _vtt = transcript.to_vtt();
    println!("Plain text lines: {}", transcript.to_plain_text().lines().count());

    Ok(())
}`;

const LIVE_CHAT_SNIPPET = `use innertube_rs::{Innertube, LiveChatMessage};
use tokio::time::{Duration, sleep};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    if let Some(mut token) = yt.get_live_chat_token("LIVE_VIDEO_ID").await? {
        loop {
            let batch = yt.get_live_chat(&token).await?;
            for msg in batch.messages {
                match msg {
                    LiveChatMessage::Text(text) => println!("{}", text.message),
                    LiveChatMessage::SuperChat(sc) => println!("SuperChat: {}", sc.purchase_amount_text),
                    LiveChatMessage::Membership(mem) => println!("Member event: {:?}", mem.header_subtext),
                    LiveChatMessage::System(note) => println!("System: {note}"),
                }
            }

            let Some(next_token) = batch.continuation_token else { break };
            token = next_token;
            sleep(Duration::from_millis(batch.poll_timeout_ms.max(1000))).await;
        }
    }

    Ok(())
}`;

const CLI_EXAMPLES_SNIPPET = `# Fetch structured video metadata JSON
innertube info dQw4w9WgXcQ

# Resolve a stream URL using a specific format and quality preset
innertube stream dQw4w9WgXcQ --format mp3 --quality best

# Search videos and cap the JSON array length
innertube search "rust async runtime" --limit 5

# Inspect playlist entries as JSON
innertube playlist PLlaN88a7y2_plecYoJxeQNnWiiN01LUcZ --limit 25

# Download separate or combined audio and video files
innertube download dQw4w9WgXcQ --output-audio track.m4a
innertube download dQw4w9WgXcQ --output-video clip.mp4 --format mp4`;

const AUTH_ERRORS_SNIPPET = `use innertube_rs::{Innertube, InnertubeError, SessionOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Pass optional cookies, proof-of-origin tokens, or client presets
    let options = SessionOptions {
        po_token: std::env::var("INNERTUBE_PO_TOKEN").ok(),
        cookie: std::env::var("INNERTUBE_COOKIES").ok(),
        lang: Some("en".to_string()),
        location: Some("US".to_string()),
        ..Default::default()
    };
    let yt = Innertube::with_options(options).await?;

    match yt.get_video_info("dQw4w9WgXcQ").await {
        Ok(info) => {
            if let Some(details) = info.video_details {
                println!("Loaded: {}", details.title);
            }
        }
        Err(InnertubeError::Network(err)) => eprintln!("Retryable transport failure: {err}"),
        Err(InnertubeError::AuthenticationRequired(msg)) => eprintln!("Needs login or token: {msg}"),
        Err(InnertubeError::Restricted(msg)) => eprintln!("Region or age restriction: {msg}"),
        Err(InnertubeError::Api { status, message }) => eprintln!("YouTube API {status}: {message}"),
        Err(InnertubeError::Player(msg)) => eprintln!("Signature decipher failed: {msg}"),
        Err(err) => eprintln!("Unexpected error: {err}"),
    }

    Ok(())
}`;

const OAUTH_DEVICE_SNIPPET = `use innertube_rs::Innertube;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Request a TV device code and display it to the user
    let (client, code) = yt.request_oauth_code().await?;
    println!("Open {} and enter code: {}", code.verification_url, code.user_code);

    // Poll until authorization completes and save or reuse the returned tokens
    let tokens = yt.poll_oauth_token(&client, &code).await?;
    println!("Signed in, token expires at epoch {}", tokens.expiry_date);

    Ok(())
}`;

interface CodeBlockProps {
  id: string;
  label: string;
  code: string;
  language: 'rust' | 'shell';
  copiedId: string | null;
  onCopy: (id: string, text: string) => void;
}

function CodeBlock({ id, label, code, language, copiedId, onCopy }: CodeBlockProps) {
  const Icon = language === 'shell' ? Terminal : FileCode;
  return (
    <div className="cut graphite-showcase">
      <div className="graphite-showcase__bar">
        <div className="graphite-showcase__meta">
          <Icon size={16} className="graphite-showcase__icon" aria-hidden="true" />
          <code className="graphite-showcase__file">{label}</code>
        </div>
        <button
          type="button"
          onClick={() => onCopy(id, code)}
          className="key key--graphite"
        >
          {copiedId === id ? (
            <>
              <Check size={16} aria-hidden="true" />
              <span>Copied</span>
            </>
          ) : (
            <>
              <Copy size={16} aria-hidden="true" />
              <span>Copy</span>
            </>
          )}
        </button>
      </div>
      <pre className="graphite-showcase__pre">
        <code>{language === 'rust' ? renderHighlightedCode(code) : code}</code>
      </pre>
    </div>
  );
}

export default function GuidePage() {
  const [activeChapter, setActiveChapter] = useState<ChapterId>(readChapterFromHash);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    const onHashChange = () => {
      setActiveChapter(readChapterFromHash());
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, []);

  const selectChapter = (id: ChapterId) => {
    setActiveChapter(id);
    if (window.location.hash !== `#${id}`) {
      window.history.pushState(null, '', `#${id}`);
    }
    window.scrollTo({ top: 0, behavior: 'smooth' });
  };

  const handleCopy = (id: string, text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 2000);
  };

  const activeIndex = CHAPTERS.findIndex((chapter) => chapter.id === activeChapter);
  const currentMeta = CHAPTERS[activeIndex] ?? CHAPTERS[0];
  const prevChapter = activeIndex > 0 ? CHAPTERS[activeIndex - 1] : null;
  const nextChapter = activeIndex < CHAPTERS.length - 1 ? CHAPTERS[activeIndex + 1] : null;

  return (
    <div id="top">
      <a className="skip-link" href="#main">
        Skip to content
      </a>

      <header className="slab-nav">
        <div className="container slab-nav__inner">
          <div className="slab-brand">
            <a href="../" className="slab-wordmark">
              / innertube-rs
            </a>
            <span className="slab-version">Guide</span>
          </div>

          <nav className="slab-links" aria-label="Primary">
            <a href="../" className="slab-link">
              <ArrowLeft size={14} aria-hidden="true" />
              <span>Overview</span>
            </a>
            <a
              href="https://deepwiki.com/caya8205-2/innertube-rs"
              target="_blank"
              rel="noopener noreferrer"
              className="slab-link"
            >
              <span>DeepWiki</span>
              <ExternalLink size={14} aria-hidden="true" />
            </a>
            <a
              href="https://github.com/caya8205-2/innertube-rs"
              target="_blank"
              rel="noopener noreferrer"
              className="slab-link"
            >
              GitHub
            </a>
          </nav>
        </div>
      </header>

      <main id="main" className="guide-shell">
        <div className="container guide-layout">
          <aside className="guide-toc" aria-label="Guide chapters">
            <ul className="guide-toc__list">
              {CHAPTERS.map((chapter, idx) => {
                const isActive = chapter.id === activeChapter;
                return (
                  <li key={chapter.id}>
                    <button
                      type="button"
                      onClick={() => selectChapter(chapter.id)}
                      aria-current={isActive ? 'page' : undefined}
                      className={`guide-toc__btn${isActive ? ' guide-toc__btn--active' : ''}`}
                    >
                      <span>{`${idx + 1}. ${chapter.label}`}</span>
                    </button>
                  </li>
                );
              })}
            </ul>

            <div className="guide-toc__ext">
              <a
                href="https://deepwiki.com/caya8205-2/innertube-rs"
                target="_blank"
                rel="noopener noreferrer"
                className="guide-toc__ext-link"
              >
                <span>Full API docs</span>
                <ExternalLink size={14} aria-hidden="true" />
              </a>
            </div>
          </aside>

          <div className="guide-content">
            <div className="guide-intro">
              <h1>{currentMeta.label}</h1>
              <p className="lead">{currentMeta.summary}</p>
            </div>

            {activeChapter === 'quickstart' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Install the crate and async runtime</h2>
                    <p>
                      Use Cargo to add the library alongside Tokio, or install the standalone binary to query YouTube directly from your terminal.
                    </p>
                  </div>

                  <CodeBlock
                    id="install"
                    label="Terminal"
                    code={INSTALL_SNIPPET}
                    language="shell"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Your first request</h2>
                    <p>
                      Create an asynchronous client, inspect video details, and resolve a playable HTTPS stream URL in one pass.
                    </p>
                  </div>

                  <CodeBlock
                    id="quickstart-main"
                    label="src/main.rs"
                    code={QUICKSTART_MAIN_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />

                  <div className="guide-note">
                    <h3>Reuse one client across tasks</h3>
                    <p>
                      Initializing the client fetches YouTube session data and compiles the embedded JavaScript decipher engine once. Cloning the client shares internal session state cheaply via reference counting, so reuse it instead of constructing a fresh instance per request.
                    </p>
                  </div>

                  <CodeBlock
                    id="clone-client"
                    label="Cloning across Tokio tasks"
                    code={CLONE_CLIENT_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>
              </>
            )}

            {activeChapter === 'streams' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Choose the right stream helper</h2>
                    <p>
                      Every media lookup shares a single format filter controlling track type, quality preference, and optional container extension.
                    </p>
                  </div>

                  <table className="api-table guide-table">
                    <thead>
                      <tr>
                        <th>Method</th>
                        <th>Returns</th>
                        <th>When to use</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr>
                        <td data-label="Method">
                          <code>get_stream_url</code>
                        </td>
                        <td data-label="Returns">
                          <code>String</code>
                        </td>
                        <td data-label="When to use">
                          Handing a playable HTTPS URL directly to an audio engine or external player.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Method">
                          <code>get_streaming_data</code>
                        </td>
                        <td data-label="Returns">
                          <code>StreamingFormat</code>
                        </td>
                        <td data-label="When to use">
                          Inspecting <code>itag</code>, MIME type, codec, bitrate, or byte size alongside the URL.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Method">
                          <code>download</code>
                        </td>
                        <td data-label="Returns">
                          <code>reqwest::Response</code>
                        </td>
                        <td data-label="When to use">
                          Streaming raw response chunks incrementally to disk with Tokio file I/O.
                        </td>
                      </tr>
                    </tbody>
                  </table>
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Format filters and byte downloads</h2>
                    <p>
                      Filter formats by audio-only, video-only, combined audio and video, or any stream, then pick highest or lowest quality.
                    </p>
                  </div>

                  <CodeBlock
                    id="streams-example"
                    label="src/streams.rs"
                    code={STREAMS_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />

                  <div className="guide-note">
                    <h3>Automatic URL deciphering</h3>
                    <p>
                      Protected signature ciphers and throttle parameters are resolved in-process with the bundled QuickJS runtime before any stream URL is returned, so downloads run at full CDN speed without external JavaScript binaries.
                    </p>
                  </div>
                </section>
              </>
            )}

            {activeChapter === 'discovery' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Filtered search and pagination</h2>
                    <p>
                      Narrow queries by result type, upload window, duration bucket, or playback features, then follow continuation tokens for the next page.
                    </p>
                  </div>

                  <CodeBlock
                    id="search-filters"
                    label="src/search.rs"
                    code={SEARCH_FILTERS_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Channels, playlists, and chapters</h2>
                    <p>
                      Accept either channel handles or channel IDs, load playlist tracklists, and read timed chapters from watch-next metadata.
                    </p>
                  </div>

                  <CodeBlock
                    id="browse-entities"
                    label="src/browse.rs"
                    code={BROWSE_ENTITIES_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>
              </>
            )}

            {activeChapter === 'music-live' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>YouTube Music and timed transcripts</h2>
                    <p>
                      Query music-specific search tabs for songs, albums, or artists, pull lyrics, and export video captions to SubRip or WebVTT.
                    </p>
                  </div>

                  <CodeBlock
                    id="music-transcript"
                    label="src/music_and_captions.rs"
                    code={MUSIC_TRANSCRIPT_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Polling live stream chat</h2>
                    <p>
                      Extract the initial chat continuation token from a live broadcast ID, then poll batches while honoring the server timeout interval.
                    </p>
                  </div>

                  <CodeBlock
                    id="live-chat"
                    label="src/live_chat.rs"
                    code={LIVE_CHAT_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>
              </>
            )}

            {activeChapter === 'cli' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Subcommands</h2>
                    <p>
                      Every command accepts raw video IDs, playlist IDs, or full YouTube URLs and prints structured JSON to standard output.
                    </p>
                  </div>

                  <table className="api-table guide-table">
                    <thead>
                      <tr>
                        <th>Command</th>
                        <th>Arguments</th>
                        <th>Output</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr>
                        <td data-label="Command">
                          <code>innertube info</code>
                        </td>
                        <td data-label="Arguments">
                          <code>&lt;id_or_url&gt;</code>
                        </td>
                        <td data-label="Output">
                          Full player metadata JSON including formats and captions.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Command">
                          <code>innertube stream</code>
                        </td>
                        <td data-label="Arguments">
                          <code>&lt;id_or_url&gt;</code>
                        </td>
                        <td data-label="Output">
                          Deciphered audio and video stream URLs with bitrate metadata.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Command">
                          <code>innertube search</code>
                        </td>
                        <td data-label="Arguments">
                          <code>&lt;query&gt;</code>
                        </td>
                        <td data-label="Output">
                          JSON array of video results up to the requested limit.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Command">
                          <code>innertube playlist</code>
                        </td>
                        <td data-label="Arguments">
                          <code>&lt;playlist_id_or_url&gt;</code>
                        </td>
                        <td data-label="Output">
                          Playlist title and paginated track list as JSON.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Command">
                          <code>innertube download</code>
                        </td>
                        <td data-label="Arguments">
                          <code>&lt;id_or_url&gt;</code>
                        </td>
                        <td data-label="Output">
                          Saves audio or video streams to disk via output flags.
                        </td>
                      </tr>
                    </tbody>
                  </table>
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Flags and environment variables</h2>
                    <p>
                      Pass session tokens on the command line or set them once in environment variables for repeated runs.
                    </p>
                  </div>

                  <table className="api-table guide-table">
                    <thead>
                      <tr>
                        <th>Option</th>
                        <th>Environment variable</th>
                        <th>Purpose</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr>
                        <td data-label="Option">
                          <code>--format, -f</code>
                        </td>
                        <td data-label="Environment variable">None</td>
                        <td data-label="Purpose">
                          Target container extension such as <code>mp3</code>, <code>m4a</code>, or <code>mp4</code>.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Option">
                          <code>--quality, -q</code>
                        </td>
                        <td data-label="Environment variable">None</td>
                        <td data-label="Purpose">
                          Select <code>best</code> or <code>lowest</code> stream quality.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Option">
                          <code>--limit, -l, -n</code>
                        </td>
                        <td data-label="Environment variable">None</td>
                        <td data-label="Purpose">
                          Cap search or playlist items returned (default 10).
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Option">
                          <code>--client</code>
                        </td>
                        <td data-label="Environment variable">
                          <code>INNERTUBE_CLIENT</code>
                        </td>
                        <td data-label="Purpose">
                          Override InnerTube client identity such as <code>WEB</code> or <code>ANDROID</code>.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Option">
                          <code>--po-token, --pot</code>
                        </td>
                        <td data-label="Environment variable">
                          <code>INNERTUBE_PO_TOKEN</code> / <code>POT</code>
                        </td>
                        <td data-label="Purpose">
                          Attach a proof-of-origin token for challenged playback requests.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Option">
                          <code>--cookies, --cookie</code>
                        </td>
                        <td data-label="Environment variable">
                          <code>INNERTUBE_COOKIES</code>
                        </td>
                        <td data-label="Purpose">
                          Supply browser cookie strings or Netscape cookie file paths.
                        </td>
                      </tr>
                    </tbody>
                  </table>

                  <CodeBlock
                    id="cli-examples"
                    label="Shell examples"
                    code={CLI_EXAMPLES_SNIPPET}
                    language="shell"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>
              </>
            )}

            {activeChapter === 'auth-errors' && (
              <>
                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Session options and OAuth2 device flow</h2>
                    <p>
                      Supply cookies and proof-of-origin tokens up front for restricted endpoints, or authenticate interactively via TV device verification.
                    </p>
                  </div>

                  <CodeBlock
                    id="auth-errors"
                    label="src/error_handling.rs"
                    code={AUTH_ERRORS_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />

                  <CodeBlock
                    id="oauth-device"
                    label="src/oauth.rs"
                    code={OAUTH_DEVICE_SNIPPET}
                    language="rust"
                    copiedId={copiedId}
                    onCopy={handleCopy}
                  />
                </section>

                <section className="guide-section">
                  <div className="guide-section__head">
                    <h2>Recovering from failures</h2>
                    <p>
                      Match the structured error enum to separate transient network drops from permanent content blocks.
                    </p>
                  </div>

                  <table className="api-table guide-table">
                    <thead>
                      <tr>
                        <th>Error variant</th>
                        <th>Cause</th>
                        <th>Recommended action</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr>
                        <td data-label="Error variant">
                          <code>Network</code>
                        </td>
                        <td data-label="Cause">
                          DNS, TLS, timeout, or transient HTTP transport drop.
                        </td>
                        <td data-label="Recommended action">
                          Retry with exponential backoff.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Error variant">
                          <code>AuthenticationRequired</code>
                        </td>
                        <td data-label="Cause">
                          YouTube sign-in check, IP challenge, or expired credentials.
                        </td>
                        <td data-label="Recommended action">
                          Provide fresh cookies, a proof-of-origin token, or OAuth2 tokens.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Error variant">
                          <code>Restricted</code>
                        </td>
                        <td data-label="Cause">
                          Age gate, region lock, or private video unavailability.
                        </td>
                        <td data-label="Recommended action">
                          Stop retrying unless signed in with an eligible account.
                        </td>
                      </tr>
                      <tr>
                        <td data-label="Error variant">
                          <code>Api</code> / <code>Player</code>
                        </td>
                        <td data-label="Cause">
                          Upstream status rejection or updated player signature script.
                        </td>
                        <td data-label="Recommended action">
                          Log status details or rebuild client to fetch the latest player script.
                        </td>
                      </tr>
                    </tbody>
                  </table>
                </section>

                <section className="guide-section">
                  <div className="cut guide-next">
                    <div className="guide-next__copy">
                      <h2>Ready for the full API reference?</h2>
                      <p>
                        Explore every parser node, typed endpoint response, playlist mutation, and YouTube Music module indexed on DeepWiki.
                      </p>
                    </div>
                    <div className="guide-next__actions">
                      <a
                        href="https://deepwiki.com/caya8205-2/innertube-rs"
                        target="_blank"
                        rel="noopener noreferrer"
                        className="key key--primary"
                      >
                        <span>API documentation</span>
                        <ExternalLink size={16} aria-hidden="true" />
                      </a>
                      <a
                        href="https://crates.io/crates/innertube-rs"
                        target="_blank"
                        rel="noopener noreferrer"
                        className="key key--quiet"
                      >
                        <span>Open on crates.io</span>
                        <ExternalLink size={16} aria-hidden="true" />
                      </a>
                    </div>
                  </div>
                </section>
              </>
            )}

            <nav className="guide-pager" aria-label="Chapter navigation">
              <div>
                {prevChapter && (
                  <button
                    type="button"
                    onClick={() => selectChapter(prevChapter.id)}
                    className="guide-pager__btn"
                  >
                    <span className="guide-pager__label">Previous chapter</span>
                    <span className="guide-pager__title">
                      <ArrowLeft size={16} aria-hidden="true" />
                      <span>{prevChapter.label}</span>
                    </span>
                  </button>
                )}
              </div>

              <div>
                {nextChapter && (
                  <button
                    type="button"
                    onClick={() => selectChapter(nextChapter.id)}
                    className="guide-pager__btn guide-pager__btn--next"
                  >
                    <span className="guide-pager__label">Next chapter</span>
                    <span className="guide-pager__title">
                      <span>{nextChapter.label}</span>
                      <ArrowRight size={16} aria-hidden="true" />
                    </span>
                  </button>
                )}
              </div>
            </nav>
          </div>
        </div>
      </main>

      <footer className="colophon-footer">
        <div className="container colophon-footer__inner">
          <div className="colophon-meta">
            <span className="colophon-wordmark">/ innertube-rs</span>
            <span>MIT License</span>
          </div>

          <div className="guide-footer-links">
            <a href="../" className="slab-link">
              Overview
            </a>
            <a href="#top" className="slab-link">
              Back to top
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
