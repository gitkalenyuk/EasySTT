use crate::{
    catalog::{self, Asset},
    motion::Style,
    speech::Request,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    Uk,
    En,
    Ru,
}
impl Locale {
    pub fn t<'a>(self, ua: &'a str, en: &'a str, ru: &'a str) -> &'a str {
        match self {
            Self::Uk => ua,
            Self::En => en,
            Self::Ru => ru,
        }
    }
    pub fn native(self) -> &'static str {
        self.t("Українська", "English", "Русский")
    }
    pub fn code(self) -> &'static str {
        self.t("uk", "en", "ru")
    }
    pub fn auto(self) -> &'static str {
        self.t("Автовибір", "Automatic", "Автовыбор")
    }
    pub fn language(self, code: &str) -> &'static str {
        let col = match self {
            Self::Uk => 1,
            Self::En => 2,
            Self::Ru => 3,
        };
        include_str!("../assets/names.tsv")
            .lines()
            .find_map(|line| {
                let (id, rest) = line.split_once('\t')?;
                if id == code {
                    rest.split('\t').nth(col - 1)
                } else {
                    None
                }
            })
            .unwrap_or("—")
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    #[default]
    Bottom,
    Top,
    Corner,
    Pointer,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Hold,
    Toggle,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Output {
    #[default]
    Type,
    Copy,
    Both,
}
impl Output {
    pub fn types(self) -> bool {
        self != Self::Copy
    }
    pub fn copies(self) -> bool {
        self != Self::Type
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub modifiers: u32,
    pub key: u32,
}
impl Default for Shortcut {
    fn default() -> Self {
        Self {
            modifiers: 6,
            key: 32,
        }
    }
}
impl Shortcut {
    pub fn mouse(self) -> bool {
        matches!(self.key, 1 | 2 | 4..=6)
    }
    pub fn modifier_bit(self) -> u32 {
        match self.key {
            16 | 160 | 161 => 4,
            17 | 162 | 163 => 2,
            18 | 164 | 165 => 1,
            91 | 92 => 8,
            _ => 0,
        }
    }
    pub fn valid(self) -> bool {
        if cfg!(windows) {
            // Windows supplies a virtual key for ordinary, keypad, OEM,
            // multimedia and driver-mapped buttons. Esc remains the cancel key.
            return self.modifiers <= 15
                && (self.mouse() || (8..=254).contains(&self.key))
                && !matches!(self.key, 27 | 0xe5 | 0xe7)
                && !(self.modifiers == 3 && self.key == 46)
                && !(self.modifiers == 1 && self.key == 115)
                && self.modifiers & self.modifier_bit() == 0;
        }
        if self.modifiers > 15 || self.modifiers == 0 && !matches!(self.key,112..=122|124..=135) {
            return false;
        }
        if (self.modifiers == 3 && self.key == 46) || (self.modifiers == 1 && self.key == 115) {
            return false;
        }
        matches!(self.key,32|33..=40|45|46|48..=57|65..=90|96..=105|112..=122|124..=135|186..=192|219..=222)
    }
    pub fn names(self, l: Locale) -> Vec<String> {
        let mut keys = vec![];
        for (mask, label) in [(2, "Ctrl"), (4, "Shift"), (1, "Alt"), (8, "Win")] {
            if self.modifiers & mask != 0 {
                #[cfg(target_os = "macos")]
                let label = match mask {
                    8 => "Cmd",
                    1 => "Option",
                    _ => label,
                };
                #[cfg(target_os = "linux")]
                let label = if mask == 8 { "Super" } else { label };
                keys.push(label.to_owned())
            }
        }
        keys.push(match self.key {
            1 => l.t("Ліва кнопка", "Left mouse", "Левая кнопка").into(),
            2 => l.t("Права кнопка", "Right mouse", "Правая кнопка").into(),
            4 => l.t("Коліщатко", "Middle mouse", "Колёсико").into(),
            5 => l.t("Миша 4", "Mouse 4", "Мышь 4").into(),
            6 => l.t("Миша 5", "Mouse 5", "Мышь 5").into(),
            8 => "Backspace".into(),
            9 => "Tab".into(),
            13 => "Enter".into(),
            16 => "Shift".into(),
            17 => "Ctrl".into(),
            18 => "Alt".into(),
            19 => "Pause".into(),
            20 => "Caps Lock".into(),
            32 => l.t("Пробіл", "Space", "Пробел").into(),
            33 => "PgUp".into(),
            34 => "PgDn".into(),
            35 => "End".into(),
            36 => "Home".into(),
            37..=40 => ["←", "↑", "→", "↓"][self.key as usize - 37].into(),
            44 => "PrtSc".into(),
            45 => "Ins".into(),
            46 => "Del".into(),
            91 => "L Win".into(),
            92 => "R Win".into(),
            93 => "Menu".into(),
            96..=105 => format!("Num {}", self.key - 96),
            106..=111 => format!(
                "Num {}",
                ["*", "+", ",", "−", ".", "/"][self.key as usize - 106]
            ),
            112..=135 => format!("F{}", self.key - 111),
            144 => "Num Lock".into(),
            145 => "Scroll Lock".into(),
            160..=165 => ["L Shift", "R Shift", "L Ctrl", "R Ctrl", "L Alt", "R Alt"]
                [self.key as usize - 160]
                .into(),
            166..=183 => [
                "Back",
                "Forward",
                "Refresh",
                "Stop",
                "Search",
                "Favorites",
                "Browser",
                "Mute",
                "Vol −",
                "Vol +",
                "Next",
                "Previous",
                "Stop media",
                "Play / Pause",
                "Mail",
                "Media",
                "App 1",
                "App 2",
            ][self.key as usize - 166]
                .into(),
            186..=192 => [";", "=", ",", "-", ".", "/", "ˋ"][self.key as usize - 186].into(),
            219..=222 => ["[", "\\", "]", "'"][self.key as usize - 219].into(),
            ch @ (48..=57 | 65..=90) => char::from_u32(ch).unwrap_or('?').to_string(),
            ch => format!("VK {ch:02X}"),
        });
        keys
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub setup: bool,
    pub locale: Locale,
    pub theme: Theme,
    pub shortcut: Shortcut,
    #[cfg(windows)]
    pub secondary: Option<Shortcut>,
    pub mode: Mode,
    pub output: Output,
    pub live_typing: bool,
    pub style: Style,
    pub show_indicator: bool,
    pub position: Position,
    pub auto: bool,
    pub language: String,
    pub candidates: Vec<String>,
    pub microphone: Option<String>,
    pub history: bool,
    pub paragraphs: bool,
    pub fast: bool,
    pub start_hidden: bool,
    pub reduce_motion: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            setup: false,
            locale: Locale::Uk,
            theme: Theme::System,
            shortcut: Shortcut::default(),
            #[cfg(windows)]
            secondary: None,
            mode: Mode::Hold,
            output: Output::Type,
            live_typing: false,
            style: Style::Pulse,
            show_indicator: true,
            position: Position::Bottom,
            auto: true,
            language: "uk".into(),
            candidates: vec!["uk".into(), "en".into(), "ru".into()],
            microphone: None,
            history: false,
            paragraphs: true,
            fast: false,
            start_hidden: true,
            reduce_motion: false,
        }
    }
}
impl Prefs {
    pub fn sanitize(&mut self) {
        if !self.shortcut.valid() || self.shortcut.mouse() {
            self.shortcut = Shortcut::default()
        }
        #[cfg(windows)]
        if self
            .secondary
            .is_some_and(|s| !s.valid() || s == self.shortcut)
        {
            self.secondary = None;
        }
        if catalog::pack_for(&self.language, &[]).is_none() {
            self.language = "uk".into()
        }
        let mut keep = std::collections::BTreeSet::new();
        self.candidates.retain(|c| {
            catalog::pack_for(c, &[]).is_some() && keep.insert(catalog::spoken_code(c).to_owned())
        });
        if self.candidates.is_empty() {
            self.candidates.push(self.language.clone())
        }
        if self.auto && self.candidates.len() < 2 {
            self.auto = false;
            self.language = self.candidates[0].clone()
        }
    }
    pub fn read(dir: &Path) -> Self {
        let mut p: Self = std::fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        p.sanitize();
        p
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        atomic_write(
            &dir.join("settings.json"),
            &serde_json::to_vec_pretty(&self)?,
        )
    }
    pub fn lang_name(&self) -> &'static str {
        if self.auto {
            self.locale.auto()
        } else {
            self.locale.language(&self.language)
        }
    }
    pub fn plan(&self, installed: &[String]) -> Vec<String> {
        let mut packs = vec![];
        let names = if self.auto {
            self.candidates.as_slice()
        } else {
            std::slice::from_ref(&self.language)
        };
        let mut sorted = names.to_vec();
        // Prefer shared packs before choosing where to get English or Bengali.
        sorted.sort_by_key(|s| matches!(s.as_str(), "en" | "bn" | "fa"));
        for code in sorted {
            let mut preferred = packs.clone();
            preferred.extend_from_slice(installed);
            if let Some(name) = catalog::pack_for(&code, &preferred)
                && !packs.iter().any(|id| id == name)
            {
                packs.push(name.into());
            }
        }
        packs
    }
    pub fn assets(&self, installed: &[String]) -> Vec<&'static Asset> {
        catalog::required(&self.plan(installed), self.auto, self.paragraphs)
    }
    pub fn request(&self, installed: &[String]) -> Request {
        let packs = self
            .plan(installed)
            .into_iter()
            .map(|name| {
                let codes = catalog::languages()[&name].clone();
                (name, codes)
            })
            .collect();
        Request {
            language: self.language.clone(),
            candidates: if self.auto {
                self.candidates.clone()
            } else {
                vec![]
            },
            packs,
            paragraphs: self.paragraphs,
            fast: self.fast,
        }
    }
}
pub fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?
    }
    let tmp = path.with_extension(format!("{}-tmp", std::process::id()));
    std::fs::write(&tmp, data)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_private_and_key_valid() {
        let p = Prefs::default();
        assert!(!p.history && !p.output.copies() && p.output.types());
        assert_eq!(
            p.shortcut.names(Locale::Uk).join(" + "),
            "Ctrl + Shift + Пробіл"
        );
        assert!(p.shortcut.valid());
        for (m, k) in [(0, 0), (0, 27), (3, 46), (1, 115), (65, 46)] {
            assert!(
                !Shortcut {
                    modifiers: m,
                    key: k
                }
                .valid()
            )
        }
        #[cfg(windows)]
        for key in [
            1, 2, 4, 5, 6, 8, 9, 13, 16, 19, 20, 32, 65, 123, 135, 162, 165, 176, 179, 226,
        ] {
            assert!(Shortcut { key, modifiers: 0 }.valid());
        }
    }
    #[test]
    fn selected_languages_reuse_packages() {
        let mut prefs = Prefs::default();
        assert_eq!(prefs.plan(&[]), [catalog::TRIO]);
        prefs.candidates = vec!["en".into(), "pt".into()];
        assert_eq!(prefs.plan(&[]), ["en-es-it-pt.tzf.gz"]);
        prefs.candidates.push("uk".into());
        assert_eq!(prefs.plan(&[]).len(), 2);
        prefs.auto = false;
        prefs.language = "en".into();
        assert_eq!(prefs.plan(&["en-km.tzf.gz".into()]), ["en-km.tzf.gz"]);
        prefs.auto = true;
        prefs.candidates = vec!["../evil".into()];
        prefs.sanitize();
        assert!(!prefs.auto);
    }
    #[test]
    fn localized_names() {
        for lang in catalog::languages().values().flatten() {
            for l in [Locale::Uk, Locale::En, Locale::Ru] {
                assert_ne!(l.language(lang), "—", "{lang}");
            }
        }
    }
}
