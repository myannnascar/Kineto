import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type { BaseItemDto } from "../types";

function fmt(s: number): string {
  if (!isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = Math.floor(s % 60);
  return (h ? `${h}:${String(m).padStart(2, "0")}` : `${m}`) + `:${String(ss).padStart(2, "0")}`;
}

/**
 * Player window UI. The window itself is TRANSPARENT; the native mpv popup
 * sits directly below it (z-order) covering the whole client area, so these
 * bars are true translucent overlays composited ON TOP of the video.
 * The rAF `player_track` loop keeps the popup glued to this window's client
 * area (drag/resize/maximize follow at frame rate — fixes "floating video").
 */
function Player({ item }: { item: BaseItemDto }) {
  const seekDrag = useRef<number | null>(null);
  const hovering = useRef(false);
  const pausedRef = useRef(false);
  const [pos, setPos] = useState(0);
  const [dur, setDur] = useState(0);
  const [paused, setPaused] = useState(false);
  const [vol, setVol] = useState(100);
  const [idle, setIdle] = useState(false);
  pausedRef.current = paused;

  // Auto-hide chrome: fade out 3s after the last mouse/key activity; any
  // movement brings it back. Stays visible while paused or while hovering
  // the bars (never vanishes mid-seek-drag).
  useEffect(() => {
    let t = 0;
    const arm = () => {
      window.clearTimeout(t);
      t = window.setTimeout(() => {
        if (!pausedRef.current && !hovering.current) setIdle(true);
      }, 3000);
    };
    const wake = () => {
      setIdle(false);
      arm();
    };
    const over = (e: Event) => {
      if ((e.target as Element)?.closest?.(".player-head,.osc")) hovering.current = true;
      else hovering.current = false;
    };
    window.addEventListener("mousemove", wake);
    window.addEventListener("mousemove", over);
    window.addEventListener("keydown", wake);
    wake();
    return () => {
      window.clearTimeout(t);
      window.removeEventListener("mousemove", wake);
      window.removeEventListener("mousemove", over);
      window.removeEventListener("keydown", wake);
    };
  }, []);

  // Resuming playback re-arms the hide timer.
  useEffect(() => {
    if (!paused) {
      const t = setTimeout(() => {}, 0);
      clearTimeout(t);
      window.dispatchEvent(new Event("mousemove"));
    }
  }, [paused]);

  useEffect(() => {
    getCurrentWindow().setTitle(item.Name ?? "Kineto").catch(() => {});
    api.playerShowHost(true).catch(() => {});

    // Seed duration from the server (authoritative) so the total is never 0:00
    // even before/while mpv reports it.
    if (item.RunTimeTicks) setDur(item.RunTimeTicks / 1e7);

    const unListen = listen<{ name: string; value: string | null }>(
      "player-event",
      (e) => {
        const { name, value } = e.payload;
        if (name === "time-pos" && value) setPos(parseFloat(value));
        else if (name === "duration" && value) {
          const d = parseFloat(value);
          if (isFinite(d) && d > 0) setDur(d);
        } else if (name === "pause" && value != null) setPaused(value === "yes");
      },
    );

    // Property events fire once per change and playback starts before this
    // window mounts — backfill the current values or they stay 0:00 forever.
    api
      .playerGet("duration")
      .then((v) => {
        const d = v ? parseFloat(v) : NaN;
        if (isFinite(d) && d > 0) setDur(d);
      })
      .catch(() => {});
    api
      .playerGet("time-pos")
      .then((v) => {
        const p = v ? parseFloat(v) : NaN;
        if (isFinite(p)) setPos(p);
      })
      .catch(() => {});
    api
      .playerGet("pause")
      .then((v) => v != null && setPaused(v === "yes"))
      .catch(() => {});

    // Video-follow loop: rAF cadence, serialized (one invoke in flight max).
    // Never remove: it is the ONLY safe host-repositioning path (M2-12b).
    let alive = true;
    let busy = false;
    const tick = () => {
      if (!alive) return;
      if (busy) {
        requestAnimationFrame(tick);
        return;
      }
      busy = true;
      api
        .playerTrack()
        .catch(() => {})
        .finally(() => {
          busy = false;
          if (alive) requestAnimationFrame(tick);
        });
    };
    requestAnimationFrame(tick);

    return () => {
      alive = false;
      unListen.then((f) => f());
      // Window close cleanup (stop/hide/park) is handled Rust-side.
    };
  }, [item.Id]);

  return (
    <div
      className={idle ? "player-page idle" : "player-page"}
      onClick={(e) => {
        // Click on the video area toggles play/pause; bar clicks ignored.
        if ((e.target as Element).closest?.(".player-head,.osc")) return;
        api.playerSetPause(!paused).catch(() => {});
      }}
    >
      <div className="player-head">
        <button className="icon-btn" onClick={() => getCurrentWindow().close()}>
          ✕
        </button>
        <h2>{item.SeriesName ? `${item.SeriesName} — ${item.Name}` : item.Name}</h2>
      </div>

      <div className="osc">
        <button
          className="icon-btn"
          onClick={() => api.playerSetPause(!paused).catch(() => {})}
        >
          {paused ? "▶" : "⏸"}
        </button>
        <span className="time">{fmt(pos)}</span>
        <input
          className="seek"
          type="range"
          min={0}
          max={dur || 0}
          step={1}
          value={seekDrag.current ?? pos}
          onChange={(e) => {
            seekDrag.current = Number(e.target.value);
            setPos(Number(e.target.value));
          }}
          onPointerUp={() => {
            if (seekDrag.current != null) api.playerSeek(seekDrag.current).catch(() => {});
            seekDrag.current = null;
          }}
        />
        <span className="time">{fmt(dur)}</span>
        <span className="vol-ico">🔊</span>
        <input
          className="vol"
          type="range"
          min={0}
          max={100}
          value={vol}
          onChange={(e) => {
            setVol(Number(e.target.value));
            api.playerSetVolume(Number(e.target.value)).catch(() => {});
          }}
        />
      </div>
    </div>
  );
}

/** Root of the separate "player" window: follows player_open commands. */
export function PlayerWindow() {
  const [item, setItem] = useState<BaseItemDto | null>(null);

  useEffect(() => {
    // Transparent-window chain: CSS must not paint any opaque background on
    // html/body here, or the video popup below the window stays invisible.
    document.documentElement.classList.add("playerwin");
    let alive = true;
    const load = (id: string) =>
      api
        .item(id)
        .then((it) => alive && setItem(it))
        .catch(() => {});
    // Fresh window: Rust already started playback; pick up the pending item.
    api
      .playerPending()
      .then((id) => {
        if (id) load(id);
      })
      .catch(() => {});
    // Reused window: switch when a new item is opened.
    const un = listen<{ itemId: string }>("player-open", (e) => {
      if (alive) load(e.payload.itemId);
    });
    return () => {
      alive = false;
      un.then((f) => f());
    };
  }, []);

  if (!item) return <div className="player-page" />;
  return <Player key={item.Id} item={item} />;
}
