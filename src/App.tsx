import { useEffect, useState } from "react";
import "./App.css";
import { api } from "./api";
import type { Session } from "./types";
import { Connect } from "./pages/Connect";
import { Library } from "./pages/Library";
import { startSessionBus } from "./sessionBus";
import { startTheme } from "./theme";
import { Toasts, errText, toastErr } from "./toast";

type Phase = "loading" | "connect" | "library";

export default function App() {
  const [phase, setPhase] = useState<Phase>("loading");
  const [session, setSession] = useState<Session | null>(null);
  // 账户菜单的「切换/添加/编辑服务器」：预填连接页（会话不提前丢，登录成功才接管）。
  // editing = 被编辑的旧 url（登录成功后替换旧条目+旧凭据）。
  const [prefill, setPrefill] = useState<{ url: string; user: string; editing?: string } | null>(
    null,
  );

  useEffect(() => {
    // M7: 外观三态（跟随系统/深/浅），只写 body[data-theme]，播放器窗不命中。
    startTheme();
    // Live watch-progress sync from the Rust session module.
    startSessionBus();
    // dev-only 测试钩子：CDP 可直接注入错误验证 toast（M4.5-1）。
    if (import.meta.env.DEV) {
      (window as unknown as { __kineto_toast?: unknown }).__kineto_toast = toastErr;
    }
    // Restore persisted session (auto-login) on startup.
    api
      .restore()
      .then((s) => {
        setSession(s);
        setPhase(s ? "library" : "connect");
      })
      .catch((e) => {
        // 自动登录失败（token 失效/服务器不可达）也要可见（铁律 6）。
        toastErr(`自动登录失败：${errText(e)}`);
        setPhase("connect");
      });
    // Translucency capability drives CSS class on <body>.
    api.platformInfo().then((info) => {
      document.body.dataset.effect = info.effect;
      document.body.dataset.platform = info.platform;
    });
  }, []);

  if (phase === "loading") return <div className="splash" />;
  if (phase === "connect")
    return (
      <>
        <Connect
          initialUrl={prefill?.url || undefined}
          initialUser={prefill ? prefill.user : undefined}
          editingUrl={prefill?.editing}
          onCancel={session ? () => setPhase("library") : undefined}
          onLoggedIn={(s) => {
            setPrefill(null);
            setSession(s);
            setPhase("library");
          }}
        />
        <Toasts />
      </>
    );
  return (
    <>
      <Library
        key={session?.serverUrl}
        session={session!}
        onPlay={(it) => api.playerOpen(it.Id).catch(toastErr)}
        onSwitched={(s) => setSession(s)}
        onSwitchServer={(url, user) => {
          setPrefill({ url, user });
          setPhase("connect");
        }}
        onEditServer={(url, user) => {
          setPrefill({ url, user, editing: url });
          setPhase("connect");
        }}
        onLogout={() => {
          api.logout();
          setPrefill(null);
          setSession(null);
          setPhase("connect");
        }}
      />
      <Toasts />
    </>
  );
}
