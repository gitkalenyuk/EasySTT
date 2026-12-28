use super::*;
impl Ui<'_> {
    pub(super) fn setup(&mut self) {
        let v = self.v;
        let l = self.l;
        let p = self.p;
        self.g.rect(0., 0., W, 72., 0., p.panel);
        self.sep(0., 71., W);
        logo(&mut self.g, 31., 17., 38.);
        self.text(81., 35., "EasySTT", 21., Bold, p.ink);
        let step = match v.page {
            Page::Welcome => 0,
            Page::Models => 1,
            _ => 2,
        };
        for (i, page) in [Page::Welcome, Page::Models, Page::Practice]
            .into_iter()
            .enumerate()
        {
            let x = 263. + i as f32 * 166.;
            self.g.dot(
                x,
                36.,
                12.,
                if step == i {
                    p.cta
                } else if i < step {
                    p.goodbg
                } else {
                    p.hover
                },
                255,
            );
            if i < step {
                check(&mut self.g, x, 36., 1., p.good)
            } else {
                self.g.center(
                    x,
                    36.,
                    &(i + 1).to_string(),
                    12.,
                    Bold,
                    if i == step { 0xffffff } else { p.sub },
                );
            }
            self.text(
                x + 20.,
                35.,
                page.label(l),
                13.,
                Medium,
                if i == step { p.ink } else { p.sub },
            );
            if i < step && v.progress.is_none() {
                self.hit(x - 12., 18., 139., 36., Action::Go(page))
            }
        }
        self.mini(
            868.,
            36.,
            if v.dark() { Icon::Sun } else { Icon::Moon },
            Action::CycleTheme,
        );
        match v.page {
            Page::Welcome => self.welcome(),
            Page::Models => self.setup_models(),
            _ => self.practice(),
        }
        self.g.rect(0., 548., W, 74., 0., p.panel);
        self.sep(0., 548., W);
        if step == 0 {
            icon(&mut self.g, Icon::Shield, 46., 585., 18., p.good);
            self.text(
                63.,
                584.,
                l.t(
                    "Аудіо залишається на цьому комп’ютері",
                    "Audio stays on this computer",
                    "Аудио остаётся на этом компьютере",
                ),
                13.,
                Regular,
                p.muted,
            );
        } else if v.progress.is_none() {
            self.btn(
                36.,
                564.,
                118.,
                41.,
                l.t("Назад", "Back", "Назад"),
                Some(Icon::Back),
                false,
                Action::Previous,
            );
        }
        let (label, ic, act) = if v.progress.is_some() {
            (
                l.t("Скасувати", "Cancel", "Отменить").to_string(),
                Icon::Close,
                Action::CancelDownload,
            )
        } else if step == 1 && v.verify_needed && v.pending_bytes == 0 {
            (v.repair_label().into(), Icon::Refresh, Action::Download)
        } else if step == 1 && !v.ready() {
            (
                format!(
                    "{} · {:.1} MB",
                    l.t("Завантажити", "Download", "Скачать"),
                    v.pending_bytes as f64 / 1e6
                ),
                Icon::Download,
                Action::Download,
            )
        } else if step == 2 {
            (
                l.t("Завершити", "Finish setup", "Завершить").into(),
                Icon::Check,
                Action::Finish,
            )
        } else {
            (
                l.t("Продовжити", "Continue", "Продолжить").into(),
                Icon::Arrow,
                Action::Next,
            )
        };
        let w = (width(&label, 14., Medium) + 58.).max(156.);
        self.btn(884. - w, 564., w, 41., &label, Some(ic), true, act);
    }
    fn welcome(&mut self) {
        let p = self.p;
        let l = self.l;
        self.g.rect(36., 101., 848., 272., 19., p.hero);
        self.wave(467., 241., 395., 74.);
        keys(&mut self.g, 537., 104., 270.);
        self.text(
            73.,
            160.,
            l.t(
                "Друкуйте голосом",
                "Type with your voice",
                "Печатайте голосом",
            ),
            33.,
            Bold,
            p.ink,
        );
        self.text(
            74.,
            212.,
            l.t(
                "Затисніть клавіші та говоріть. Відпустіть,",
                "Hold the shortcut and speak. Release it",
                "Зажмите клавиши и говорите. Отпустите,",
            ),
            16.,
            Regular,
            p.muted,
        );
        self.text(
            74.,
            238.,
            l.t(
                "щоб вставити текст у вибране поле.",
                "to type into the selected field.",
                "чтобы вставить текст в выбранное поле.",
            ),
            16.,
            Regular,
            p.muted,
        );
        self.keycaps(74., 305., 365.);
        self.card(36., 396., 848., 92.);
        self.title_row(
            61.,
            442.,
            Icon::Languages,
            l.t("Мова інтерфейсу", "Interface language", "Язык интерфейса"),
            l.t(
                "Мови диктування виберете далі",
                "Choose dictation languages next",
                "Языки диктовки выберете дальше",
            ),
        );
        self.locale(507., 423., 351.);
    }
    fn setup_models(&mut self) {
        let l = self.l;
        let p = self.p;
        let v = self.v;
        self.text(
            75.,
            127.,
            l.t(
                "Якою мовою ви говорите?",
                "Which language do you speak?",
                "На каком языке вы говорите?",
            ),
            29.,
            Bold,
            p.ink,
        );
        self.text(76.,167.,l.t("Автовибір визначає одну мову на запис. Для коротких фраз можна вибрати її вручну.",
            "Automatic mode picks one language per recording. Pick it manually for short phrases.",
            "Автовыбор определяет один язык за запись. Для коротких фраз его можно задать вручную."),14.5,Regular,p.muted);
        self.card(74., 202., 772., if v.prefs.auto { 149. } else { 80. });
        self.title_row(
            98.,
            242.,
            Icon::Languages,
            l.t("Мова диктування", "Dictation language", "Язык диктовки"),
            "",
        );
        self.select(498., 223., 324., v.prefs.lang_name(), Action::Language);
        if v.prefs.auto {
            self.sep(98., 279., 724.);
            self.title_row(
                98.,
                314.,
                Icon::Check,
                l.t("Визначати серед", "Choose from", "Определять среди"),
                "",
            );
            self.select(483., 295., 339., &v.candidates(), Action::AutoLanguages);
        }
        let y = if v.prefs.auto { 370. } else { 303. };
        self.card(74., y, 772., 112.);
        self.title_row(
            98.,
            y + 34.,
            Icon::Chip,
            "TinyASR",
            l.t(
                "Моделі завантажуються з Hugging Face",
                "Models are downloaded from Hugging Face",
                "Модели загружаются с Hugging Face",
            ),
        );
        self.btn(
            664.,
            y + 16.,
            158.,
            36.,
            "GPL-3.0-or-later",
            Some(Icon::Link),
            false,
            Action::License,
        );
        if v.progress.is_some() {
            self.progress(98., y + 74., 724.)
        } else {
            self.g.dot(
                105.,
                y + 82.,
                3.7,
                if v.ready() { p.good } else { p.accent },
                255,
            );
            let line = if v.ready() {
                l.t(
                    "Готово до роботи офлайн",
                    "Ready to work offline",
                    "Готово к работе офлайн",
                )
                .into()
            } else if v.verify_needed && v.pending_bytes == 0 {
                v.repair_info().into()
            } else {
                format!(
                    "{}  ·  {:.1} MB  ·  {}",
                    l.t("Потрібно завантажити", "Download size", "Нужно загрузить"),
                    v.pending_bytes as f64 / 1e6,
                    l.t(
                        "Далі можна працювати без інтернету",
                        "Works offline after setup",
                        "Затем можно работать без интернета"
                    )
                )
            };
            self.text(119., y + 81., &line, 13., Medium, p.muted);
        }
    }
    fn practice(&mut self) {
        let l = self.l;
        let p = self.p;
        let v = self.v;
        self.text(
            75.,
            121.,
            l.t(
                "Спробуйте продиктувати фразу",
                "Try a short sentence",
                "Попробуйте продиктовать фразу",
            ),
            28.,
            Bold,
            p.ink,
        );
        self.text(
            76.,
            158.,
            l.t(
                "Під час перевірки результат з’явиться лише тут. Звук не зберігається.",
                "During this test, text appears only here. Recordings are never saved.",
                "Во время проверки результат появится только здесь. Аудио не сохраняется.",
            ),
            14.5,
            Regular,
            p.muted,
        );
        self.card(74., 190., 772., 143.);
        self.title_row(
            98.,
            226.,
            Icon::Mic,
            l.t("Мікрофон", "Microphone", "Микрофон"),
            "",
        );
        self.select(461., 207., 361., v.mic(), Action::Microphone);
        self.sep(98., 261., 724.);
        self.title_row(
            98.,
            297.,
            Icon::Keyboard,
            l.t("Гарячі клавіші", "Shortcut", "Горячие клавиши"),
            if v.conflict {
                l.t(
                    "Уже зайняті. Виберіть інші",
                    "Already taken. Choose another",
                    "Уже заняты. Выберите другие",
                )
            } else {
                l.t(
                    "Затисніть для запису",
                    "Hold to record",
                    "Удерживайте для записи",
                )
            },
        );
        self.hotkey(569., 297., 253.);
        self.card(74., 352., 772., 128.);
        if v.test_text.is_empty() && !v.listening() {
            self.text(
                102.,
                393.,
                l.t("Наприклад, скажіть", "Try saying", "Например, скажите"),
                13.,
                Medium,
                p.sub,
            );
            self.text(
                102.,
                432.,
                l.t(
                    "«Нагадаю про зустріч завтра вранці»",
                    "“I’ll remind you about the meeting tomorrow.”",
                    "«Напомню о встрече завтра утром»",
                ),
                18.,
                Medium,
                p.ink,
            );
        } else {
            self.result(99., 366., 493., 3);
            if !v.listening() {
                self.hit(92., 358., 511., 110., Action::Details(TextSource::Recent));
            }
        }
        self.test_action(645., 395., 176.);
    }
    pub(super) fn result(&mut self, x: f32, y: f32, w: f32, lines: usize) {
        if self.v.listening() && self.v.test_text.is_empty() {
            let state = if self.v.status == Status::Listening {
                Phase::Live
            } else {
                Phase::Processing
            };
            let style = if self.v.prefs.style == Style::Off {
                Style::Pulse
            } else {
                self.v.prefs.style
            };
            Indicator {
                style,
                phase: state,
                meter: &self.v.meter,
                elapsed: self.v.elapsed,
            }
            .paint_motion(&mut self.g, x + w / 2., y + 49., self.v.prefs.reduce_motion);
            return;
        }
        let s = self.v.test_text.replace(['\n', '\r'], " ");
        if self.v.listening() {
            // Keep the newest words visible in the small practice panel.
            let rev: String = s.chars().rev().take(512).collect();
            let mut rest = rev.as_str();
            let mut rows = Vec::new();
            for _ in 0..lines {
                if rest.is_empty() {
                    break;
                }
                let mut line = fit(rest, w, 15., Regular);
                if rest != line {
                    line.pop();
                    if let Some(k) = line.rfind(' ') {
                        line.truncate(k);
                    }
                }
                rest = rest.strip_prefix(&line).unwrap_or_default().trim_start();
                rows.push(line.chars().rev().collect::<String>());
            }
            for (row, line) in rows.iter().rev().enumerate() {
                self.text(
                    x,
                    y + 21. + row as f32 * 24.,
                    line,
                    15.,
                    Regular,
                    self.p.ink,
                );
            }
            return;
        }
        self.preview(&s, x, y, w, lines)
    }
    fn preview(&mut self, mut rest: &str, x: f32, y: f32, w: f32, lines: usize) {
        for row in 0..lines {
            if rest.is_empty() {
                break;
            }
            let mut line = fit(rest, w, 15., Regular);
            if rest != line && row + 1 < lines {
                if let Some(k) = line.rfind(' ') {
                    line.truncate(k)
                } else if line.ends_with('…') {
                    line.pop();
                }
            }
            self.text(
                x,
                y + 21. + row as f32 * 24.,
                &line,
                15.,
                Regular,
                self.p.ink,
            );
            rest = rest.strip_prefix(&line).unwrap_or_default().trim_start();
        }
    }
    pub(super) fn transcript(&mut self, source: TextSource, text: &str) {
        let l = self.l;
        let p = self.p;
        self.g.panel(0., 0., W, H, 0., 0x08091a, 140);
        self.card(110., 59., 700., 504.);
        self.text(
            138.,
            94.,
            l.t("Розпізнаний текст", "Transcript", "Распознанный текст"),
            20.,
            Bold,
            p.ink,
        );
        let (subtitle, copy) = match source {
            TextSource::Recent => (
                l.t(
                    "Тимчасовий результат",
                    "Temporary result",
                    "Временный результат",
                )
                .to_owned(),
                Action::CopyTest,
            ),
            TextSource::Saved(i) => {
                let row = &self.v.entries[i];
                (
                    format!("{}    ·    {}", row.at, l.language(&row.code)),
                    Action::Copy(i),
                )
            }
        };
        self.text(138., 120., &subtitle, 13., Regular, p.muted);
        self.sep(138., 143., 644.);
        // Native host places a selectable, scrolling Unicode control over this preview.
        // Keep the text readable for offscreen rendering and low-resource fallback.
        self.preview(&text.replace(['\r', '\n'], " "), 140., 159., 601., 12);
        self.sep(138., 480., 644.);
        self.btn(
            138.,
            501.,
            136.,
            40.,
            l.t("Закрити", "Close", "Закрыть"),
            None,
            false,
            Action::Cancel,
        );
        self.btn(
            585.,
            501.,
            197.,
            40.,
            l.t("Копіювати все", "Copy all", "Копировать всё"),
            Some(Icon::Copy),
            true,
            copy,
        );
    }
}
