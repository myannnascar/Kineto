import { useEffect, useState } from "react";

/**
 * M4.5-1 主窗错误提示（铁律 6：错误中文直显）。
 * 极简单例总线：任何模块 `toastErr(e)`，根组件挂 `<Toasts/>`。
 * - 自动 4s 消失；同一文案 5s 内只出现一次（不刷屏）。
 * - 播放器窗不用这里（它有自己的 `.play-err` 覆盖层）。
 */

type Toast = { id: number; msg: string; kind: "err" | "info" };

let seq = 0;
let items: Toast[] = [];
const subs = new Set<(t: Toast[]) => void>();
const seen = new Map<string, number>();

function emit() {
  for (const f of subs) f(items);
}

function show(kind: Toast["kind"], msg: string) {
  const now = Date.now();
  const prev = seen.get(kind + "\0" + msg);
  if (prev && now - prev < 5000) return;
  seen.set(kind + "\0" + msg, now);
  if (seen.size > 60) seen.clear();
  const t: Toast = { id: ++seq, msg, kind };
  items = [...items.slice(-2), t]; // 最多同时 3 条
  emit();
  window.setTimeout(() => {
    items = items.filter((x) => x.id !== t.id);
    emit();
  }, 4000);
}

/** invoke 拒绝值就是 Rust 的中文错误串；也接受 Error/任意值。 */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return String(e);
  } catch {
    return "未知错误";
  }
}

export function toastErr(e: unknown) {
  const msg = errText(e).trim();
  if (msg) show("err", msg);
}

export function toastInfo(msg: string) {
  show("info", msg);
}

export function Toasts() {
  const [list, setList] = useState<Toast[]>(items);
  useEffect(() => {
    subs.add(setList);
    setList(items);
    return () => {
      subs.delete(setList);
    };
  }, []);
  if (!list.length) return null;
  return (
    <div className="toast-host">
      {list.map((t) => (
        <div key={t.id} className={`toast${t.kind === "err" ? " err" : ""}`}>
          {t.msg}
        </div>
      ))}
    </div>
  );
}
