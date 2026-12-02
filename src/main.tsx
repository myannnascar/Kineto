import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { PlayerWindow } from "./pages/Player";
import { IOSPlayer } from "./pages/PlayerIOS";

// 正式版禁用 WebView2 原生右键菜单（含「检查」等开发者入口，避免暴露 Web 内核）；
// 开发版保留，方便调试/查看元素。主窗与播放器窗共用此入口，一并生效。
if (!import.meta.env.DEV) {
  document.addEventListener("contextmenu", (event) => event.preventDefault());
}

const isPlayer = getCurrentWindow().label === "player";
// iOS has a single full-screen scene; there is no separate "player" window.
// The runtime platform is resolved once by platform_info in App.tsx; use a
// lightweight UA check here so the shell can mount before that resolves.
const isIOS = /iPhone|iPad|iPod/i.test(navigator.userAgent);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isIOS ? <IOSPlayer /> : isPlayer ? <PlayerWindow /> : <App />}
  </React.StrictMode>,
);
