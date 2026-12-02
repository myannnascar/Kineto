import { useEffect, useState } from "react";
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
 * The native MPVUI video layer will be hosted below this WebView by the
 * Swift side of the Xcode project. This component only owns the item title,
 * a status label and a full-screen OSC placeholder — Windows Player.tsx is
 * untouched.
 */
export function IOSPlayer() {
  const [item, setItem] = useState<BaseItemDto | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .playerPending()
      .then((id) => {
        if (!alive || !id) return;
        api
          .item(id)
          .then((it) => alive && setItem(it))
          .catch((e) => alive && setErr(`条目加载失败：${errText(e)}`));
      })
      .catch((e) => alive && setErr(errText(e)));
    return () => {
      alive = false;
    };
  }, []);

  return (
    <div className="ios-player">
      <div className="ios-player-video" aria-hidden="true" />
      <header className="ios-player-top">
        <span className="ios-player-title">{item?.Name ?? "Kineto"}</span>
      </header>
      <footer className="ios-player-osc">
        {err ? <span className="ios-player-error">{err}</span> : <span>播放器准备中</span>}
      </footer>
    </div>
  );
}
