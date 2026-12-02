/** M7 外观三态：跟随系统 / 强制深色 / 强制浅色。
 *  只写 body[data-theme]，主窗专用；播放器窗不设置该属性，
 *  因此不会命中任何新规则，Win 风深色 OSC 保持原样。 */
export type ThemeMode = "system" | "dark" | "light";
export type Theme = "dark" | "light";

const KEY = "kineto.theme";
type Listener = (mode: ThemeMode, theme: Theme) => void;

const listeners = new Set<Listener>();
let mode: ThemeMode = "system";
let resolved: Theme = "dark";
let started = false;

function systemDark(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

export function resolveTheme(m: ThemeMode): Theme {
  return m === "system" ? (systemDark() ? "dark" : "light") : m;
}

function apply() {
  resolved = resolveTheme(mode);
  document.body.dataset.theme = resolved;
  listeners.forEach((fn) => fn(mode, resolved));
}

export function getThemeMode(): ThemeMode {
  return mode;
}
export function getTheme(): Theme {
  return resolved;
}

export function setThemeMode(next: ThemeMode) {
  mode = next;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    /* 隐私模式忽略持久化失败 */
  }
  apply();
}

export function onThemeChange(fn: Listener): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** 幂等：App 根组件挂载时调用一次。 */
export function startTheme() {
  if (started) return;
  started = true;
  try {
    const raw = localStorage.getItem(KEY);
    if (raw === "dark" || raw === "light" || raw === "system") mode = raw;
  } catch {
    /* ignore */
  }
  apply();

  if (typeof window.matchMedia === "function") {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => {
      if (mode === "system") apply();
    };
    if (mq.addEventListener) mq.addEventListener("change", onChange);
    else mq.addListener(onChange);
  }
  // 多窗口/多标签一致：系统设置或另一标签改了偏好就同步
  window.addEventListener("storage", (e) => {
    if (e.key !== KEY) return;
    const v = e.newValue;
    if (v === "dark" || v === "light" || v === "system") {
      mode = v;
      apply();
    }
  });
}
