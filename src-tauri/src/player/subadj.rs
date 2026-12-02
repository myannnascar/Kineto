//! M3-4 subtitle adjustment: user preferences (persisted in the config dir)
//! applied to mpv's `sub-*` properties. Re-applied after every loadfile so
//! new items (and PGS re-renders) pick them up without re-adding tracks.
use crate::player::core::PlayerCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SubAdj {
    pub delay_ms: i64,
    pub font_size: i32,
    pub pos: i32,
    pub color: String,
    pub border_color: String,
    pub back_color: String,
}

impl Default for SubAdj {
    fn default() -> Self {
        Self {
            delay_ms: 0,
            font_size: 55, // mpv's own default
            // mpv sub-pos 语义（libmpv 实测默认 100.0）：0=画面顶，100=画面底。
            // 旧默认 10 是把它误读成“距底 10%”，实为“距顶 10%”——把全部
            // 字幕事件压进顶部窄带重叠（2026-11-24 用户 bug 报告，钢炼 FA E1）。
            pos: 100,
            color: "#FFFFFF".into(),
            // mpv 实测（M3-4）：set_property_string 只接受 #RRGGBB / #AARRGGBB
            // （AARRGGBB 读回也是这个写法，FF=不透明）；"name|alpha" 报 -9。
            border_color: "#FF000000".into(),
            // 底衬＝黑色软阴影（实测 libass 下 back-color 只当阴影色用，
            // 硬盒需 border-style=box，而它运行时不可写）。默认中等黑。
            back_color: "#A0000000".into(),
        }
    }
}

impl SubAdj {
    /// Hard clamps — the frontend sliders are the UX bound, this is the guard.
    pub fn clamp(&mut self) {
        self.delay_ms = self.delay_ms.clamp(-10_000, 10_000);
        self.font_size = self.font_size.clamp(10, 200);
        self.pos = self.pos.clamp(0, 100);
        for s in [
            &mut self.color,
            &mut self.border_color,
            &mut self.back_color,
        ] {
            s.retain(|c| c.is_ascii_alphanumeric() || "#|/ ".contains(c));
        }
    }

    /// 底衬可见性：#AARRGGBB 的 AA==00 即“无底衬”。
    #[allow(dead_code)]
    fn back_visible(&self) -> bool {
        !(self.back_color.starts_with('#')
            && self.back_color.len() == 9
            && &self.back_color[1..3] == "00")
    }

    /// 实测（M3-4）：六个属性都可运行时写并即时重渲染；但 libass 下
    /// back-color 的可见形态是字后软底（阴影通道，字号越大越接近盒子）——
    /// border-style=box 才是硬盒，可它运行时不可写（STRING/INT64 都 -9，
    /// force-style 的 BorderStyle=3 对转换型字幕也无效），故接受软底衬观感，
    /// UI 只提供黑色不透明度梯度。set_int 留在 core 备用（M4）。
    pub fn apply(&self, p: &mut PlayerCore) -> Result<(), String> {
        p.set("sub-delay", &format!("{}", self.delay_ms as f64 / 1000.0))?;
        p.set("sub-font-size", &self.font_size.to_string())?;
        p.set("sub-pos", &self.pos.to_string())?;
        p.set("sub-color", &self.color)?;
        p.set("sub-border-color", &self.border_color)?;
        p.set("sub-back-color", &self.back_color)
    }

    fn file(config_dir: &Path) -> std::path::PathBuf {
        config_dir.join("subadjust.json")
    }

    pub fn load(config_dir: &Path) -> Self {
        let mut adj: SubAdj = fs::read_to_string(Self::file(config_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // One-time migration of the buggy old default (pos=10 = 顶部 10% 窄带，
        // 字幕全部堆到画面顶端互相重叠) → mpv 的真实默认 100（底部）。
        if adj.pos == 10 {
            adj.pos = 100;
            adj.save(config_dir);
        }
        adj
    }

    pub fn save(&self, config_dir: &Path) {
        let _ = fs::create_dir_all(config_dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::file(config_dir), s);
        }
    }
}
