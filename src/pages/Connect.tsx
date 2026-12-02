import { useEffect, useState } from "react";
import { api } from "../api";
import type { Session } from "../types";
import { useOverlayScrollbar } from "../components/OverlayScrollbar";

export function Connect({
  onLoggedIn,
  initialUrl,
  initialUser,
  editingUrl,
  onCancel,
}: {
  onLoggedIn: (s: Session) => void;
  // 从账户菜单「切换/添加/编辑服务器」进来：预填地址与用户名（不提前退出，
  // 登录成功才接管会话；失败可「返回」继续用当前服务器）。
  initialUrl?: string;
  initialUser?: string;
  // 编辑模式：登录成功后替换这个旧 url 的条目并清旧凭据（改地址/改密码）。
  editingUrl?: string;
  onCancel?: () => void;
}) {
  const [url, setUrl] = useState(initialUrl || "http://");
  const [username, setUsername] = useState(initialUser ?? "");
  const [password, setPassword] = useState("");
  const [serverName, setServerName] = useState<string | null>(null);
  const [probed, setProbed] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // M4.5-4：自签 https 服务器的「忽略证书」开关（Rust 持久化，下次 probe/login 生效）。
  const [insecure, setInsecure] = useState(false);
  // M15：连接页也用覆盖式自动隐藏滚动条（窗口较矮时表单可滚）
  const { ref: pageRef, overlay } = useOverlayScrollbar<HTMLDivElement>([
    probed, serverName, error, editingUrl,
  ]);

  useEffect(() => {
    api.getInsecure().then(setInsecure).catch(() => {});
  }, []);

  // 切换服务器入口：带地址进来就立即探测，省一次点击。
  useEffect(() => {
    if (initialUrl) probe();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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
      onLoggedIn(await api.login(url, username, password, editingUrl));
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <div className="connect-outer">
      <div className="connect-wrap" ref={pageRef}>
      <form
        className="connect-card mac-card"
        onSubmit={(e) => {
          e.preventDefault();
          login();
        }}
      >
        {onCancel && (
          <button type="button" className="back-link" onClick={onCancel}>
            ← 返回当前服务器
          </button>
        )}
        <h1>Kineto</h1>
        <p className="sub">{editingUrl ? "编辑服务器（重新登录并保存新地址/密码）" : "Jellyfin 桌面播放器"}</p>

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

        <label className="chk">
          <input
            type="checkbox"
            checked={insecure}
            onChange={(e) => {
              setInsecure(e.target.checked);
              api
                .setInsecure(e.target.checked)
                .catch((err) => setError(String(err)));
            }}
          />
          忽略自签 https 证书（不安全，仅自用服务器）
        </label>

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
          {busy ? (editingUrl ? "保存中…" : "登录中…") : editingUrl ? "保存" : "登录"}
        </button>
      </form>
      </div>
      {overlay}
    </div>
  );
}
