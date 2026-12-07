import { useEffect, useState, type KeyboardEvent } from 'react';
import { Check, Copy, ExternalLink, FileCode } from 'lucide-react';
import { AsciiField } from './AsciiField';
import { renderHighlightedCode } from './highlight';

interface CrateStats {
  downloads: number;
  recentDownloads: number;
  releases: number;
  version: string;
}

interface CratesApiResponse {
  crate?: {
    downloads?: number;
    recent_downloads?: number;
    num_versions?: number;
    max_stable_version?: string;
    default_version?: string;
  };
}

interface DependentProject {
  id: string;
  name: string;
  description: string;
  repoUrl: string;
  crateUrl?: string;
  spec: string;
}

interface ReverseDepsApiResponse {
  versions?: Array<{
    crate?: string;
    num?: string;
    description?: string | null;
    repository?: string | null;
    homepage?: string | null;
    yanked?: boolean;
  }>;
}

const TAB_IDS = ['stream', 'music', 'channel', 'livechat', 'oauth', 'errors'] as const;
type TabId = (typeof TAB_IDS)[number];

const TAB_LABELS: Record<TabId, string> = {
  stream: 'Stream',
  music: 'Music',
  channel: 'Channel',
  livechat: 'Live chat',
  oauth: 'OAuth2',
  errors: 'Errors',
};

const CODE_SNIPPETS: Record<TabId, { file: string; title: string; code: string }> = {
  stream: {
    file: 'examples/download/download_audio.rs',
    title: 'Resolve an audio stream',
    code: `use innertube_rs::{Innertube, FormatFilter, FormatType, QualityPreference};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize the client and load the current player
    let yt = Innertube::new().await?;
    let video_id = "dQw4w9WgXcQ";

    // Resolve the highest-bitrate audio-only stream
    let filter = FormatFilter {
        format_type: FormatType::AudioOnly,
        quality: QualityPreference::Highest,
        container: None,
    };

    let stream_url = yt.get_stream_url(video_id, &filter).await?;
    println!("Direct HTTPS Stream URL: {}", stream_url);

    Ok(())
}`,
  },
  music: {
    file: 'examples/music/get_music_artist.rs',
    title: 'Read a YouTube Music artist',
    code: `use innertube_rs::Innertube;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Fetch the artist profile, releases, and top tracks
    let artist = yt.get_music_artist("UC_x5XG1OV2P6uZZ5FSM9Ttw").await?;
    println!("Artist: {} (Subscribers: {:?})", artist.name, artist.subscribers);

    for song in artist.top_songs {
        println!(" - Track: {} [{:?}]", song.title, song.duration);
    }

    Ok(())
}`,
  },
  channel: {
    file: 'examples/channel/get_community_posts.rs',
    title: 'Read channel community posts',
    code: `use innertube_rs::Innertube;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Fetch community posts, poll choices, and images
    let response = yt.get_channel_community("UCX6OQ3DkcsbYNE6H8uQQuVA", None).await?;
    for post in response.posts {
        println!("Post by {}: {}", post.author_name, post.content);
        if let Some(poll) = post.poll {
            println!("  Poll choices: {:?}", poll.choices);
        }
    }

    Ok(())
}`,
  },
  livechat: {
    file: 'examples/live/test_live_chat.rs',
    title: 'Poll live chat messages',
    code: `use innertube_rs::{Innertube, LiveChatMessage};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    let next = yt.get_watch_next("live_stream_video_id").await?;
    if let Some(token) = next.live_chat_continuation_token {
        let chat = yt.get_live_chat(&token).await?;
        for msg in chat.messages {
            match msg {
                LiveChatMessage::Text(t) => println!("[{}] {}", t.author_name, t.message),
                LiveChatMessage::SuperChat(s) => println!("SuperChat {}: {:?}", s.purchase_amount_text, s.message),
                _ => {}
            }
        }
    }

    Ok(())
}`,
  },
  oauth: {
    file: 'examples/auth/test_oauth_flow.rs',
    title: 'Sign in with the OAuth2 device flow',
    code: `use innertube_rs::Innertube;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yt = Innertube::new().await?;

    // Request a user code for google.com/device
    let code = yt.request_oauth_code().await?;
    println!("Visit: {} -> Enter: {}", code.verification_url, code.user_code);

    // Poll until the user authorizes the device
    let tokens = yt.poll_oauth_tokens(&code.device_code, code.interval).await?;
    println!("Access Token: {}", tokens.access_token);

    Ok(())
}`,
  },
  errors: {
    file: 'src/error.rs',
    title: 'Handle network, auth, and API errors',
    code: `use innertube_rs::{Innertube, InnertubeError, SessionOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = SessionOptions {
        po_token: std::env::var("INNERTUBE_PO_TOKEN").ok(),
        cookie: std::env::var("INNERTUBE_COOKIE").ok(),
        ..Default::default()
    };
    let yt = Innertube::with_options(options).await?;

    match yt.get_video_info("dQw4w9WgXcQ").await {
        Ok(info) => {
            if let Some(details) = info.video_details {
                println!("Loaded: {}", details.title);
            }
        }
        Err(InnertubeError::Network(err)) => eprintln!("Retryable HTTP error: {err}"),
        Err(InnertubeError::AuthenticationRequired(msg)) => eprintln!("BotGuard or sign-in required: {msg}"),
        Err(InnertubeError::Restricted(msg)) => eprintln!("Region or age restriction: {msg}"),
        Err(InnertubeError::Api { status, message }) => eprintln!("YouTube API {status}: {message}"),
        Err(InnertubeError::Player(msg)) => eprintln!("Decipher failed: {msg}"),
        Err(err) => eprintln!("Other error: {err}"),
    }

    Ok(())
}`,
  },
};

const RESILIENCE_NOTES = [
  {
    title: 'Clear error categories',
    body: 'Separates network drops, sign-in checks, regional blocks, decipher failures, and API errors so callers can retry selectively.',
  },
  {
    title: 'IP and BotGuard blocks',
    body: 'Falls back across YouTube player clients automatically, with optional proof-of-origin tokens and browser cookies when challenged.',
  },
  {
    title: 'Schema drift safety',
    body: 'Skips unfamiliar YouTube layouts without crashing, and treats optional response fields safely when upstream formats shift.',
  },
];

const RUNTIME_ROWS = [
  { label: 'Signature transforms', value: 'Embedded QuickJS' },
  { label: 'HTTP client', value: 'reqwest + HTTP/2' },
  { label: 'Async runtime', value: 'Tokio' },
  { label: 'External sidecars', value: 'None' },
];

const API_ROWS = [
  { area: 'Video', ops: 'Metadata + streams', returns: 'Video info + formats', example: 'get_video_info' },
  { area: 'Discovery', ops: 'Search + suggestions + feeds', returns: 'Search + feed models', example: 'search_with_filters' },
  { area: 'Music', ops: 'Search + browse + lyrics', returns: 'Music models', example: 'get_music_artist' },
  { area: 'Community', ops: 'Channels + posts + comments', returns: 'Channel + post models', example: 'get_channel_videos' },
  { area: 'Playlists', ops: 'Read + create + edit', returns: 'Playlist models', example: 'get_playlist' },
  { area: 'Live + text', ops: 'Chat + transcripts', returns: 'Messages + timed text', example: 'get_live_chat' },
  { area: 'Account', ops: 'History + library + actions', returns: 'Feeds + action results', example: 'get_history' },
];

const OPERATIONS = [
  {
    title: 'Stream URL resolution',
    body: 'Select audio or video formats, resolve ciphered URLs, and apply signature and n-token transforms through embedded QuickJS.',
    file: 'src/core/player.rs',
  },
  {
    title: 'Discovery endpoints',
    body: 'Run filtered search, request suggestions, and browse home, trending, hashtag, subscription, channel, and playlist feeds.',
    file: 'src/endpoints/search.rs + feed.rs',
  },
  {
    title: 'Music endpoints',
    body: 'Search music, read artist profiles, browse releases and charts, and retrieve synchronized lyrics.',
    file: 'src/endpoints/music.rs',
  },
  {
    title: 'Channels, comments & live chat',
    body: 'Read videos, Shorts, posts, polls, comments, replies, live chat messages, and Super Chats through continuation tokens.',
    file: 'src/endpoints/channel.rs + live_chat.rs',
  },
  {
    title: 'Authenticated reads and writes',
    body: 'Read history, library, and notifications; rate videos, subscribe, comment, and create or edit playlists.',
    file: 'src/core/actions.rs',
  },
  {
    title: 'Transcripts & Manifests',
    body: 'Read timed transcripts, export SRT or WebVTT, and parse DASH MPD and HLS M3U8 manifests.',
    file: 'src/endpoints/transcript.rs',
  },
];

const ADVANTAGES = [
  {
    title: 'Zero external runtimes',
    body: 'Ship one native binary with no Node.js sidecar, Python runtime, or yt-dlp subprocess.',
    span: 'bento-tile--wide bento-tile--lead',
  },
  {
    title: 'In-memory deciphering',
    body: 'Run YouTube player scripts and n-token transforms directly inside embedded QuickJS.',
    span: 'bento-tile--narrow',
  },
  {
    title: 'Typed Rust models',
    body: 'Parse polymorphic InnerTube responses into strongly typed serde structs instead of raw JSON.',
    span: 'bento-tile--narrow',
  },
  {
    title: 'Native async HTTP/2',
    body: 'Built on Tokio and reqwest with rustls TLS, cookie handling, and oversized header support.',
    span: 'bento-tile--wide',
  },
];

const BENCHMARK_ROWS = [
  { metric: 'Binary size (Windows x64)', innertube: '10.3\u00A0MB', ytdlp: '22.5\u00A0MB', delta: '2.2x smaller' },
  { metric: 'CLI cold start (--help)', innertube: '31\u00A0ms', ytdlp: '1.84\u00A0s', delta: '59x faster' },
  { metric: 'Video metadata JSON', innertube: '1.17\u00A0s', ytdlp: '3.11\u00A0s', delta: '2.7x faster' },
  { metric: 'Audio stream URL', innertube: '1.16\u00A0s', ytdlp: '2.91\u00A0s', delta: '2.5x faster' },
];

const INITIAL_DEPENDENTS: DependentProject[] = [
  {
    id: 'noctune',
    name: 'Noctune',
    description: 'Lightweight desktop music player for YouTube playback without a browser.',
    repoUrl: 'https://github.com/caya8205-2/noctune',
    spec: 'Desktop app',
  },
  {
    id: 'goosemusic',
    name: 'goosemusic',
    description: 'Music player with YouTube search, local playback, and OS media controls.',
    repoUrl: 'https://github.com/GooseOb/music_plr',
    crateUrl: 'https://crates.io/crates/goosemusic',
    spec: 'v1.7.4',
  },
  {
    id: 'gtmd',
    name: 'gtmd',
    description: 'Background audio daemon (library and binary) with YouTube feature support.',
    repoUrl: 'https://github.com/craftty-org/gtm',
    crateUrl: 'https://crates.io/crates/gtmd',
    spec: 'v0.2.98',
  },
];

export default function App() {
  const [activeTab, setActiveTab] = useState<TabId>('stream');
  const [copiedCommand, setCopiedCommand] = useState<'add' | 'install' | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);
  const [fieldPaused, setFieldPaused] = useState(false);
  const [crateStats, setCrateStats] = useState<CrateStats | null>(null);
  const [dependents, setDependents] = useState<DependentProject[]>(INITIAL_DEPENDENTS);

  useEffect(() => {
    const controller = new AbortController();
    fetch('https://crates.io/api/v1/crates/innertube-rs', {
      signal: controller.signal,
    })
      .then((res) => (res.ok ? (res.json() as Promise<CratesApiResponse>) : null))
      .then((data) => {
        const crate = data?.crate;
        if (!crate || typeof crate.downloads !== 'number') return;
        setCrateStats({
          downloads: crate.downloads,
          recentDownloads: typeof crate.recent_downloads === 'number' ? crate.recent_downloads : 0,
          releases: typeof crate.num_versions === 'number' ? crate.num_versions : 0,
          version: crate.max_stable_version || crate.default_version || '0.12.1',
        });
      })
      .catch(() => {
        // Keep static fallback when offline or blocked
      });

    fetch('https://crates.io/api/v1/crates/innertube-rs/reverse_dependencies', {
      signal: controller.signal,
    })
      .then((res) => (res.ok ? (res.json() as Promise<ReverseDepsApiResponse>) : null))
      .then((data) => {
        const versions = data?.versions;
        if (!Array.isArray(versions) || versions.length === 0) return;

        const merged = INITIAL_DEPENDENTS.map((item) => ({ ...item }));
        const indexById = new Map(merged.map((item, idx) => [item.id, idx]));

        for (const v of versions) {
          if (v.yanked || !v.crate) continue;
          const id = v.crate.toLowerCase();
          const existingIdx = indexById.get(id);
          if (existingIdx !== undefined) {
            if (v.num) {
              merged[existingIdx].spec = `v${v.num}`;
            }
          } else {
            const url = v.repository || v.homepage || `https://crates.io/crates/${v.crate}`;
            indexById.set(id, merged.length);
            merged.push({
              id,
              name: v.crate,
              description: v.description?.trim() || 'Rust crate depending on innertube-rs.',
              repoUrl: url,
              crateUrl: `https://crates.io/crates/${v.crate}`,
              spec: v.num ? `v${v.num}` : 'Crate',
            });
          }
        }
        setDependents(merged);
      })
      .catch(() => {
        // Keep seeded dependents when offline or blocked
      });

    return () => controller.abort();
  }, []);

  const versionLabel = crateStats?.version ?? '0.12.1';

  const handleCopyCommand = (command: 'add' | 'install') => {
    navigator.clipboard.writeText(`cargo ${command} innertube-rs`);
    setCopiedCommand(command);
    setTimeout(() => setCopiedCommand(null), 2000);
  };

  const handleCopyCode = () => {
    navigator.clipboard.writeText(CODE_SNIPPETS[activeTab].code);
    setCopiedCode(true);
    setTimeout(() => setCopiedCode(false), 2000);
  };

  const handleTabKeyDown = (e: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
    e.preventDefault();
    const nextIndex =
      e.key === 'ArrowRight'
        ? (index + 1) % TAB_IDS.length
        : (index - 1 + TAB_IDS.length) % TAB_IDS.length;
    setActiveTab(TAB_IDS[nextIndex]);
  };

  return (
    <div>
      <a className="skip-link" href="#main">
        Skip to content
      </a>

      <header className="slab-nav">
        <div className="container slab-nav__inner">
          <div className="slab-brand">
            <a href="#main" className="slab-wordmark">
              / innertube-rs
            </a>
            <span className="slab-version">
              v0.13.0
            </span>
          </div>

          <nav className="slab-links" aria-label="Primary">
            <a
              href="https://crates.io/crates/innertube-rs"
              target="_blank"
              rel="noopener noreferrer"
              className="slab-link"
            >
              crates.io
            </a>
            <a
              href="https://deepwiki.com/caya8205-2/innertube-rs"
              target="_blank"
              rel="noopener noreferrer"
              className="slab-link inline-flex items-center gap-1"
            >
              <span>DeepWiki</span>
              <ExternalLink size={16} aria-hidden="true" />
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

      <main id="main">
        <section className="hero-counter">
          <div className="hero-field-layer">
            <AsciiField paused={fieldPaused} desktopSplit />
          </div>
          <div className="hero-field-scrim" aria-hidden="true" />

          <div className="container hero-grid">
            <div className="hero-copy">
              <h1>Rust client for YouTube’s InnerTube API.</h1>
              <p className="lead">
                Resolve YouTube streams, music, feeds, live chat, and OAuth2 in native Rust.
              </p>

              <div className="cut counter-box">
                <div className="counter-row">
                  <div className="counter-cmd">
                    <span className="counter-prompt" aria-hidden="true">$</span>
                    <code className="select-all">cargo add innertube-rs</code>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleCopyCommand('add')}
                    aria-label="Copy library dependency command"
                    className="key key--quiet"
                  >
                    {copiedCommand === 'add' ? 'Copied' : 'Copy'}
                  </button>
                </div>

                <div className="counter-row">
                  <div className="counter-cmd">
                    <span className="counter-prompt" aria-hidden="true">$</span>
                    <code className="select-all">cargo install innertube-rs</code>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleCopyCommand('install')}
                    aria-label="Copy binary install command"
                    className="key key--quiet"
                  >
                    {copiedCommand === 'install' ? 'Copied' : 'Copy'}
                  </button>
                </div>
              </div>

              <div className="hero-actions">
                <a href="./guide/" className="key key--primary">
                  Get started
                </a>
                <a
                  href="https://deepwiki.com/caya8205-2/innertube-rs"
                  target="_blank"
                  rel="noopener noreferrer"
                  className="key key--quiet"
                >
                  <span>API documentation</span>
                  <ExternalLink size={16} aria-hidden="true" />
                </a>
              </div>

              <p className="hero-note">
                No Node.js or Python subprocess. MIT licensed.
              </p>
            </div>

            <div className="hero-field-meta">
              <div className="field-mobile-box cut">
                <AsciiField paused={fieldPaused} desktopSplit={false} />
              </div>

              <div className="field-caption-bar cut--sm">
                <code className="field-caption-code">/youtubei/v1 + QuickJS to Rust</code>
                <button
                  type="button"
                  className="field-toggle"
                  onClick={() => setFieldPaused((prev) => !prev)}
                >
                  {fieldPaused ? 'Play field' : 'Pause field'}
                </button>
              </div>
            </div>
          </div>
        </section>

        <section className="section-why">
          <div className="container">
            <div className="section-head">
              <h2>Why innertube-rs</h2>
              <p className="lead">One native binary instead of Node.js sidecars or yt-dlp subprocesses.</p>
            </div>

            <div className="why-bento">
              {ADVANTAGES.map((item) => (
                <article key={item.title} className={`cut bento-tile ${item.span}`}>
                  <h3>{item.title}</h3>
                  <p>{item.body}</p>
                </article>
              ))}
            </div>

            <div className="bench-block">
              <div className="bench-head">
                <h3>Local benchmark</h3>
                <p>
                  Median of 3 to 5 runs on Windows x64 (video <code>dQw4w9WgXcQ</code>, release binary vs standalone <code>yt-dlp 2026.10.26</code>). Network latency varies by region.
                </p>
              </div>

              <table className="bench-table">
                <thead>
                  <tr>
                    <th scope="col">Measurement</th>
                    <th scope="col">innertube-rs</th>
                    <th scope="col">yt-dlp</th>
                    <th scope="col">Difference</th>
                  </tr>
                </thead>
                <tbody>
                  {BENCHMARK_ROWS.map((row) => (
                    <tr key={row.metric}>
                      <td data-label="Measurement">{row.metric}</td>
                      <td data-label="innertube-rs" className="num bench-highlight">
                        {row.innertube}
                      </td>
                      <td data-label="yt-dlp" className="num">
                        {row.ytdlp}
                      </td>
                      <td data-label="Difference" className="num bench-delta">
                        {row.delta}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>

        <section className="section-workbench">
          <div className="container">
            <div className="workbench-head">
              <div className="workbench-head__copy">
                <h2>Start with the Rust client</h2>
                <p className="lead">{CODE_SNIPPETS[activeTab].title}</p>
              </div>

              <div className="workbench-tabs-wrap">
                <div className="key-tray" role="tablist" aria-label="Working examples">
                  {TAB_IDS.map((tab, index) => (
                    <button
                      key={tab}
                      id={`tab-${tab}`}
                      type="button"
                      role="tab"
                      aria-selected={activeTab === tab}
                      aria-controls="workbench-panel"
                      tabIndex={activeTab === tab ? 0 : -1}
                      onClick={() => setActiveTab(tab)}
                      onKeyDown={(e) => handleTabKeyDown(e, index)}
                      className="key-tab"
                    >
                      {TAB_LABELS[tab]}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div
              id="workbench-panel"
              role="tabpanel"
              aria-labelledby={`tab-${activeTab}`}
              className="cut graphite-showcase"
            >
              <div className="graphite-showcase__bar">
                <div className="graphite-showcase__meta">
                  <FileCode size={16} className="graphite-showcase__icon" aria-hidden="true" />
                  <code className="graphite-showcase__file" title={CODE_SNIPPETS[activeTab].file}>
                    {CODE_SNIPPETS[activeTab].file}
                  </code>
                </div>

                <button
                  type="button"
                  onClick={handleCopyCode}
                  className="key key--graphite"
                >
                  {copiedCode ? (
                    <>
                      <Check size={16} aria-hidden="true" />
                      <span>Copied</span>
                    </>
                  ) : (
                    <>
                      <Copy size={16} aria-hidden="true" />
                      <span>Copy code</span>
                    </>
                  )}
                </button>
              </div>

              <pre className="graphite-showcase__pre">
                <code>{renderHighlightedCode(CODE_SNIPPETS[activeTab].code)}</code>
              </pre>
            </div>

            <div className="resilience-strip">
              {RESILIENCE_NOTES.map((note) => (
                <article key={note.title} className="resilience-item">
                  <h3>{note.title}</h3>
                  <p>{note.body}</p>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section className="section-runtime">
          <div className="container runtime-grid">
            <div className="runtime-head">
              <h2>Runtime model</h2>
              <p className="lead">
                One Rust process handles HTTP requests, response parsing, and player-script transforms.
              </p>
            </div>

            <dl className="runtime-list">
              {RUNTIME_ROWS.map((row) => (
                <div key={row.label} className="runtime-row">
                  <dt>{row.label}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
          </div>
        </section>

        <section className="section-coverage">
          <div className="container">
            <div className="section-head">
              <h2>API coverage</h2>
              <p className="lead">Seven endpoint groups returning typed Rust models.</p>
            </div>

            <table className="api-table">
              <thead>
                <tr>
                  <th scope="col">Area</th>
                  <th scope="col">Operations</th>
                  <th scope="col">Returns</th>
                  <th scope="col">Example</th>
                </tr>
              </thead>
              <tbody>
                {API_ROWS.map((row) => (
                  <tr key={row.area}>
                    <td data-label="Area">{row.area}</td>
                    <td data-label="Operations" className="api-table__op">
                      {row.ops}
                    </td>
                    <td data-label="Returns">{row.returns}</td>
                    <td data-label="Example" className="api-table__code">
                      <code>{row.example}</code>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="section-operations">
          <div className="container">
            <div className="section-head">
              <h2>Supported operations</h2>
              <p className="lead">Six endpoint and player modules compiled into one crate.</p>
            </div>

            <div className="ops-index">
              {OPERATIONS.map((op) => (
                <article key={op.title} className="ops-item">
                  <div className="ops-item__body">
                    <h3>{op.title}</h3>
                    <p>{op.body}</p>
                  </div>
                  <code className="ops-item__ref">{op.file}</code>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section className="section-dependents">
          <div className="container">
            <div className="section-head">
              <h2>Built with innertube-rs</h2>
              <p className="lead">Apps and crates depending on innertube-rs.</p>
            </div>

            <ul className="dependents-list">
              {dependents.map((item) => (
                <li key={item.id} className="dependent-row">
                  <div className="dependent-name">
                    <h3>{item.name}</h3>
                    <span className="dependent-spec">{item.spec}</span>
                  </div>
                  <p className="dependent-desc">{item.description}</p>
                  <div className="dependent-links">
                    <a
                      href={item.repoUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="slab-link inline-flex items-center gap-1"
                    >
                      <span>GitHub</span>
                      <ExternalLink size={16} aria-hidden="true" />
                    </a>
                    {item.crateUrl ? (
                      <a
                        href={item.crateUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="slab-link"
                      >
                        crates.io
                      </a>
                    ) : null}
                  </div>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section className="section-disclaimer">
          <div className="container disclaimer-grid">
            <div className="disclaimer-head">
              <h2>Disclaimer</h2>
            </div>
            <div className="disclaimer-body">
              <p>
                innertube-rs is an independent open-source project and is not affiliated with, endorsed by, or sponsored by YouTube or Google LLC. YouTube and related marks belong to their respective owners.
              </p>
              <p>
                This client interacts with YouTube’s undocumented InnerTube API, which may change without notice. You are responsible for complying with YouTube’s Terms of Service and applicable copyright laws when using this library or CLI.
              </p>
            </div>
          </div>
        </section>

        <section className="section-close">
          <div className="container close-grid">
            <div className="close-head">
              <h2>Available on crates.io</h2>
              <p className="lead">Published as a Rust library crate and standalone CLI binary.</p>
              {crateStats ? (
                <dl className="crate-stats">
                  <div>
                    <dt>Total downloads</dt>
                    <dd className="num">{crateStats.downloads.toLocaleString('en-US')}</dd>
                  </div>
                  <div>
                    <dt>Last 90 days</dt>
                    <dd className="num">{crateStats.recentDownloads.toLocaleString('en-US')}</dd>
                  </div>
                  <div>
                    <dt>Releases</dt>
                    <dd className="num">{crateStats.releases.toLocaleString('en-US')}</dd>
                  </div>
                </dl>
              ) : null}
            </div>

            <div className="close-action">
              <a
                href="https://crates.io/crates/innertube-rs"
                target="_blank"
                rel="noopener noreferrer"
                className="key"
              >
                <span>Open on crates.io</span>
                <ExternalLink size={16} aria-hidden="true" />
              </a>
            </div>
          </div>
        </section>
      </main>

      <footer className="colophon-footer">
        <div className="container colophon-footer__inner">
          <div className="colophon-meta">
            <span className="colophon-wordmark">/ innertube-rs</span>
            <span>v{versionLabel}</span>
            <span>MIT License</span>
          </div>

          <a href="#main" className="slab-link">
            Back to top
          </a>
        </div>
      </footer>
    </div>
  );
}
