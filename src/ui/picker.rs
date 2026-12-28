use super::*;
#[derive(Clone, Debug)]
pub struct Picker {
    pub multiple: bool,
    pub selected: Vec<String>,
    pub query: String,
    pub page: usize,
    pub choices: Vec<String>,
    pub adding: bool,
}
impl Picker {
    pub const ROWS: usize = 7;
    pub fn new(v: &View, multiple: bool, adding: bool) -> Self {
        let selected = if multiple {
            v.prefs.candidates.clone()
        } else if v.prefs.auto {
            vec![String::new()]
        } else {
            vec![v.prefs.language.clone()]
        };
        let mut choices = vec![];
        if !multiple && !adding {
            choices.push(String::new());
        }
        let mut langs: Vec<_> = include_str!("../../assets/names.tsv")
            .lines()
            .filter_map(|s| s.split_once('\t').map(|(id, _)| id.to_owned()))
            .collect();
        langs.sort_by_key(|code| {
            let installed = v.installed.iter().any(|p| {
                catalog::languages()
                    .get(p)
                    .is_some_and(|codes| codes.contains(code))
            });
            let priority = if selected.contains(code) {
                0
            } else if installed {
                1
            } else if matches!(code.as_str(), "uk" | "en" | "ru" | "pl") {
                2
            } else {
                3
            };
            (priority, v.prefs.locale.language(code).to_lowercase())
        });
        choices.extend(langs);
        Self {
            multiple,
            selected,
            query: String::new(),
            page: 0,
            choices,
            adding,
        }
    }
    pub fn filtered(&self, l: Locale) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let mut results: Vec<_> = self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                q.is_empty()
                    || id.to_lowercase().contains(&q)
                    || if id.is_empty() {
                        l.auto().to_lowercase().contains(&q)
                    } else {
                        [Locale::Uk, Locale::En, Locale::Ru]
                            .iter()
                            .any(|loc| loc.language(id).to_lowercase().contains(&q))
                    }
            })
            .map(|(k, _)| k)
            .collect();
        if !q.is_empty() {
            results.sort_by_key(|&i| !self.choices[i].eq_ignore_ascii_case(&q));
        }
        results
    }
    pub fn pages(&self, l: Locale) -> usize {
        self.filtered(l).len().div_ceil(Self::ROWS).max(1)
    }
    pub fn pick(&mut self, idx: usize) {
        let Some(id) = self.choices.get(idx) else {
            return;
        };
        if !self.multiple {
            self.selected = vec![id.clone()];
            return;
        }
        if self.selected.contains(id) {
            self.selected.retain(|s| s != id)
        } else {
            // A detector cannot tell two writing systems of one spoken language apart.
            let base = catalog::spoken_code(id);
            self.selected.retain(|s| catalog::spoken_code(s) != base);
            self.selected.push(id.clone())
        }
    }
}
impl Ui<'_> {
    pub(super) fn picker(&mut self, pick: &Picker) {
        let p = self.p;
        let l = self.l;
        self.g.panel(0., 0., W, H, 0., 0x08091a, 140);
        self.card(200., 25., 520., 572.);
        self.text(
            227.,
            62.,
            if pick.multiple {
                l.t(
                    "Мови для автовибору",
                    "Languages to detect",
                    "Языки для автовыбора",
                )
            } else if pick.adding {
                l.t("Додати мову", "Add a language", "Добавить язык")
            } else {
                l.t("Мова диктування", "Dictation language", "Язык диктовки")
            },
            20.,
            Bold,
            p.ink,
        );
        self.mini(683., 64., Icon::Close, Action::Cancel);
        self.g.rect(224., 96., 472., 40., 9., p.accent);
        self.g.rect(225., 97., 470., 38., 8., p.bg);
        let empty = pick.query.is_empty();
        let s = if empty {
            l.t(
                "Почніть вводити назву або код мови",
                "Type a language name or code",
                "Начните вводить название или код языка",
            )
        } else {
            &pick.query
        };
        self.text(
            239.,
            116.,
            &fit(s, 412., 14., Regular),
            14.,
            Regular,
            if empty { p.sub } else { p.ink },
        );
        if !empty {
            self.mini(675., 116., Icon::Close, Action::ResetSearch)
        }
        let all = pick.filtered(l);
        if all.is_empty() {
            self.g.center(
                460.,
                308.,
                l.t("Збігів немає", "No matches", "Нет совпадений"),
                16.,
                Medium,
                p.sub,
            );
        }
        for (i, &idx) in all
            .iter()
            .skip(pick.page * Picker::ROWS)
            .take(Picker::ROWS)
            .enumerate()
        {
            let code = &pick.choices[idx];
            let a = Action::Pick(idx);
            let name = if code.is_empty() {
                l.auto()
            } else {
                l.language(code)
            };
            let y = 172. + i as f32 * 45.;
            let sel = pick.selected.contains(code);
            if sel || self.hover(a) {
                self.g.rect(
                    221.,
                    y - 21.,
                    478.,
                    42.,
                    8.,
                    if sel { p.soft } else { p.hover },
                )
            }
            let radius = if pick.multiple { 4.5 } else { 9. };
            self.g.rect(
                236.,
                y - 9.,
                18.,
                18.,
                radius,
                if sel { p.cta } else { p.sub },
            );
            if sel {
                check(&mut self.g, 245., y, 0.96, 0xffffff)
            } else {
                self.g
                    .rect(237.3, y - 7.7, 15.4, 15.4, radius - 1., p.panel)
            }
            self.text(
                268.,
                y,
                name,
                14.,
                Medium,
                if sel { p.accent } else { p.ink },
            );
            if let Some(pack) = catalog::pack_for(code, &self.v.installed).and_then(catalog::find) {
                let installed = self.v.installed.contains(&pack.name);
                let label = if installed {
                    l.t("Встановлено", "Installed", "Установлено").to_owned()
                } else {
                    format!("{:.1} MB", pack.bytes as f64 / 1e6)
                };
                self.g.right(
                    678.,
                    y,
                    &label,
                    12.5,
                    Regular,
                    if installed { p.good } else { p.muted },
                );
            }
            self.hit(221., y - 21., 478., 42., a)
        }
        self.sep(222., 480., 476.);
        if pick.multiple {
            self.text(
                228.,
                507.,
                &format!(
                    "{}  ·  {}",
                    l.t("Вибрано", "Selected", "Выбрано"),
                    pick.selected.len()
                ),
                13.,
                Medium,
                p.muted,
            );
        } else {
            self.text(228., 507., "TinyASR", 13., Medium, p.sub)
        }
        let n = pick.pages(l);
        if pick.page > 0 {
            self.mini(570., 508., Icon::Back, Action::PrevList)
        }
        self.g.center(
            621.,
            508.,
            &format!("{} / {}", pick.page + 1, n),
            13.,
            Medium,
            p.muted,
        );
        if pick.page + 1 < n {
            self.mini(676., 508., Icon::Arrow, Action::NextList)
        }
        let hint = if pick.multiple {
            l.t(
                "Виберіть щонайменше дві мови",
                "Choose at least two languages",
                "Выберите хотя бы два языка",
            )
        } else {
            l.t(
                "Один пакет може містити кілька мов",
                "One pack may include several languages",
                "В пакете может быть несколько языков",
            )
        };
        self.text(227., 557., hint, 12.5, Regular, p.sub);
        if pick.multiple && pick.selected.len() < 2 {
            self.g.rect(539., 537., 156., 40., 10., p.hover);
            self.g.center(
                617.,
                557.,
                l.t("Застосувати", "Apply", "Применить"),
                13.5,
                Medium,
                p.sub,
            );
        } else {
            self.btn(
                539.,
                537.,
                156.,
                40.,
                l.t("Застосувати", "Apply", "Применить"),
                Some(Icon::Check),
                true,
                Action::Confirm,
            )
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_filters_and_avoids_ambiguous_scripts() {
        let mut p = Picker::new(&View::default(), true, false);
        p.query = "німець".into();
        let indices = p.filtered(Locale::Ru);
        assert_eq!(indices.len(), 1);
        assert_eq!(p.choices[indices[0]], "de");
        let index = |p: &Picker, id: &str| p.choices.iter().position(|v| v == id).unwrap();
        p.pick(index(&p, "zh-Hans"));
        p.pick(index(&p, "zh-Hant"));
        assert!(p.selected.iter().any(|c| c == "zh-Hant"));
        assert!(!p.selected.iter().any(|c| c == "zh-Hans"));
        p.pick(index(&p, "ku-Sorani"));
        p.pick(index(&p, "ku-Kurmanji"));
        assert_eq!(
            p.selected.iter().filter(|s| s.starts_with("ku-")).count(),
            2
        );
        p.query = "ar".into();
        assert_eq!(p.choices[p.filtered(Locale::En)[0]], "ar");
    }
}
