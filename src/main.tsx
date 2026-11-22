import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { PlayerWindow } from "./pages/Player";

const isPlayer = getCurrentWindow().label === "player";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isPlayer ? <PlayerWindow /> : <App />}</React.StrictMode>,
);
