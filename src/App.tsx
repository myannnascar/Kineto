import { useEffect, useState } from "react";
import "./App.css";
import { api } from "./api";
import type { BaseItemDto, Session } from "./types";
import { Connect } from "./pages/Connect";
import { Library } from "./pages/Library";
import { Player } from "./pages/Player";

type Phase = "loading" | "connect" | "library";

export default function App() {
  const [phase, setPhase] = useState<Phase>("loading");
  const [session, setSession] = useState<Session | null>(null);
  const [playItem, setPlayItem] = useState<BaseItemDto | null>(null);

  useEffect(() => {
    // Restore persisted session (auto-login) on startup.
    api
      .restore()
      .then((s) => {
        setSession(s);
        setPhase(s ? "library" : "connect");
      })
      .catch(() => setPhase("connect"));
    // Translucency capability drives CSS class on <body>.
    api.platformInfo().then((info) => {
      document.body.dataset.effect = info.effect;
      document.body.dataset.platform = info.platform;
    });
  }, []);

  if (phase === "loading") return <div className="splash" />;
  if (phase === "connect")
    return (
      <Connect
        onLoggedIn={(s) => {
          setSession(s);
          setPhase("library");
        }}
      />
    );
  return (
    <>
      {playItem ? (
        <Player item={playItem} onBack={() => setPlayItem(null)} />
      ) : (
        <Library
          session={session!}
          onPlay={setPlayItem}
          onLogout={() => {
            api.logout();
            setSession(null);
            setPhase("connect");
          }}
        />
      )}
    </>
  );
}
