// Monochrome line icons for the player chrome (M3-7). Emoji render colored
// and serif on Windows — never use them in the player UI. All icons draw in
// currentColor so hover/disabled states are pure CSS.
type P = { s?: number };

function Svg({ s, children }: P & { children: React.ReactNode }) {
  return (
    <svg
      width={s}
      height={s}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {children}
    </svg>
  );
}

export const IconPlay = ({ s = 17 }: P) => (
  <Svg s={s}>
    <path d="M7.5 4.8L19 12 7.5 19.2z" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconPause = ({ s = 17 }: P) => (
  <Svg s={s}>
    <path d="M8.5 5v14M15.5 5v14" />
  </Svg>
);
export const IconVolume = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M4 9.5v5h3.6L12 18.4V5.6L7.6 9.5H4z" fill="currentColor" stroke="none" />
    <path d="M15.4 9.4a4 4 0 0 1 0 5.2" />
  </Svg>
);
// M4.5-2 静音态（OSC 音量图标同步）
export const IconMute = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M4 9.5v5h3.6L12 18.4V5.6L7.6 9.5H4z" fill="currentColor" stroke="none" />
    <path d="M15.4 9.6l5.2 4.8M20.6 9.6l-5.2 4.8" />
  </Svg>
);
// M4.5-2 上一集/下一集
export const IconPrev = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M7.5 5v14" />
    <path d="M19 5.6v12.8L9.6 12z" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconNext = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M16.5 5v14" />
    <path d="M5 5.6v12.8L14.4 12z" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconSubs = ({ s = 17 }: P) => (
  <Svg s={s}>
    <rect x="3" y="5.5" width="18" height="13" rx="2.6" />
    <path d="M7.4 11.3h3.4M7.4 14.5h6.2M16.2 14.5h1.6" />
  </Svg>
);
export const IconAudio = ({ s = 17 }: P) => (
  <Svg s={s}>
    <path d="M9.2 17.6V6.4l10-2.2v11.2" />
    <circle cx="6.7" cy="17.6" r="2.5" />
    <circle cx="16.7" cy="15.4" r="2.5" />
  </Svg>
);
export const IconExpand = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M4.5 9.5v-5h5M19.5 9.5v-5h-5M4.5 14.5v5h5M19.5 14.5v5h-5" />
  </Svg>
);
export const IconPip = ({ s = 16 }: P) => (
  <Svg s={s}>
    <rect x="3.2" y="5" width="17.6" height="14" rx="2" />
    <rect x="12" y="11.6" width="7.2" height="5.8" rx="1.2" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconMinus = ({ s = 14 }: P) => (
  <Svg s={s}>
    <path d="M5 12h14" />
  </Svg>
);
export const IconMax = ({ s = 13 }: P) => (
  <Svg s={s}>
    <rect x="5" y="5" width="14" height="14" rx="1.6" />
  </Svg>
);
export const IconRestore = ({ s = 13 }: P) => (
  <Svg s={s}>
    <rect x="4.2" y="8.2" width="11.6" height="11.6" rx="1.5" />
    <path d="M8.2 6.2h9.6v9.6" />
  </Svg>
);
export const IconClose = ({ s = 14 }: P) => (
  <Svg s={s}>
    <path d="M6 6l12 12M18 6L6 18" />
  </Svg>
);
export const IconSpeed = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M4.6 17.2a8.6 8.6 0 1 1 14.8 0" />
    <path d="M12 12.4l3.7-3.3" />
  </Svg>
);
export const IconGear = ({ s = 15 }: P) => (
  <Svg s={s}>
    <circle cx="12" cy="12" r="3.4" />
    <path d="M12 3.4v2.5M12 18.1v2.5M3.4 12h2.5M18.1 12h2.5M5.9 5.9l1.8 1.8M16.3 16.3l1.8 1.8M18.1 5.9l-1.8 1.8M7.7 16.3l-1.8 1.8" />
  </Svg>
);
// 设置（OSC 按钮）：与同族线性描边图标统一的**双滑杆空心**风——滑道在把手
// 处断开，无实心块、无半像素重叠（v1 三滑道+实心把手太密且发糊，用户
// 2026-11-24 要求返工）。
export const IconSliders = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M4 8.7h7.6M17.1 8.7H20" />
    <path d="M4 15.3h4.3M13.8 15.3H20" />
    <circle cx="14.3" cy="8.7" r="2.4" />
    <circle cx="11" cy="15.3" r="2.4" />
  </Svg>
);
// 服务器管理（me-menu 行内编辑/删除，单色 currentColor 同族）
export const IconPencil = ({ s = 13 }: P) => (
  <Svg s={s}>
    <path d="M4 20h4L20 8l-4-4L4 16v4z" />
    <path d="M14.5 5.5L18.5 9.5" />
  </Svg>
);
export const IconTrash = ({ s = 13 }: P) => (
  <Svg s={s}>
    <path d="M4.5 6.5h15M9.5 6.5V4.2h5v2.3M6.7 6.5l.9 13.3h8.8l.9-13.3" />
    <path d="M10.3 9.8v6.8M13.7 9.8v6.8" />
  </Svg>
);
// 统计信息（设置菜单条目，柱图风，currentColor 同族）
export const IconStats = ({ s = 14 }: P) => (
  <Svg s={s}>
    <path d="M4.5 19.5h15" />
    <path d="M7.2 19.5v-5.5M12 19.5v-11M16.8 19.5v-8" />
  </Svg>
);
// AMD 补帧（设置菜单条目，星芒/插帧意象，同族风）
export const IconSparkle = ({ s = 14 }: P) => (
  <Svg s={s}>
    <path d="M12 4.5l1.7 4.3 4.3 1.7-4.3 1.7L12 16.5l-1.7-4.3L6 10.5l4.3-1.7z" />
    <path d="M18.2 15.2l.7 1.6 1.6.7-1.6.7-.7 1.6-.7-1.6-1.6-.7 1.6-.7z" />
  </Svg>
);

/* ---- 侧栏媒体库图标（M13）：同族线性描边，currentColor 上色 ---- */
export const IconHome = ({ s = 16 }: P) => (
  <Svg s={s}>
    <path d="M3.5 10.6L12 3.8l8.5 6.8V20a1 1 0 0 1-1 1h-5.2v-6.2H9.7V21H4.5a1 1 0 0 1-1-1z" />
  </Svg>
);
export const IconFilm = ({ s = 15 }: P) => (
  <Svg s={s}>
    <rect x="3" y="8" width="18" height="12" rx="2.2" />
    <path d="M3 12.4h18" />
    <path d="M7.6 8l1.8-4h5.2l1.8 4" />
    <path d="M10.2 8l1.1-4M14 8l1-4" />
  </Svg>
);
export const IconTv = ({ s = 15 }: P) => (
  <Svg s={s}>
    <rect x="3" y="6" width="18" height="12.5" rx="2.4" />
    <path d="M7.5 3.2L12 6.6l4.5-3.4" />
    <path d="M8.5 21h7" />
  </Svg>
);
export const IconBoxSet = ({ s = 15 }: P) => (
  <Svg s={s}>
    <rect x="4" y="5" width="13" height="10.5" rx="1.8" />
    <path d="M7 19h11a2 2 0 0 0 2-2V9.2" />
    <path d="M8 9h5M8 12h5" />
  </Svg>
);
export const IconMusicNote = ({ s = 15 }: P) => (
  <Svg s={s}>
    <path d="M9 17.5V6.2l10-2v11.3" />
    <ellipse cx="6.4" cy="17.6" rx="2.6" ry="2.1" />
    <ellipse cx="16.4" cy="15.6" rx="2.6" ry="2.1" />
  </Svg>
);
export const IconVideo = ({ s = 15 }: P) => (
  <Svg s={s}>
    <rect x="3" y="5" width="18" height="14" rx="2.4" />
    <path d="M10 9.2l5 2.8-5 2.8z" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconCamera = ({ s = 15 }: P) => (
  <Svg s={s}>
    <rect x="3" y="7" width="18" height="12" rx="2.2" />
    <circle cx="12" cy="13" r="3.1" />
    <path d="M8 7l1.5-2.2h5L16 7" />
  </Svg>
);
export const IconListPlay = ({ s = 15 }: P) => (
  <Svg s={s}>
    <path d="M4 7h10M4 12h8M4 17h6" />
    <path d="M15 12.2l5 2.8-5 2.8z" fill="currentColor" stroke="none" />
  </Svg>
);
export const IconFolder = ({ s = 15 }: P) => (
  <Svg s={s}>
    <path d="M3 7.6a2 2 0 0 1 2-2h4.2l2 2.6H19a2 2 0 0 1 2 2v8.2a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
  </Svg>
);

/* ---- 导航图标（SF Symbols chevron.left/right 语义，同族线性 currentColor） ----
   HIG Icons：矢量、单色、光学居中；HIG Toolbars：返回用标准 Back 符号、
   不要文字标签。chevron 顶点略向左做光学补偿，避免视觉偏右。 */
export const IconChevronLeft = ({ s = 16 }: P) => (
  <svg width={s} height={s} viewBox="0 0 24 24" fill="none"
    stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round">
    <path d="M15.2 4.8L7.6 12l7.6 7.2" />
  </svg>
);
export const IconChevronRight = ({ s = 16 }: P) => (
  <svg width={s} height={s} viewBox="0 0 24 24" fill="none"
    stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round">
    <path d="M8.8 4.8L16.4 12l-7.6 7.2" />
  </svg>
);
/** 返回按钮专用 chevron（与翻页同族语义，独立命名便于专属样式） */
export const IconBack = ({ s = 19 }: P) => <IconChevronLeft s={s} />;
