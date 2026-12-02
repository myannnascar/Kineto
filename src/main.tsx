import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { PlayerWindow } from "./pages/Player";

// 正式版禁用 WebView2 原生右键菜单（含「检查」等开发者入口，避免暴露 Web 内核）；
// 开发版保留，方便调试/查看元素。主窗与播放器窗共用此入口，一并生效。
if (!import.meta.env.DEV) {
  document.addEventListener("contextmenu", (event) => event.preventDefault());
}

const isPlayer = getCurrentWindow().label === "player";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isPlayer ? <PlayerWindow /> : <App />}</React.StrictMode>,
);
