import { useState } from "react";
import { api } from "../api";
import type { Session } from "../types";

export function Connect({ onLoggedIn }: { onLoggedIn: (s: Session) => void }) {
  const [url, setUrl] = useState("http://");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [serverName, setServerName] = useState<string | null>(null);
  const [probed, setProbed] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function probe() {
    setBusy(true);
    setError("");
    setServerName(null);
    try {
      const info = await api.probeServer(url);
      setServerName(info.ServerName ?? "Jellyfin");
      setProbed(true);
    } catch (e) {
      setError(String(e));
      setProbed(false);
    }
    setBusy(false);
  }

  async function login() {
    setBusy(true);
    setError("");
    try {
      onLoggedIn(await api.login(url, username, password));
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <div className="connect-wrap">
      <form
        className="connect-card mac-card"
        onSubmit={(e) => {
          e.preventDefault();
          login();
        }}
      >
        <h1>Kineto</h1>
        <p className="sub">Jellyfin 桌面播放器</p>

        <label>服务器地址</label>
        <div className="row">
          <input
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder="http://192.168.1.10:8096"
            spellCheck={false}
          />
          <button type="button" className="secondary" onClick={probe} disabled={busy}>
            连接
          </button>
        </div>
        {probed && <p className="ok">已找到服务器：{serverName}</p>}

        <label>用户名</label>
        <input value={username} onChange={(e) => setUsername(e.target.value)} autoFocus />
        <label>密码</label>
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />

        {error && <p className="err">{error}</p>}

        <button type="submit" disabled={busy || !username}>
          {busy ? "登录中…" : "登录"}
        </button>
      </form>
    </div>
  );
}
