import { useEffect, useRef } from 'react';

interface AsciiFieldProps {
  paused: boolean;
  desktopSplit?: boolean;
}

const RAMP = ' .:-=+*#%@';
const RAW_LANES = [
  '/youtubei/v1/player',
  'sig=A1kP9xQ2m...n=vR8t',
  '/youtubei/v1/browse',
  '/youtubei/v1/next',
  '/youtubei/v1/search',
  'audio/mp4;codecs',
];
const RUST_LANES = [
  'StreamUrl(https)',
  'VideoInfo { formats }',
  'MusicArtist { tracks }',
  'LiveChat::SuperChat',
  'OAuth2Tokens { ok }',
  'TranscriptCue[..]',
];
const COMPACT_RAW_LANES = ['/player', '/browse', '/next', '/search'];
const COMPACT_RUST_LANES = ['StreamUrl', 'VideoInfo', 'MusicArtist', 'LiveChat'];

interface Palette {
  glyph1: string;
  glyph2: string;
  glyph3: string;
  glyph4: string;
  accentDeep: string;
  ink2: string;
  rule: string;
}

function readPalette(): Palette {
  const cs = getComputedStyle(document.documentElement);
  const get = (name: string, fallback: string) => cs.getPropertyValue(name).trim() || fallback;
  return {
    glyph1: get('--color-glyph-1', 'oklch(89% 0.025 254)'),
    glyph2: get('--color-glyph-2', 'oklch(81% 0.045 255)'),
    glyph3: get('--color-glyph-3', 'oklch(70% 0.085 256)'),
    glyph4: get('--color-glyph-4', 'oklch(60% 0.13 257)'),
    accentDeep: get('--color-accent-deep', 'oklch(43% 0.2 262)'),
    ink2: get('--color-ink-2', 'oklch(36% 0.022 260)'),
    rule: get('--color-rule', 'oklch(90% 0.009 252)'),
  };
}

export function AsciiField({ paused, desktopSplit = true }: AsciiFieldProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const pointerRef = useRef<{ x: number; y: number; active: boolean }>({
    x: -1,
    y: -1,
    active: false,
  });

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const cellW = 8;
    const cellH = 16;
    let width = 0;
    let height = 0;
    let cols = 0;
    let rows = 0;
    let rafId = 0;
    let lastDraw = 0;
    let tick = 0;
    let isVisible = true;
    const palette = readPalette();
    const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    const resize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      const rect = parent.getBoundingClientRect();
      width = Math.max(1, Math.floor(rect.width));
      height = Math.max(1, Math.floor(rect.height));
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = width * dpr;
      canvas.height = height * dpr;
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      cols = Math.ceil(width / cellW);
      rows = Math.ceil(height / cellH);
    };

    const drawFrame = (step: number) => {
      ctx.clearRect(0, 0, width, height);
      ctx.font = '12px "JetBrains Mono", ui-monospace, monospace';
      ctx.textBaseline = 'top';

      const startCol = desktopSplit ? Math.floor(cols * 0.48) : 0;
      const seamCol = desktopSplit ? Math.floor(cols * 0.69) : Math.floor(cols * 0.46);
      const compact = !desktopSplit || cols < 70;
      const rawPool = compact ? COMPACT_RAW_LANES : RAW_LANES;
      const rustPool = compact ? COMPACT_RUST_LANES : RUST_LANES;
      const ptr = pointerRef.current;

      for (let r = 0; r < rows; r++) {
        const laneIndex = Math.floor(r / 5);
        const isLaneRow = r % 5 === 2;

        for (let c = startCol; c < cols; c++) {
          const x = c * cellW;
          const y = r * cellH;

          // QuickJS label centered cleanly over the seam without colliding with vertical line
          if (r === 1 && c >= seamCol - 4 && c <= seamCol + 4) {
            if (c >= seamCol - 3 && c <= seamCol + 3) {
              const label = 'QuickJS';
              const ch = label[c - (seamCol - 3)];
              if (ch) {
                ctx.fillStyle = palette.ink2;
                ctx.fillText(ch, x, y);
              }
            }
            continue;
          }

          // Center QuickJS decipher seam
          if (c === seamCol) {
            ctx.fillStyle = isLaneRow ? palette.accentDeep : palette.rule;
            const seamChar = isLaneRow ? '┼' : '│';
            ctx.fillText(seamChar, x, y);
            continue;
          }

          // Typed data stream labels along horizontal lanes (no mid-string modulo wrap)
          if (isLaneRow && c < seamCol - 1 && c > startCol + 1) {
            const rawText = rawPool[laneIndex % rawPool.length];
            const availLeft = seamCol - startCol - 4;
            if (rawText.length <= availLeft) {
              const slack = Math.max(0, availLeft - rawText.length);
              const shift = slack > 0 ? Math.floor((Math.sin(step * 0.05 + laneIndex) + 1) * 0.5 * slack) : 0;
              const startX = startCol + 2 + shift;
              const rel = c - startX;
              if (rel >= 0 && rel < rawText.length) {
                ctx.fillStyle = palette.glyph4;
                ctx.fillText(rawText[rel], x, y);
                continue;
              }
            }
          }

          if (isLaneRow && c > seamCol + 2) {
            const rustText = rustPool[laneIndex % rustPool.length];
            const availRight = cols - seamCol - 4;
            const rel = c - seamCol - 3;
            if (rustText.length <= availRight && rel >= 0 && rel < rustText.length) {
              ctx.fillStyle = palette.accentDeep;
              ctx.fillText(rustText[rel], x, y);
              continue;
            }
          }

          // Noise wave per 8x16 cell
          const sideFactor = c < seamCol ? 1.15 : 0.65;
          const wave =
            Math.sin(c * 0.14 - step * 0.08 + r * 0.22) +
            Math.cos(r * 0.31 + step * 0.04) * 0.7;
          let energy = ((wave + 1.7) / 3.4) * sideFactor;

          if (ptr.active) {
            const dx = x - ptr.x;
            const dy = y - ptr.y;
            const dist = Math.hypot(dx, dy);
            if (dist < 110) {
              energy += (1 - dist / 110) * 0.65;
            }
          }

          if (desktopSplit) {
            const edgeFade = Math.min(1, (c - startCol) / 10);
            energy *= edgeFade;
          }

          if (energy < 0.28) continue;

          const idx = Math.min(RAMP.length - 1, Math.max(1, Math.floor(energy * (RAMP.length - 1))));
          const ch = RAMP[idx];
          if (ch === ' ') continue;

          if (energy > 0.85) {
            ctx.fillStyle = palette.accentDeep;
          } else if (energy > 0.68) {
            ctx.fillStyle = palette.glyph4;
          } else if (energy > 0.52) {
            ctx.fillStyle = palette.glyph3;
          } else if (energy > 0.38) {
            ctx.fillStyle = palette.glyph2;
          } else {
            ctx.fillStyle = palette.glyph1;
          }

          ctx.fillText(ch, x, y);
        }
      }
    };

    resize();
    drawFrame(0);

    const ro = new ResizeObserver(() => {
      resize();
      drawFrame(tick);
    });
    if (canvas.parentElement) {
      ro.observe(canvas.parentElement);
    }

    const io = new IntersectionObserver(
      (entries) => {
        isVisible = entries[0]?.isIntersecting ?? true;
      },
      { threshold: 0.05 }
    );
    io.observe(canvas);

    const handlePointerMove = (e: PointerEvent) => {
      const rect = canvas.getBoundingClientRect();
      pointerRef.current = {
        x: e.clientX - rect.left,
        y: e.clientY - rect.top,
        active: true,
      };
    };
    const handlePointerLeave = () => {
      pointerRef.current.active = false;
    };

    const host = canvas.closest('section') ?? canvas.parentElement;
    host?.addEventListener('pointermove', handlePointerMove as EventListener);
    host?.addEventListener('pointerleave', handlePointerLeave as EventListener);

    const loop = (now: number) => {
      if (!paused && !reduceMotion && isVisible) {
        if (now - lastDraw >= 33) {
          lastDraw = now;
          tick += 1;
          drawFrame(tick);
        }
      }
      rafId = requestAnimationFrame(loop);
    };

    if (!paused && !reduceMotion) {
      rafId = requestAnimationFrame(loop);
    }

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      io.disconnect();
      host?.removeEventListener('pointermove', handlePointerMove as EventListener);
      host?.removeEventListener('pointerleave', handlePointerLeave as EventListener);
    };
  }, [paused, desktopSplit]);

  return <canvas ref={canvasRef} aria-hidden="true" className="ascii-canvas" />;
}
