import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { errText } from "../toast";
import type { BaseItemDto } from "../types";

/**
 * iOS PoC player shell (M26).
 *
 * Apple HIG Layout (updated 2026-09-09): full-screen content extends to the
 * screen edge; controls respect the safe area (Dynamic Island / home indicator)
 * and adapt to size classes, not to a fixed device size.
 *
 * This component owns only the item title and the time readout. The native
 * MPVUI surface is inserted below the WKWebView by `KinetoNative.swift`, and
 * commands travel through `window.webkit.messageHandlers.kinetoNative`.
 * Windows Player.tsx is untouched.
 */
type NativeStatus = { position?: number; duration?: number };
type KinetoWindow = Window & {
  webkit?: {
    messageHandlers?: Record<string, { postMessage: (message: unknown) => void }>;
  };
  __kinetoStatus?: NativeStatus;
};

const nativeWindow = () => window as KinetoWindow;

function postNative(message: Record<string, unknown>): boolean {
  const handler = nativeWindow().webkit?.messageHandlers?.kinetoNative;
  if (!handler) return false;
  handler.postMessage(message);
  return true;
}

function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const minutes = Math.floor(seconds / 60);
  const rest = Math.floor(seconds % 60).toString().padStart(2, "0");
  return `${minutes}:${rest}`;
}

export function IOSPlayer() {
  const [item, setItem] = useState<BaseItemDto | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const lastPosition = useRef(0);

  useEffect(() => {
    let alive = true;
    let attempts = 0;
    let ticks = 0;

    api
      .playerPending()
      .then(async (id) => {
        if (!alive || !id) return;
        const [loadedItem, stream] = await Promise.all([
          api.item(id),
          api.iosStreamUrl(id),
        ]);
        if (!alive) return;
        setItem(loadedItem);

        const message = {
          cmd: "open",
          url: stream.url,
          start: stream.startSeconds,
          subtitle: stream.subtitleUrl,
        };
        // Swift installs its WKScriptMessageHandler shortly after launch;
        // retry until it exists instead of dropping the open command.
        const send = () => {
          if (!alive) return;
          if (postNative(message)) return;
          if (attempts++ < 30) window.setTimeout(send, 200);
          else setErr("原生播放器未就绪");
        };
        send();
      })
      .catch((e) => alive && setErr(errText(e)));

    const timer = window.setInterval(() => {
      const status = nativeWindow().__kinetoStatus;
      if (!status || typeof status.position !== "number") return;
      lastPosition.current = status.position;
      setPosition(status.position);
      setDuration(typeof status.duration === "number" ? status.duration : 0);
      // 500ms tick * 10 = server progress every 5s (铁律 3).
      if (++ticks % 10 === 0) {
        void api.iosProgress(status.position).catch(() => {});
      }
    }, 500);

    return () => {
      alive = false;
      window.clearInterval(timer);
      postNative({ cmd: "stop" });
      if (lastPosition.current > 0) {
        void api.iosStopSession(lastPosition.current).catch(() => {});
      }
    };
  }, []);

  return (
    <div className="ios-player">
      <div className="ios-player-video" aria-hidden="true" />
      <header className="ios-player-top">
        <span className="ios-player-title">{item?.Name ?? "Kineto"}</span>
      </header>
      <footer className="ios-player-osc">
        {err ? (
          <span className="ios-player-error">{err}</span>
        ) : (
          <span>{formatTime(position)} / {formatTime(duration)}</span>
        )}
      </footer>
    </div>
  );
}
