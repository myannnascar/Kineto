import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { BaseItemDto } from "../types";

function fmt(s: number): string {
  if (!isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = Math.floor(s % 60);
  return (h ? `${h}:${String(m).padStart(2, "0")}` : `${m}`) + `:${String(ss).padStart(2, "0")}`;
}

/** Full-screen play view. The video itself renders in a native child window
 *  (mpv); the transparent .video-host div just tells Rust where to place it. */
export function Player({ item, onBack }: { item: BaseItemDto; onBack: () => void }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const seekDrag = useRef<number | null>(null);
  const [pos, setPos] = useState(0);
  const [dur, setDur] = useState(0);
  const [paused, setPaused] = useState(false);
  const [vol, setVol] = useState(100);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    document.body.classList.add("playing"); // makes html bg transparent for the video band
    api.playerShowHost(true).catch(() => {});
    api
      .playerPlay(item.Id)
      .then((r) => setPos((r.positionTicks ?? 0) / 1e7))
      .catch((e) => setError(String(e)));

    const unListen = listen<{ name: string; value: string | null }>(
      "player-event",
      (e) => {
        if (!alive) return;
        const { name, value } = e.payload;
        if (name === "time-pos" && value) setPos(parseFloat(value));
        else if (name === "duration" && value) setDur(parseFloat(value));
        else if (name === "pause" && value != null) setPaused(value === "yes");
      },
    );

    // Report the transparent placeholder rect (CSS px → physical px).
    const report = () => {
      const el = hostRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      api
        .playerLayout(
          Math.round(r.left * dpr),
          Math.round(r.top * dpr),
          Math.round(r.width * dpr),
          Math.round(r.height * dpr),
        )
        .catch(() => {});
    };
    report();
    const timer = setInterval(report, 250);
    window.addEventListener("resize", report);

    return () => {
      alive = false;
      document.body.classList.remove("playing");
      clearInterval(timer);
      window.removeEventListener("resize", report);
      unListen.then((f) => f());
      api.playerShowHost(false).catch(() => {});
    };
  }, [item.Id]);

  function stop() {
    api.playerStop().catch(() => {});
    onBack();
  }

  return (
    <div className="player-page">
      <div className="player-head">
        <button className="icon-btn" onClick={stop}>
          ←
        </button>
        <h2>{item.SeriesName ? `${item.SeriesName} — ${item.Name}` : item.Name}</h2>
      </div>

      <div className="video-host" ref={hostRef}>
        {error && <div className="play-err">{error}</div>}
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
