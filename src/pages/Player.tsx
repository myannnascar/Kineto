import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  currentMonitor,
  getCurrentWindow,
  PhysicalPosition,
  PhysicalSize,
} from "@tauri-apps/api/window";
import { api } from "../api";
import { errText } from "../toast";
import type { AudioTrackChoice, BaseItemDto, SubAdj, SubtitleTrackChoice } from "../types";
import {
  IconAudio,
  IconClose,
  IconExpand,
  IconMax,
  IconMinus,
  IconMute,
  IconNext,
  IconPause,
  IconPip,
  IconPlay,
  IconPrev,
  IconRestore,
  IconSliders,
  IconStats,
  IconSparkle,
  IconSubs,
  IconVolume,
} from "../components/icons";

function fmt(s: number): string {
  if (!isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = Math.floor(s % 60);
  return (h ? `${h}:${String(m).padStart(2, "0")}` : `${m}`) + `:${String(ss).padStart(2, "0")}`;
}

function fmtRate(bps: number): string {
  if (bps >= 1048576) return `${(bps / 1048576).toFixed(1)} MiB/s`;
  if (bps >= 1024) return `${Math.round(bps / 1024)} KiB/s`;
  return `${Math.round(bps)} B/s`;
}

// 统计面板字段提取（Rust player_stats 已将 mpv 哨兵值洗成 null）：统一「—」。
const strOf = (v: unknown): string => (typeof v === "string" && v ? v : "—");
// 编解码器短名：去掉 mpv 描述串尾部的 “(英文全称)” 后缀。
const codecShort = (v: unknown): string => strOf(v).split(" (")[0];
const objOf = (v: unknown): Record<string, unknown> =>
  v && typeof v === "object" ? (v as Record<string, unknown>) : {};
const numOf = (v: unknown, d: number): string =>
  typeof v === "number" && isFinite(v) ? v.toFixed(d) : "—";
// codec 字段用 mpv 预置描述串（如 "H.265 / HEVC (High Efficiency Video
// Coding)"，实测节点叶子子属性读不到），直显即可。
const dimOf = (v: unknown): string => {
  const o = v as { w?: number; h?: number } | null;
  return o?.w && o?.h ? `${o.w}×${o.h}` : "—";
};
// 轨道码率（真正有意义的视频/音频码率）：优先容器头 video/audio-bitrate，
// 没有则取 demuxer 自己按流算的 demuxer-cache-state.ts-per-stream.bitrate。
// 两者单位都是 bit/s → 按 Mbps/Kbps 显示（播放器惯例）。
const bitrateOf = (s: Record<string, unknown>, kind: string): string => {
  let v: number | null = null;
  const direct = s[`${kind}-bitrate`];
  if (typeof direct === "number" && direct > 0) v = direct;
  if (v == null) {
    const ts = objOf(s["demuxer-cache-state"])["ts-per-stream"];
    if (Array.isArray(ts)) {
      const t = ts.map(objOf).find((x) => x.type === kind);
      if (typeof t?.bitrate === "number" && t.bitrate > 0) v = t.bitrate;
    }
  }
  if (v == null) return "—";
  return v >= 1e6 ? `${(v / 1e6).toFixed(2)} Mbps` : `${Math.round(v / 1e3)} Kbps`;
};
// vf/af：node 数组→滤镜名串；无滤镜显「无」。将来 anime4K/插帧等插件挂上即自动出现在这里。
const filtersOf = (v: unknown): string => {
  if (Array.isArray(v)) return v.map((f) => String(objOf(f).name ?? "?")).join(" · ") || "无";
  if (typeof v === "string" && v) return v;
  return "无";
};
// 帧率（M4.6 补帧硬指标）：源帧率（服务器权威，退容器头）+ 滤镜链输出实测
// （estimated-vf-fps）。补帧生效时输出≈源 2× → 「23.98 → 47.95 · 补帧」。
const fpsOf = (
  s: Record<string, unknown>,
  vDto?: { AverageFrameRate?: number | null; RealFrameRate?: number | null },
): string => {
  const src =
    vDto?.AverageFrameRate ||
    vDto?.RealFrameRate ||
    (typeof s["container-fps"] === "number" ? (s["container-fps"] as number) : null);
  const out = typeof s["estimated-vf-fps"] === "number" ? (s["estimated-vf-fps"] as number) : null;
  const base = src != null ? src.toFixed(2) : "—";
  if (src == null) return out != null ? out.toFixed(2) : "—";
  if (out == null) return base;
  const r = out / src;
  if (r > 1.5) return `${base} → ${out.toFixed(2)} · 补帧`;
  // 输出≈源帧率时不刷箭头（关掉补帧后不显 29.97 → 29.97 这种噪声）；
  // 明显偏低（卡帧/丢帧）仍显出来方便诊断。
  if (r < 0.9 || r > 1.1) return `${base} → ${out.toFixed(2)}`;
  return base;
};

const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];
// 用户参考图（2026-11-24）：倍速钮直接显示当前速度数字（1.0×）。
const fmtSpd = (v: number) => (v % 1 === 0 ? v.toFixed(1) : String(v)) + "×";
type MenuId = "audio" | "sub" | "subadj" | "speed" | "settings" | "stats";

// M3-5 声道输出（mpv audio-channels；立体声/单声道 = 强制下混，耳机/双扬场景）。
const CHANNELS: [string, string][] = [
  ["auto", "自动（源声道）"],
  ["stereo", "立体声"],
  ["mono", "单声道"],
  ["5.1", "5.1"],
  ["7.1", "7.1"],
];

// mpv audio-channels 出厂值是 "auto-safe"（自动探设备），种子读回它而非 "auto"。
const chansSel = (v: string, chans: string) =>
  chans === v || (v === "auto" && (chans === "auto-safe" || chans === "auto"));

// M3-4 复位用的默认值（与 Rust SubAdj::default 保持一致）。
const SUB_ADJ_DEFAULTS: SubAdj = {
  delayMs: 0,
  fontSize: 55,
  // mpv sub-pos：0=顶 100=底（实测默认 100）；旧值 10 把字幕压到画面顶。
  pos: 100,
  color: "#FFFFFF",
  borderColor: "#FF000000",
  backColor: "#A0000000",
};

// 色板：v = 直接交给 mpv 的色串。实测只认 #RRGGBB / #AARRGGBB（FF=不透明，
// 00=全透明）；"name|alpha" 会被 set_property_string 拒（-9）。
// css = 色块显示色（"none" = 斜线空色块）。
type Swatch = { v: string; css: string; name: string };
const SUB_TEXT_COLORS: Swatch[] = [
  { v: "#FFFFFF", css: "#ffffff", name: "白" },
  { v: "#FFE000", css: "#ffe000", name: "黄" },
  { v: "#7CFC00", css: "#7cfc00", name: "绿" },
  { v: "#00E5FF", css: "#00e5ff", name: "青" },
  { v: "#5B9BFF", css: "#5b9bff", name: "蓝" },
  { v: "#FF69B4", css: "#ff69b4", name: "粉" },
  { v: "#FF4040", css: "#ff4040", name: "红" },
  { v: "#FFA500", css: "#ffa500", name: "橙" },
];
const SUB_BORDER_COLORS: Swatch[] = [
  { v: "#FF000000", css: "#0a0a0a", name: "黑" },
  { v: "#FFFFFFFF", css: "#ffffff", name: "白" },
  { v: "#FFFFE000", css: "#ffe000", name: "黄" },
  { v: "#FFFF4040", css: "#ff4040", name: "红" },
  { v: "#00000000", css: "none", name: "无描边" },
];
// 实测（M3-4）：mpv/libass 的 sub-back-color 实际是字后阴影色——只有黑色系
// 不透明度能形成可见“底衬”（彩色不会画盒，border-style=box 运行时不可写）。
// 所以底衬只给黑色不透明度梯度 + 无。
const SUB_BACK_COLORS: Swatch[] = [
  { v: "#00000000", css: "none", name: "无底衬" },
  { v: "#50000000", css: "rgba(0,0,0,.31)", name: "浅" },
  { v: "#A0000000", css: "rgba(0,0,0,.63)", name: "中（默认）" },
  { v: "#E0000000", css: "rgba(0,0,0,.88)", name: "深" },
];

function SwatchRow({
  label,
  presets,
  value,
  onPick,
}: {
  label: string;
  presets: Swatch[];
  value: string;
  onPick: (v: string) => void;
}) {
  return (
    <div className="tm-row">
      <label>{label}</label>
      <div className="tm-swatches">
        {presets.map((p) => (
          <button
            key={p.v}
            title={p.name}
            className={`tm-sw${p.css === "none" ? " none" : ""}${value === p.v ? " sel" : ""}`}
            style={p.css === "none" ? undefined : { background: p.css }}
            onClick={() => onPick(p.v)}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * Player window UI (M3-7 layout). The window is FRAMELESS + TRANSPARENT; the
 * native mpv popup sits directly below it, so everything here is a true
 * translucent overlay on top of the video.
 *  - no top title bar: a thin invisible top strip is the drag handle
 *    (double-press = maximize toggle); window controls float top-right
 *    (Windows conventions — the OS-adaptive face of our macOS design language)
 *  - bottom is TWO rows: a full-width self-drawn timeline (chapter ticks from
 *    the server, hover-thickens, drag to seek) with times beneath its ends,
 *    then a pure line-icon control row (play/volume … speed/CC/audio/fullscreen)
 *  - item identity = bottom-left meta block: server Logo image, text fallback
 *  - live throughput (mpv cache-bps) shown under the window buttons
 * The rAF `player_track` loop keeps the popup glued to this window's client
 * area (drag/resize/maximize/fullscreen follow — the ONLY safe reposition path).
 */
function Player({ item }: { item: BaseItemDto }) {
  const seekDrag = useRef<number | null>(null);
  const hovering = useRef(false);
  const pausedRef = useRef(false);
  const fsRef = useRef(false);
  const menuRef = useRef<MenuId | null>(null);
  const posRef = useRef(0);
  const tlRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState(0);
  const [dur, setDur] = useState(0);
  const [paused, setPaused] = useState(false);
  const [vol, setVol] = useState(100);
  // M4.5-2：静音态（mpv mute 属性跨 loadfile 持久，挂载时从 mpv 种子）。
  const [muted, setMuted] = useState(false);
  const mutedRef = useRef(false);
  mutedRef.current = muted;
  const [idle, setIdle] = useState(false);
  const [maxed, setMaxed] = useState(false);
  const [fs, setFs] = useState(false);
  const [rate, setRate] = useState<string | null>(null);
  const [speed, setSpeed] = useState(1);
  // M4.6：AMD 补帧（AMF FRC）开关（持久化在 Rust 侧；失败原因就地显示）。
  const [frc, setFrc] = useState(false);
  const [frcMode, setFrcMode] = useState("blend");
  const [frcErr, setFrcErr] = useState("");
  const [logo, setLogo] = useState<string | null>(null);
  // M21 minimize animation: a still of the video painted inside the webview
  // so DWM zooms picture + OSC together (the native popup cannot be animated).
  const [menu, setMenu] = useState<MenuId | null>(null);
  // 统计信息面板：打开期间 1s 轮询。媒体静态信息（码率/像素格式/位深/声道等）
  // 直接取服务器 MediaStreams（用户 2026-11-24：Jellyfin 能拿到的就用服务器），
  // mpv 只补实时项（硬解/丢帧/缓存/滤镜/输出格式）与回退。
  const [stats, setStats] = useState<Record<string, unknown> | null>(null);
  const [aidN, setAidN] = useState<number | null>(null);
  useEffect(() => {
    if (menu !== "stats") return;
    let alive = true;
    const tick = () =>
      Promise.all([api.playerStats(), api.playerGet("aid")])
        .then(([s, aid]) => {
          if (!alive) return;
          setStats(s);
          const n = parseInt(aid ?? "", 10);
          setAidN(isFinite(n) && n > 0 ? n : null);
        })
        .catch(() => {});
    tick();
    const t = window.setInterval(tick, 1000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [menu]);
  // M4-3: server-side HLS (remux/transcode) is a fallback — the OSC badge tells
  // the user quality may differ; M4-4: PiP = small always-on-top window.
  const [transcode, setTranscode] = useState(false);
  const [pip, setPip] = useState(false);
  // M4.5-1：播放失败可见（铁律 6）。挂已存在但未上墙的 `.play-err` 覆盖层。
  const [err, setErr] = useState<string | null>(null);
  const [audioTracks, setAudioTracks] = useState<AudioTrackChoice[]>([]);
  const [aid, setAid] = useState<number | null>(null);
  const [subTracks, setSubTracks] = useState<SubtitleTrackChoice[]>([]);
  const [subOff, setSubOff] = useState(false);
  const [adj, setAdj] = useState<SubAdj | null>(null);
  const [chans, setChans] = useState("auto");
  const win = useMemo(() => getCurrentWindow(), []);
  // M3-6 连播：eof 只触发一次（eof-reached 会重复广播；组件按 item.Id 重挂载，
  // 换新条目后 guard 自然重置）。
  const nextFired = useRef(false);
  const hlsTried = useRef(false);
  const pipRef = useRef(false);
  pausedRef.current = paused;
  posRef.current = seekDrag.current ?? pos;
  fsRef.current = fs;
  pipRef.current = pip;
  menuRef.current = menu;
  // 菜单/面板打开时强制显示 chrome（若已淡出则淡回；arm 里的 guard 只能防
  // 再次淡出，不会清除已存在的 idle）。
  useEffect(() => {
    if (menu) setIdle(false);
  }, [menu]);

  // Keep the maximize/restore icon honest (DOM resize covers every source).
  useEffect(() => {
    let t = 0;
    const sync = () =>
      win
        .isMaximized()
        .then(setMaxed)
        .catch(() => {});
    sync();
    const onResize = () => {
      window.clearTimeout(t);
      t = window.setTimeout(sync, 120);
    };
    window.addEventListener("resize", onResize);
    return () => {
      window.clearTimeout(t);
      window.removeEventListener("resize", onResize);
    };
  }, [win]);

  function toggleMax() {
    (maxed ? win.unmaximize() : win.maximize())
      .then(() => win.isMaximized().then(setMaxed).catch(() => {}))
      .catch(() => {});
  }

  // M21-9: no self-made minimize animation. It needed a frame frozen inside
  // the webview first (the native popup is not part of DWM's animation), which
  // left a frozen picture visible for ~250ms on the way down and again on the
  // way back — the "卡住一下" users kept reporting. DWM transitions are
  // disabled for this window, so native minimize is instant; parking the popup
  // first avoids a full-size video frame flashing at the end.
  function minimizeNow() {
    api.playerMinimize().catch(() => win.minimize().catch(() => {}));
  }

  // Rust re-aligns and re-shows the popup the moment the window is restored;
  // the frontend has no animation to run, it only clears stale state.
  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;
    listen("player-restored", () => {
      if (!alive) return;
      document.querySelector(".player-page")?.classList.remove("minimizing");
    }).then((f) => {
      if (alive) un = f;
      else f();
    });
    return () => {
      alive = false;
      un?.();
    };
  }, []);

  const preFs = useRef<{ x: number; y: number; w: number; h: number } | null>(null);
  function toggleFs() {
    const next = !fsRef.current;
    if (next) {
      // tao's setFullscreen(false) mis-restores frameless windows (they come
      // back at bogus near-fullscreen bounds), so snapshot the frame first
      // and put it back manually on exit.
      Promise.all([win.outerPosition(), win.innerSize()])
        .then(([p, s]) => {
          preFs.current = { x: p.x, y: p.y, w: s.width, h: s.height };
          win.setFullscreen(true).then(() => setFs(true)).catch(() => {});
        })
        .catch(() => win.setFullscreen(true).then(() => setFs(true)).catch(() => {}));
    } else {
      win
        .setFullscreen(false)
        .then(() => {
          const b = preFs.current;
          if (b) {
            win.setSize(new PhysicalSize(b.w, b.h)).catch(() => {});
            win.setPosition(new PhysicalPosition(b.x, b.y)).catch(() => {});
            preFs.current = null;
          }
          setFs(false);
        })
        .catch(() => {});
    }
  }

  // M4-4 PiP（小窗置顶）：窗变成贴右下的小尺寸 + 常亮置顶，chrome 收紧；
  // 再按 P / 点同一个钮还原进入前的几何。native video popup 必须一起进
  // topmost 带（player_pip），否则它会落到普通窗口之下。
  const prePip = useRef<{ x: number; y: number; w: number; h: number } | null>(null);
  async function togglePip() {
    if (pipRef.current) {
      setPip(false);
      api.playerPip(false).catch(() => {});
      const b = prePip.current;
      if (b) {
        await win.setSize(new PhysicalSize(b.w, b.h)).catch(() => {});
        await win.setPosition(new PhysicalPosition(b.x, b.y)).catch(() => {});
        prePip.current = null;
      }
      await win.setAlwaysOnTop(false).catch(() => {});
      return;
    }
    // PiP 需要普通浮动框：先退出全屏/最大化（tao 的全屏还原靠 preFs 快照）。
    if (fsRef.current) {
      toggleFs();
      await new Promise((r) => window.setTimeout(r, 150));
    } else if (await win.isMaximized().catch(() => false)) {
      await win.unmaximize().catch(() => {});
    }
    let p: { x: number; y: number } | null = null;
    let s: { width: number; height: number } | null = null;
    try {
      const [pos, size] = await Promise.all([win.outerPosition(), win.innerSize()]);
      p = { x: pos.x, y: pos.y };
      s = { width: size.width, height: size.height };
    } catch {
      return;
    }
    prePip.current = { x: p.x, y: p.y, w: s.width, h: s.height };
    const mon = await currentMonitor().catch(() => null);
    const scale = mon?.scaleFactor ?? 1;
    // Aspect: server pixel size wins, else whatever the window is right now.
    const ar =
      item.Width && item.Height ? item.Width / item.Height : s.width / Math.max(1, s.height);
    const w = Math.max(200, Math.round(Math.min(460 * scale, s.width * 0.65)));
    const h = Math.max(120, Math.round(w / (ar > 0.05 ? ar : 16 / 9)));
    let x = p.x;
    let y = p.y;
    if (mon) {
      const gap = Math.round(24 * scale);
      x = mon.workArea.position.x + mon.workArea.size.width - w - gap;
      y = mon.workArea.position.y + mon.workArea.size.height - h - gap;
    }
    api.playerPip(true).catch(() => {});
    await win.setAlwaysOnTop(true).catch(() => {});
    await win.setSize(new PhysicalSize(w, h)).catch(() => {});
    await win.setPosition(new PhysicalPosition(x, y)).catch(() => {});
    setPip(true);
  }

  // Invisible top strip = the only drag handle (reference-player style).
  // A second press within 350ms = the native "double-click title bar" gesture.
  const lastHeadPress = useRef(0);
  function startDrag(e: React.MouseEvent) {
    if (e.button !== 0) return;
    if ((e.target as Element).closest?.(".win-btns")) return;
    const now = Date.now();
    const double = now - lastHeadPress.current < 350;
    lastHeadPress.current = now;
    if (double) {
      toggleMax();
      return;
    }
    win.startDragging().catch(() => {});
  }

  // 自动隐藏 chrome：鼠标/键盘静置 3s 后淡出；任意移动淡回。暂停、悬停在
  // 底栏/拖动中、**或菜单面板开着**（统计/字幕/音轨…）不隐藏——菜单跟着
  // 淡出会让人觉得功能丢了（2026-11-24 统计面板真机发现）。
  useEffect(() => {
    let t = 0;
    const arm = () => {
      window.clearTimeout(t);
      t = window.setTimeout(() => {
        if (!pausedRef.current && !hovering.current && !menuRef.current) setIdle(true);
      }, 3000);
    };
    const wake = () => {
      setIdle(false);
      arm();
    };
    const over = (e: Event) => {
      if ((e.target as Element)?.closest?.(".player-bottom,.win-btns")) hovering.current = true;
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

  // Keyboard（M4.5-2 补全）：Space 暂停；←→ ±5s；↑↓/+/- 音量；M 静音；
  // , . 逐帧；[ ] 倍速步进；Shift+←→ 章节跳转；Ctrl+←→ 上一集/下一集；
  // F 全屏；P 小窗；Esc 菜单→全屏→PiP。
  useEffect(() => {
    const seekRel = (d: number) => {
      const t = Math.max(0, posRef.current + d);
      setPos(t);
      api.playerSeek(t).catch(() => {});
    };
    const volAdj = (d: number) => {
      setVol((v) => {
        const nv = Math.max(0, Math.min(100, v + d));
        api.playerSetVolume(nv).catch(() => {});
        if (mutedRef.current && nv > 0) {
          api.playerSet("mute", "no").catch(() => {});
          setMuted(false);
        }
        return nv;
      });
    };
    const toggleMute = () => {
      const next = !mutedRef.current;
      api
        .playerSet("mute", next ? "yes" : "no")
        .then(() => setMuted(next))
        .catch(() => {});
    };
    const speedStep = (d: number) => {
      setSpeed((sp) => {
        let i = SPEEDS.indexOf(sp);
        if (i < 0) i = SPEEDS.findIndex((v) => v >= sp);
        const nv = SPEEDS[Math.max(0, Math.min(SPEEDS.length - 1, i + d))];
        if (nv !== sp) api.playerSpeedSet(nv).catch(() => {});
        return nv;
      });
    };
    const chapterSeek = (dir: number) => {
      const cs = (item.Chapters ?? [])
        .map((c) => c.StartPositionTicks / 1e7)
        .filter((t) => t > 0)
        .sort((a, b) => a - b);
      if (!cs.length) return;
      const p = posRef.current;
      const target =
        dir > 0 ? (cs.find((t) => t > p + 1) ?? null) : ([...cs].reverse().find((t) => t < p - 2) ?? 0);
      if (target != null) {
        setPos(target);
        api.playerSeek(target).catch(() => {});
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as Element)?.tagName === "INPUT") return;
      if ((e.ctrlKey || e.metaKey) && (e.code === "ArrowLeft" || e.code === "ArrowRight")) {
        e.preventDefault();
        gotoNeighbor(e.code === "ArrowRight" ? 1 : -1);
        return;
      }
      if (e.shiftKey && (e.code === "ArrowLeft" || e.code === "ArrowRight")) {
        e.preventDefault();
        chapterSeek(e.code === "ArrowRight" ? 1 : -1);
        return;
      }
      if (e.code === "Space") {
        e.preventDefault();
        api.playerSetPause(!pausedRef.current).catch(() => {});
      } else if (e.code === "ArrowRight") seekRel(5);
      else if (e.code === "ArrowLeft") seekRel(-5);
      else if (e.code === "ArrowUp" || e.code === "Equal" || e.code === "NumpadAdd") volAdj(5);
      else if (e.code === "ArrowDown" || e.code === "Minus" || e.code === "NumpadSubtract") volAdj(-5);
      else if (e.code === "KeyM") toggleMute();
      else if (e.code === "Comma") api.playerFrame(true).catch(() => {});
      else if (e.code === "Period") api.playerFrame(false).catch(() => {});
      else if (e.code === "BracketLeft") speedStep(-1);
      else if (e.code === "BracketRight") speedStep(1);
      else if (e.code === "KeyF") toggleFs();
      else if (e.code === "KeyP") togglePip();
      else if (e.key === "Escape") {
        if (menuRef.current) setMenu(null);
        else if (fsRef.current) toggleFs();
        else if (pipRef.current) togglePip();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Resuming playback re-arms the hide timer.
  useEffect(() => {
    if (!paused) window.dispatchEvent(new Event("mousemove"));
  }, [paused]);

  useEffect(() => {
    // Taskbar title: include the series name for episodes — a bare episode
    // title like "向导" is meaningless out of context (user feedback 2026-11-30).
    const winTitle = item.SeriesName
      ? `${item.SeriesName} — ${item.Name ?? ""}`
      : item.Name ?? "Kineto";
    getCurrentWindow().setTitle(winTitle).catch(() => {});
    api.playerShowHost(true).catch(() => {});

    // Seed duration from the server (authoritative) so the total is never 0:00
    // even before/while mpv reports it.
    if (item.RunTimeTicks) setDur(item.RunTimeTicks / 1e7);

    // Server Logo image (bottom-left identity block); text fallback otherwise.
    setLogo(null);
    const logoTag = item.ImageTags?.Logo;
    if (logoTag) {
      api
        .imageUrl(item.Id, logoTag, 320, "Logo")
        .then((u) => setLogo(u))
        .catch(() => {});
    }

    const unListen = listen<{ name: string; value: string | null }>(
      "player-event",
      (e) => {
        const { name, value } = e.payload;
        if (name === "time-pos" && value) setPos(parseFloat(value));
        else if (name === "duration" && value) {
          const d = parseFloat(value);
          if (isFinite(d) && d > 0) setDur(d);
        } else if (name === "pause" && value != null) setPaused(value === "yes");
        else if (name === "eof-reached" && value === "yes") playNext();
        else if (name === "end-file-error") onEndFileError(value);
        else if (name === "cache-bps") {
          const b = value ? parseFloat(value) : NaN;
          setRate(isFinite(b) && b > 0 ? fmtRate(b) : null);
        } else if (name === "demuxer-cache-state" && value) {
          // Modern mpv exposes live throughput only in the cache-state node
          // (`raw-input-rate`, bytes/s); cache-bps is null on recent builds.
          try {
            const st = JSON.parse(value) as { "raw-input-rate"?: number };
            const b = st["raw-input-rate"] ?? 0;
            const txt = b > 0 ? fmtRate(b) : null;
            setRate((prev) => (prev === txt ? prev : txt));
          } catch {
            /* ignore */
          }
        }
      },
    );

    // Property events fire once per change and playback starts before this
    // window mounts — backfill the current values or they stay 0:00 forever.
    // `speed` persists across loadfile, so it must be seeded too.
    const getNum = (k: string) => api.playerGet(k).then((v) => parseFloat(v ?? ""));
    getNum("duration")
      .then((d) => isFinite(d) && d > 0 && setDur(d))
      .catch(() => {});
    getNum("time-pos")
      .then((p) => isFinite(p) && setPos(p))
      .catch(() => {});
    api
      .playerGet("pause")
      .then((v) => v != null && setPaused(v === "yes"))
      .catch(() => {});
    // 倍速种子来自持久化配置（重启软件后也正确；mpv 重启后是 1.0）。
    api
      .playerSpeedGet()
      .then((s) => isFinite(s) && s > 0 && setSpeed(s))
      .catch(() => {});
    // M4.6 补帧开关种子（Rust 在 player_open 已重 apply，这里只同步 UI）。
    api
      .playerFrcGet()
      .then((v) => setFrc(!!v))
      .catch(() => {});
    // M4.6d 补帧低置信策略种子（混合/重复帧）。
    api
      .playerFrcModeGet()
      .then((m) => setFrcMode(m === "repeat" ? "repeat" : "blend"))
      .catch(() => {});
    // 字幕调节（M3-4）与声道（M3-5）都是跨 loadfile 持久的 mpv 属性，
    // 面板要如实反映当前值，不能从前端默认值猜。
    api
      .playerSubAdjGet()
      .then((a) => setAdj(a))
      .catch(() => {});
    api
      .playerGet("audio-channels")
      .then((v) => setChans(v ?? "auto"))
      .catch(() => {});
    // M4.5-2：mute 是跨 loadfile 持久的 mpv 属性，面板要如实反映。
    api
      .playerGet("mute")
      .then((v) => setMuted(v === "yes"))
      .catch(() => {});
    // M4-3: the mode is decided Rust-side (server SupportsDirectPlay) — show it.
    api
      .playerMode()
      .then((m) => setTranscode(m.transcode))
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

  // ---- track menus (M3-2/M3-3), restyled as one panel family (M3-7) ----
  function toggleMenu(m: MenuId) {
    if (menu === m) {
      setMenu(null);
      return;
    }
    setMenu(m);
    if (m === "audio") {
      api
        .playerAudioTracks()
        .then((r) => {
          setAudioTracks(r.tracks);
          const cur = r.current ? parseInt(r.current, 10) : NaN;
          setAid(isFinite(cur) ? cur : (r.tracks.find((t) => t.selected)?.aid ?? null));
        })
        .catch(() => {});
    } else if (m === "sub") {
      api
        .playerSubtitleTracks()
        .then((r) => {
          setSubTracks(r.tracks);
          setSubOff(r.sid === "no");
        })
        .catch(() => {});
    }
  }
  function pickAudio(t: AudioTrackChoice) {
    api
      .playerSet("aid", String(t.aid))
      .then(() => {
        setAid(t.aid);
        setAudioTracks((list) => list.map((x) => ({ ...x, selected: x.aid === t.aid })));
      })
      .catch(() => {});
    setMenu(null);
  }
  function pickSub(index: number | null) {
    api
      .playerSelectSubtitle(index)
      .then(() => {
        setSubOff(index == null);
        setSubTracks((list) =>
          list.map((x) => ({ ...x, selected: index != null && x.index === index })),
        );
      })
      .catch(() => {});
    setMenu(null);
  }
  function pickSpeed(v: number) {
    api
      .playerSpeedSet(v)
      .then(() => setSpeed(v))
      .catch(() => {});
    setMenu(null);
  }
  // M3-5：声道不关菜单（切完可直接听效果）；audio-channels 跨 loadfile 持久。
  function pickChannels(v: string) {
    api
      .playerSet("audio-channels", v)
      .then(() => setChans(v))
      .catch(() => {});
  }
  // M3-4：滑杆连发 debounce 200ms，色板/复位即时下发（Rust 侧存盘 + apply）。
  const adjTimer = useRef(0);
  function patchAdj(patch: Partial<SubAdj>, immediate = false) {
    setAdj((a) => {
      if (!a) return a;
      const next = { ...a, ...patch };
      window.clearTimeout(adjTimer.current);
      if (immediate) api.playerSubAdjSet(next).catch(() => {});
      else
        adjTimer.current = window.setTimeout(() => api.playerSubAdjSet(next).catch(() => {}), 200);
      return next;
    });
  }
  function resetAdj() {
    setAdj(SUB_ADJ_DEFAULTS);
    api.playerSubAdjSet(SUB_ADJ_DEFAULTS).catch(() => {});
  }

  // M4-3 HLS 回退：直连 URL 在 mpv 里加载失败（END_FILE reason=ERROR）就用同一个
  // 条目走一次服务端 HLS（remux/转码）。只重试一次，失败就停在原处；组件按
  // item.Id 重挂载，所以 guard 对新条目自然重置。
  function retryHls() {
    if (hlsTried.current) return;
    hlsTried.current = true;
    setTranscode(true);
    api.playerOpen(item.Id, true).catch((e) => setErr(`转码（HLS）重开失败：${errText(e)}`));
  }

  // M4.5-1：直连失败→自动转码重试（一次）；转码也失败就中文直显原因。
  function onEndFileError(reason: string | null) {
    if (!hlsTried.current) {
      retryHls();
      return;
    }
    const why = reason ? `mpv 错误（${reason}）` : "mpv 加载失败";
    setErr((prev) => prev ?? `直连与转码均失败：${why}`);
  }

  // M3-6 连播 + M4.5-2 手动上一集/下一集共用解析：同季按 IndexNumber 找
  // 邻居；季末/季初则跨年到相邻季的末/首集（服务器字段权威排序）。
  // 非 Episode（电影等）返回 null。player_open 自带会话切换+续播+resize。
  async function resolveNeighbor(dir: 1 | -1): Promise<string | null> {
    if (item.Type !== "Episode" || !item.SeriesId) return null;
    const idx = item.IndexNumber ?? -1;
    const byIdx = (a: BaseItemDto, b: BaseItemDto) =>
      dir === 1
        ? (a.IndexNumber ?? 0) - (b.IndexNumber ?? 0)
        : (b.IndexNumber ?? 0) - (a.IndexNumber ?? 0);
    const seasonId = item.SeasonId ?? item.ParentId;
    if (seasonId) {
      const eps = await api.episodes(item.SeriesId, seasonId, 0, 300);
      const cand = eps.Items.filter((e) =>
        dir === 1 ? (e.IndexNumber ?? -1) > idx : (e.IndexNumber ?? 1e9) < idx,
      )
        .sort(byIdx)
        .find((e) => e.Type === "Episode");
      if (cand) return cand.Id;
    }
    const ss = await api.seasons(item.SeriesId);
    const pIdx = item.ParentIndexNumber ?? -1;
    const ns = ss.Items.filter((s) =>
      dir === 1 ? (s.IndexNumber ?? -1) > pIdx : (s.IndexNumber ?? 1e9) < pIdx,
    ).sort(byIdx)[0];
    if (ns) {
      const eps2 = await api.episodes(item.SeriesId, ns.Id, 0, 300);
      const pick = eps2.Items.filter((e) => e.Type === "Episode").sort(byIdx)[0];
      if (pick) return pick.Id;
    }
    return null;
  }

  // 手动切集（按钮/Ctrl+←→）：找不到邻居就原地不动（不打断当前画面）。
  async function gotoNeighbor(dir: 1 | -1) {
    try {
      const id = await resolveNeighbor(dir);
      if (id) await api.playerOpen(id);
    } catch (e) {
      setErr(`切换${dir === 1 ? "下一" : "上一"}集失败：${errText(e)}`);
    }
  }

  // M3-6 连播：Episode 播完自动跳下一集（guard 防重发；组件按 item.Id
  // 重挂载自然重置）。
  async function playNext() {
    if (nextFired.current || item.Type !== "Episode" || !item.SeriesId) return;
    nextFired.current = true;
    try {
      const id = await resolveNeighbor(1);
      if (id) await api.playerOpen(id);
    } catch (e) {
      // 连播失败不再默默停住（M4.5-1）：把原因摆到画面上。
      setErr(`播放下一集失败：${errText(e)}`);
    }
  }

  // ---- timeline (self-drawn so chapters/hover/thumb don't fight <range>) ----
  const tlFrac = (e: React.PointerEvent): number => {
    const r = tlRef.current!.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  };
  const pct = dur > 0 ? Math.min(100, ((seekDrag.current ?? pos) / dur) * 100) : 0;
  const chapters = (item.Chapters ?? []).filter(
    (c) => c.StartPositionTicks > 0 && c.StartPositionTicks < (item.RunTimeTicks ?? 0),
  );
  const isEpisode = item.Type === "Episode" && !!item.SeriesId;

  return (
    <div
      className={`player-page${idle ? " idle" : ""}${fs ? " fs" : ""}${pip ? " pip" : ""}`}
      onClick={(e) => {
        // Click on the video area toggles play/pause; double-click = fullscreen
        // (the two single clicks cancel each other's pause toggles). In PiP the
        // double-click leaves PiP instead (a tiny fullscreen is pointless).
        if ((e.target as Element).closest?.(".player-bottom,.win-btns,.player-top")) return;
        api.playerSetPause(!pausedRef.current).catch(() => {});
        if (e.detail === 2) (pipRef.current ? togglePip : toggleFs)();
      }}
    >
      <div className="player-top" onMouseDown={startDrag} />
      {err && (
        <div className="play-err">
          <span>{err}</span>
        </div>
      )}
      <div className="win-btns">
        <button className="icon-btn win-btn min" title="最小化" onClick={minimizeNow}>
          <IconMinus />
        </button>
        <button className="icon-btn win-btn max" title={maxed ? "还原" : "最大化"} onClick={toggleMax}>
          {maxed ? <IconRestore /> : <IconMax />}
        </button>
        <button className="icon-btn win-btn close" title="关闭" onClick={() => win.close().catch(() => {})}>
          <IconClose />
        </button>
      </div>
      {!idle && (rate || transcode) && (
        <div className="net-rate">
          {transcode && <span className="mode-badge">转码</span>}
          {rate && <span>{rate}</span>}
        </div>
      )}

      {/* 统计信息：左上角独立浮层（设置→统计信息），面板大字号、液态玻璃底。
          「处理」列的滤镜/插件（vf/af）为将来 anime4K/插帧等预埋：挂上即自动显示。 */}
      {menu === "stats" && (
        <div className="stats-panel">
          <div className="sp-head">
            <span className="sp-title">统计信息</span>
            <button className="sp-close" title="关闭" onClick={() => setMenu(null)}>
              <IconClose s={13} />
            </button>
          </div>
          {stats ? (
            <div className="sp-cols">
              {(() => {
                // 服务器权威静态信息（PascalCase DTO）；mpv 只补实时项。
                const streams = item.MediaStreams ?? [];
                const vDto = streams.find((s) => s.Type === "Video");
                const aList = streams.filter((s) => s.Type === "Audio");
                // mpv aid ↔ 服务器音频流按容器序数配对（M3-2 规则）。
                const aDto = aList.length
                  ? aList[Math.min(aList.length - 1, Math.max(0, (aidN ?? aList.length) - 1))]
                  : undefined;
                const sCodec = (s?: { Codec?: string; Profile?: string }): string =>
                  s?.Codec ? s.Codec.toUpperCase() + (s.Profile ? ` · ${s.Profile}` : "") : "";
                const bits = (v?: number): string =>
                  v == null
                    ? "—"
                    : v >= 1e6
                      ? `${(v / 1e6).toFixed(2)} Mbps`
                      : `${Math.round(v / 1e3)} Kbps`;
                return (
                  <>
                    <div className="tm-stats">
                      <div className="ts-sec">媒体</div>
                      <span>条目</span>
                      <b>{item.Name || "—"}</b>
                      <span>模式</span>
                      <b>{stats.transcode ? "转码（HLS）" : "直连"}</b>
                      <span>容器</span>
                      <b>
                        {item.MediaSources?.[0]?.Container || strOf(stats["container"])}
                      </b>
                      <span>缓存时长</span>
                      <b>{numOf(stats["demuxer-cache-duration"], 1)} s</b>
                    </div>
                    <div className="tm-stats">
                      <div className="ts-sec">视频</div>
                      <span>编解码器</span>
                      <b>{sCodec(vDto) || codecShort(stats["video-codec"])}</b>
                      <span>分辨率</span>
                      <b>
                        {vDto?.Width && vDto?.Height
                          ? `${vDto.Width}×${vDto.Height}`
                          : dimOf(stats["video-params"])}
                      </b>
                      <span>码率</span>
                      <b>
                        {vDto?.Bitrate != null ? bits(vDto.Bitrate) : bitrateOf(stats, "video")}
                      </b>
                      <span>帧率</span>
                      <b>{fpsOf(stats, vDto)}</b>
                      <span>位深</span>
                      <b>
                        {vDto?.BitDepth
                          ? `${vDto.BitDepth} bit`
                          : objOf(stats["video-params"]).bit_depth != null
                            ? `${numOf(objOf(stats["video-params"]).bit_depth, 0)} bit`
                            : "—"}
                      </b>
                      <span>动态范围</span>
                      <b>{vDto?.VideoRange && vDto.VideoRange !== "Unknown" ? vDto.VideoRange : "SDR"}</b>
                      <span>像素格式</span>
                      <b>{vDto?.PixelFormat || strOf(objOf(stats["video-params"]).pix_fmt)}</b>
                      <span>显示比例</span>                      <b>{numOf(objOf(stats["video-params"]).aspect, 3)}</b>
                      <span>硬件解码</span>
                      <b>
                        {strOf(stats["hwdec-current"]) === "—" ? "软件" : strOf(stats["hwdec-current"])}
                      </b>
                      <span>丢帧</span>
                      <b>{numOf(stats["dropped-frame-count"], 0)}</b>
                    </div>
                    <div className="tm-stats">
                      <div className="ts-sec">音频</div>
                      <span>编解码器</span>
                      <b>{sCodec(aDto) || codecShort(stats["audio-codec"])}</b>
                      <span>码率</span>
                      <b>
                        {aDto?.Bitrate != null ? bits(aDto.Bitrate) : bitrateOf(stats, "audio")}
                      </b>
                      <span>采样率</span>
                      <b>
                        {aDto?.SampleRate
                          ? `${aDto.SampleRate} Hz`
                          : `${numOf(objOf(stats["audio-params"]).samplerate, 0)} Hz`}
                      </b>
                      <span>声道</span>
                      <b>
                        {aDto?.ChannelLayout ||
                          strOf(objOf(stats["audio-params"]).channel_layout) ||
                          (aDto?.Channels ? `${aDto.Channels} 声道` : "—")}
                      </b>
                      <span>输出格式</span>
                      <b>{strOf(objOf(stats["audio-params"]).format)}</b>
                    </div>
                    <div className="tm-stats">
                      <div className="ts-sec">处理</div>
                      <span>视频滤镜</span>
                      <b>{filtersOf(stats["vf"])}</b>
                      <span>音频滤镜</span>
                      <b>{filtersOf(stats["af"])}</b>
                    </div>
                  </>
                );
              })()}
            </div>
          ) : (
            <div className="tm-stats">
              <span className="ts-sec">读取中…</span>
            </div>
          )}
        </div>
      )}

      <div className="player-meta">
        {logo ? (
          <img src={logo} alt="" onError={() => setLogo("")} />
        ) : (
          <div className="meta-text">
            <div className="meta-title">{item.SeriesName ? `${item.SeriesName} — ${item.Name}` : item.Name}</div>
            <div className="meta-sub">
              {[item.ProductionYear, item.IndexNumber != null ? `E${item.IndexNumber}` : null]
                .filter(Boolean)
                .join(" · ")}
            </div>
          </div>
        )}
      </div>

      <div className="player-bottom">
        <div
          className="tl-track"
          ref={tlRef}
          onPointerDown={(e) => {
            if (!dur) return;
            // Synthetic (CDP-driven) events have invalid pointerIds; real
            // pointer input always captures fine — never let it break seeking.
            try {
              (e.currentTarget as Element).setPointerCapture(e.pointerId);
            } catch {
              /* ignore */
            }
            seekDrag.current = tlFrac(e) * dur;
            setPos(seekDrag.current);
          }}
          onPointerMove={(e) => {
            if (seekDrag.current != null) {
              seekDrag.current = tlFrac(e) * dur;
              setPos(seekDrag.current);
            }
          }}
          onPointerUp={() => {
            if (seekDrag.current != null) {
              api.playerSeek(seekDrag.current).catch(() => {});
              seekDrag.current = null;
            }
          }}
        >
          <div className="tl-line">
            <div className="tl-fill" style={{ width: `${pct}%` }} />
          </div>
          {chapters.map((c) => (
            <div
              key={c.StartPositionTicks}
              className="tl-tick"
              style={{ left: `${(c.StartPositionTicks / (item.RunTimeTicks ?? 1)) * 100}%` }}
            />
          ))}
          <div className="tl-thumb" style={{ left: `${pct}%` }} />
        </div>
        <div className="tl-times">
          <span>{fmt(seekDrag.current ?? pos)}</span>
          <span>{fmt(dur)}</span>
        </div>

        <div className="osc">
          {isEpisode && (
            <button className="icon-btn" title="上一集 (Ctrl+←)" onClick={() => gotoNeighbor(-1)}>
              <IconPrev />
            </button>
          )}
          <button
            className="icon-btn play"
            onClick={() => api.playerSetPause(!paused).catch(() => {})}
          >
            {paused ? <IconPlay s={18} /> : <IconPause s={18} />}
          </button>
          {isEpisode && (
            <button className="icon-btn" title="下一集 (Ctrl+→)" onClick={() => gotoNeighbor(1)}>
              <IconNext />
            </button>
          )}
          <span
            className={muted ? "vol-ico muted" : "vol-ico"}
            title="静音 (M)"
            onClick={() => {
              const next = !mutedRef.current;
              api
                .playerSet("mute", next ? "yes" : "no")
                .then(() => setMuted(next))
                .catch(() => {});
            }}
          >
            {muted ? <IconMute /> : <IconVolume />}
          </span>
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
          <span className="grow" />

          <div className="track-wrap">
            {menu === "speed" && (
              <div className="track-menu">
                <div className="tm-title">倍速</div>
                {SPEEDS.map((v) => (
                  <button
                    key={v}
                    className={v === speed ? "tm-item sel" : "tm-item"}
                    onClick={() => pickSpeed(v)}
                  >
                    <span className="tm-name">{v === 1 ? `${fmtSpd(v)}（默认）` : fmtSpd(v)}</span>
                  </button>
                ))}
              </div>
            )}
            <button className="icon-btn spd" title="倍速" onClick={() => toggleMenu("speed")}>
              {fmtSpd(speed)}
            </button>
          </div>
          <div className="track-wrap">
            {menu === "sub" && (
              <div className="track-menu">
                <div className="tm-title">字幕</div>
                <button className={subOff ? "tm-item sel" : "tm-item"} onClick={() => pickSub(null)}>
                  <span className="tm-name">关闭字幕</span>
                </button>
                {subTracks.map((t) => (
                  <button
                    key={t.index}
                    className={t.selected ? "tm-item sel" : "tm-item"}
                    onClick={() => pickSub(t.index)}
                  >
                    <span className="tm-name">{t.name}</span>
                    {/* 名字严格按服务器 DisplayTitle 直出（默认/强制/外部字样
                        服务器已内嵌），客户端不再自加标签/重命名。 */}
                  </button>
                ))}
                <div className="tm-sep" />
                <button className="tm-item" onClick={() => setMenu("subadj")}>
                  <IconSliders s={14} />
                  <span className="tm-name">字幕调节</span>
                </button>
              </div>
            )}
            {menu === "subadj" && adj && (
              <div className="track-menu subadj">
                <div className="tm-head">
                  <button className="tm-mini" title="返回字幕列表" onClick={() => setMenu("sub")}>
                    返回
                  </button>
                  <span className="tm-title">字幕调节</span>
                  <button className="tm-mini" title="恢复默认" onClick={resetAdj}>
                    复位
                  </button>
                </div>
                <div className="tm-row">
                  <label>延迟</label>
                  <input
                    type="range"
                    min={-10}
                    max={10}
                    step={0.5}
                    value={adj.delayMs / 1000}
                    onChange={(e) => patchAdj({ delayMs: Math.round(Number(e.target.value) * 1000) })}
                  />
                  <span className="tm-val">
                    {adj.delayMs > 0 ? "+" : ""}
                    {(adj.delayMs / 1000).toFixed(1)}s
                  </span>
                </div>
                <div className="tm-row">
                  <label>字号</label>
                  <input
                    type="range"
                    min={20}
                    max={120}
                    step={1}
                    value={adj.fontSize}
                    onChange={(e) => patchAdj({ fontSize: Number(e.target.value) })}
                  />
                  <span className="tm-val">{adj.fontSize}</span>
                </div>
                <div className="tm-row">
                  <label title="0=画面顶部，100=画面底部（mpv sub-pos）">位置</label>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={adj.pos}
                    onChange={(e) => patchAdj({ pos: Number(e.target.value) })}
                  />
                  <span className="tm-val">{adj.pos}</span>
                </div>
                <SwatchRow label="文字" presets={SUB_TEXT_COLORS} value={adj.color} onPick={(v) => patchAdj({ color: v }, true)} />
                <SwatchRow label="描边" presets={SUB_BORDER_COLORS} value={adj.borderColor} onPick={(v) => patchAdj({ borderColor: v }, true)} />
                <SwatchRow label="底衬" presets={SUB_BACK_COLORS} value={adj.backColor} onPick={(v) => patchAdj({ backColor: v }, true)} />
              </div>
            )}
            <button className="icon-btn" title="字幕" onClick={() => toggleMenu("sub")}>
              <IconSubs />
            </button>
          </div>
          <div className="track-wrap">
            {menu === "audio" && (
              <div className="track-menu">
                <div className="tm-title">音轨</div>
                {audioTracks.map((t) => (
                  <button
                    key={t.aid}
                    className={(aid != null ? t.aid === aid : t.selected) ? "tm-item sel" : "tm-item"}
                    onClick={() => pickAudio(t)}
                  >
                    <span className="tm-name">{t.name}</span>
                    {t.default && <span className="tm-tag">默认</span>}
                  </button>
                ))}
                <div className="tm-sep" />
                <div className="tm-title">声道输出{CHANNELS.some(([v]) => chansSel(v, chans)) ? "" : `（当前 ${chans}）`}</div>
                {CHANNELS.map(([v, label]) => (
                  <button
                    key={v}
                    className={chansSel(v, chans) ? "tm-item sel" : "tm-item"}
                    onClick={() => pickChannels(v)}
                  >
                    <span className="tm-name">{label}</span>
                  </button>
                ))}
              </div>
            )}
            <button className="icon-btn" title="音轨" onClick={() => toggleMenu("audio")}>
              <IconAudio />
            </button>
          </div>
          <div className="track-wrap">
            {menu === "settings" && (
              <div className="track-menu">
                <div className="tm-title">设置</div>
                <button className="tm-item" onClick={() => setMenu("stats")}>
                  <IconStats s={14} />
                  <span className="tm-name">统计信息</span>
                </button>
                <button
                  className={frc ? "tm-item sel" : "tm-item"}
                  onClick={() =>
                    api
                      .playerFrcSet(!frc)
                      .then(() => setFrc(!frc))
                      .catch((e) => {
                        setFrcErr(String(e));
                        setTimeout(() => setFrcErr(""), 5000);
                      })
                  }
                >
                  <IconSparkle s={14} />
                  <span className="tm-name">AMD 补帧（2×）</span>
                  <span className="tm-tag">{frc ? "开" : "关"}</span>
                </button>
                {frc && (
                  <div className="tm-sub">
                    <span>运动边缘</span>
                    {(
                      [
                        ["blend", "混合·顺滑"],
                        ["repeat", "锐利·无糊"],
                      ] as const
                    ).map(([m, label]) => (
                      <button
                        key={m}
                        className={frcMode === m ? "tm-chip sel" : "tm-chip"}
                        onClick={() =>
                          api
                            .playerFrcModeSet(m)
                            .then(() => setFrcMode(m))
                            .catch(() => {})
                        }
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                )}
                {frcErr && <div className="tm-err">{frcErr}</div>}
              </div>
            )}
            <button className="icon-btn" title="设置" onClick={() => toggleMenu("settings")}>
              <IconSliders />
            </button>
          </div>
          <button
            className={pip ? "icon-btn on" : "icon-btn"}
            title="小窗置顶 (P)"
            onClick={() => togglePip()}
          >
            <IconPip />
          </button>
          <button className="icon-btn" title="全屏 (F)" onClick={toggleFs}>
            <IconExpand />
          </button>
        </div>
      </div>
    </div>
  );
}

/** Root of the separate "player" window: follows player_open commands. */
export function PlayerWindow() {
  const [item, setItem] = useState<BaseItemDto | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    // Transparent-window chain: CSS must not paint any opaque background on
    // html/body here, or the video popup below the window stays invisible.
    document.documentElement.classList.add("playerwin");
    let alive = true;
    const load = (id: string) =>
      api
        .item(id)
        .then((it) => alive && setItem(it))
        .catch((e) => alive && setErr(`条目加载失败：${errText(e)}`));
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

  if (!item)
    return (
      <div className="player-page">
        {err && (
          <div className="play-err">
            <span>{err}</span>
          </div>
        )}
      </div>
    );
  return <Player key={item.Id} item={item} />;
}
