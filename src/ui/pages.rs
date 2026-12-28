use super::*;
const L: f32 = 221.;
const WIDTH: f32 = 672.;
impl Ui<'_> {
    pub(super) fn shell(&mut self) {
        let p = self.p;
        let l = self.l;
        let v = self.v;
        self.g.rect(0., 0., 194., H, 0., p.panel);
        self.g.rect(194., 0., W - 194., 62., 0., p.panel);
        self.g.rect(193., 0., 1., H, 0., p.line);
        self.sep(0., 61., W);
        logo(&mut self.g, 20., 13., 36.);
        self.text(67., 30., "EasySTT", 21., Bold, p.ink);
        for (i, (page, ic)) in [
            (Page::Home, Icon::Home),
            (Page::Speech, Icon::Languages),
            (Page::Recording, Icon::Keyboard),
            (Page::Appearance, Icon::Eye),
            (Page::History, Icon::History),
            (Page::General, Icon::Settings),
        ]
        .into_iter()
        .enumerate()
        {
            let y = if page == Page::General {
                494.
            } else {
                105. + i as f32 * 49.
            };
            let active = v.page == page;
            let act = Action::Go(page);
            let ink = if active { p.accent } else { p.muted };
            if active || self.hover(act) {
                self.g.rect(
                    12.,
                    y - 21.,
                    169.,
                    42.,
                    10.,
                    if active { p.soft } else { p.hover },
                )
            }
            icon(&mut self.g, ic, 35., y, 19., ink);
            self.text(
                53.,
                y - 1.,
                page.label(l),
                13.5,
                if active { Bold } else { Medium },
                ink,
            );
            self.hit(12., y - 21., 169., 42., act)
        }
        self.sep(22., 524., 149.);
        self.text(
            24.,
            551.,
            "GitHub",
            13.,
            Medium,
            if self.hover(Action::GitHub) {
                p.accent
            } else {
                p.muted
            },
        );
        icon(&mut self.g, Icon::Link, 155., 551., 15., p.sub);
        self.hit(15., 534., 160., 33., Action::GitHub);
        self.text(
            24.,
            590.,
            &format!("EasySTT  {VERSION}"),
            12.,
            Regular,
            p.sub,
        );
        self.text(L, 30., v.page.label(l), 17., Bold, p.ink);
        self.status(798., 31.);
        self.mini(
            829.,
            31.,
            if v.dark() { Icon::Sun } else { Icon::Moon },
            Action::CycleTheme,
        );
        self.mini(
            872.,
            31.,
            if v.paused { Icon::Play } else { Icon::Pause },
            Action::Pause,
        );
        match v.page {
            Page::Home => self.home(),
            Page::Speech => self.speech(),
            Page::Recording => self.recording(),
            Page::Appearance => self.appearance(),
            Page::History => self.history(),
            _ => self.general(),
        }
    }
    fn home(&mut self) {
        let v = self.v;
        let p = self.p;
        let l = self.l;
        self.g.rect(L, 88., WIDTH, 229., 17., p.hero);
        self.wave(603., 204., 268., 55.);
        keys(&mut self.g, 629., 92., 220.);
        let hold = v.prefs.mode == Mode::Hold;
        let heading = if v.paused {
            l.t("Запис на паузі", "Dictation paused", "Запись на паузе")
        } else if !v.ready() {
            l.t("Потрібна модель", "Get a speech model", "Нужна модель")
        } else if v.conflict {
            l.t("Клавіші зайняті", "Shortcut in use", "Клавиши заняты")
        } else if hold {
            l.t(
                "Затисніть і говоріть",
                "Hold to speak",
                "Зажмите и говорите",
            )
        } else {
            l.t(
                "Натисніть і говоріть",
                "Press to speak",
                "Нажмите и говорите",
            )
        };
        self.text(L + 29., 130., heading, 27., Bold, p.ink);
        self.keycaps(L + 31., 190., 326.);
        #[cfg(windows)]
        if let Some(extra) = v.prefs.secondary {
            let label = if v.secondary_conflict {
                l.t(
                    "Друга комбінація зайнята",
                    "Second shortcut in use",
                    "Вторая комбинация занята",
                )
                .to_owned()
            } else {
                format!("{} {}", l.t("або", "or", "или"), extra.names(l).join(" + "))
            };
            self.text(
                L + 31.,
                224.,
                &fit(&label, 329., 12.5, Medium),
                12.5,
                Medium,
                if v.secondary_conflict {
                    p.bad
                } else {
                    p.accent
                },
            );
        }
        if v.paused {
            self.btn(
                L + 29.,
                243.,
                170.,
                40.,
                l.t("Продовжити", "Resume", "Продолжить"),
                Some(Icon::Play),
                true,
                Action::Pause,
            )
        } else if !v.ready() {
            self.btn(
                L + 29.,
                243.,
                196.,
                40.,
                l.t("До моделей", "Manage models", "К моделям"),
                Some(Icon::Download),
                true,
                Action::Go(Page::Speech),
            )
        } else if v.conflict {
            self.btn(
                L + 29.,
                243.,
                212.,
                40.,
                l.t("Змінити клавіші", "Change shortcut", "Сменить клавиши"),
                Some(Icon::Keyboard),
                true,
                Action::Go(Page::Recording),
            )
        } else {
            let live = v.prefs.live_typing && v.prefs.output.types();
            let end = if live {
                l.t(
                    "Текст з’являється, поки ви говорите",
                    "Text appears as you speak",
                    "Текст появляется, пока вы говорите",
                )
            } else if hold {
                l.t(
                    "Відпустіть клавіші",
                    "Release the keys",
                    "Отпустите клавиши",
                )
            } else {
                l.t("Натисніть ще раз", "Press again", "Нажмите ещё раз")
            };
            let dest = match v.prefs.output {
                _ if live && hold => l.t(
                    "Відпустіть клавіші, щоб завершити.",
                    "Release the keys to finish.",
                    "Отпустите клавиши, чтобы завершить.",
                ),
                _ if live => l.t(
                    "Натисніть ще раз, щоб завершити.",
                    "Press again to finish.",
                    "Нажмите ещё раз, чтобы завершить.",
                ),
                Output::Type => l.t(
                    "Текст з’явиться в активному полі.",
                    "Text will appear in the active field.",
                    "Текст появится в активном поле.",
                ),
                Output::Copy => l.t(
                    "Текст залишиться в буфері обміну.",
                    "Text will go to your clipboard.",
                    "Текст останется в буфере обмена.",
                ),
                Output::Both => l.t(
                    "Текст потрапить у поле та буфер.",
                    "Text will go to the field and clipboard.",
                    "Текст попадёт в поле и буфер.",
                ),
            };
            self.text(L + 30., 248., &format!("{end}."), 14.5, Regular, p.muted);
            self.text(L + 30., 271., dest, 14.5, Regular, p.muted)
        }
        self.card(L, 335., WIDTH, 125.);
        self.title_row(
            L + 20.,
            368.,
            Icon::Languages,
            l.t("Мова диктування", "Dictation language", "Язык диктовки"),
            "",
        );
        self.select(552., 349., 321., v.prefs.lang_name(), Action::Language);
        self.sep(L + 20., 397., WIDTH - 40.);
        self.title_row(
            L + 20.,
            428.,
            Icon::Mic,
            l.t("Мікрофон", "Microphone", "Микрофон"),
            "",
        );
        self.select(552., 409., 321., v.mic(), Action::Microphone);
        self.card(L, 478., WIDTH, 117.);
        if v.test_text.is_empty() && !v.listening() {
            self.text(
                L + 23.,
                512.,
                l.t("Пробна диктовка", "Try dictation", "Пробная диктовка"),
                16.,
                Bold,
                p.ink,
            );
            self.text(
                L + 23.,
                542.,
                l.t(
                    "Перевірте, як звучить ваш голос для моделі.",
                    "Check how well the model hears you.",
                    "Проверьте, как модель слышит ваш голос.",
                ),
                13.5,
                Regular,
                p.muted,
            );
            self.text(
                L + 23.,
                565.,
                l.t(
                    "Результат з’явиться лише тут.",
                    "The result stays in this window.",
                    "Результат появится только здесь.",
                ),
                13.5,
                Regular,
                p.muted,
            );
            self.test_action(693., 516., 178.);
        } else if v.listening() {
            self.result(L + 14., 486., 410., 3);
            self.test_action(693., 516., 178.);
        } else {
            self.result(L + 20., 488., 503., 3);
            self.mini(804., 536., Icon::Copy, Action::CopyTest);
            self.mini(851., 536., Icon::Close, Action::ClearTest);
            self.hit(
                L + 12.,
                486.,
                520.,
                100.,
                Action::Details(TextSource::Recent),
            );
        }
    }
    fn speech(&mut self) {
        let v = self.v;
        let p = self.p;
        let l = self.l;
        self.card(L, 87., WIDTH, 213.);
        self.title_row(
            L + 20.,
            124.,
            Icon::Languages,
            l.t("Мова диктування", "Dictation language", "Язык диктовки"),
            "",
        );
        self.select(559., 105., 313., v.prefs.lang_name(), Action::Language);
        self.sep(L + 20., 158., WIDTH - 40.);
        self.title_row(
            L + 20.,
            193.,
            Icon::Check,
            l.t(
                "Мови для автовибору",
                "Auto-detect from",
                "Языки для автовыбора",
            ),
            l.t(
                "Одна мова на запис",
                "One language per recording",
                "Один язык на запись",
            ),
        );
        self.select(545., 174., 327., &v.candidates(), Action::AutoLanguages);
        self.sep(L + 20., 227., WIDTH - 40.);
        if v.progress.is_some() {
            self.progress(L + 21., 252., 450.);
            self.btn(
                731.,
                243.,
                140.,
                38.,
                l.t("Скасувати", "Cancel", "Отменить"),
                None,
                false,
                Action::CancelDownload,
            )
        } else {
            let msg = if v.ready() {
                l.t(
                    "Усі потрібні моделі встановлено",
                    "Required models are installed",
                    "Нужные модели установлены",
                )
                .into()
            } else if v.verify_needed && v.pending_bytes == 0 {
                v.repair_info().into()
            } else {
                format!(
                    "{} · {:.1} MB",
                    l.t("Потрібні файли", "Required files", "Нужны файлы"),
                    v.pending_bytes as f64 / 1e6
                )
            };
            icon(
                &mut self.g,
                if v.ready() {
                    Icon::Shield
                } else {
                    Icon::Download
                },
                L + 36.,
                263.,
                19.,
                if v.ready() { p.good } else { p.accent },
            );
            self.text(L + 67., 262., &msg, 13., Medium, p.muted);
            self.btn(
                696.,
                243.,
                176.,
                38.,
                if v.pending_bytes == 0 {
                    l.t("Перевірити", "Verify files", "Проверить")
                } else {
                    l.t("Завантажити", "Download", "Скачать")
                },
                Some(if v.pending_bytes == 0 {
                    Icon::Refresh
                } else {
                    Icon::Download
                }),
                !v.ready(),
                Action::Download,
            )
        }
        self.text(
            L + 1.,
            335.,
            l.t("Мовні пакети", "Language packs", "Языковые пакеты"),
            17.,
            Bold,
            p.ink,
        );
        self.btn(
            696.,
            317.,
            196.,
            37.,
            l.t("Додати мову", "Add a language", "Добавить язык"),
            Some(Icon::Plus),
            false,
            Action::AddPack,
        );
        self.card(L, 368., WIDTH, 176.);
        if v.installed.is_empty() {
            self.g.center(
                L + WIDTH / 2.,
                454.,
                l.t(
                    "Виберіть мову вище",
                    "Choose a language above",
                    "Выберите язык выше",
                ),
                14.,
                Regular,
                p.muted,
            )
        }
        let active = v.prefs.plan(&v.installed);
        for (i, name) in v.installed.iter().enumerate().skip(v.list_page * 3).take(3) {
            let j = i % 3;
            let y = 398. + j as f32 * 58.;
            if j > 0 {
                self.sep(L + 20., y - 29., WIDTH - 40.)
            }
            let Some(pack) = catalog::find(name) else {
                continue;
            };
            let label = catalog::languages()[name]
                .iter()
                .map(|s| l.language(s))
                .collect::<Vec<_>>()
                .join(", ");
            self.text(
                L + 21.,
                y - 9.,
                &fit(&label, 405., 14., Medium),
                14.,
                Medium,
                p.ink,
            );
            self.text(
                L + 21.,
                y + 11.,
                &format!("{}   ·   {:.1} MB", name, pack.bytes as f64 / 1e6),
                11.5,
                Mono,
                p.sub,
            );
            if active.contains(name) {
                self.g.right(
                    864.,
                    y,
                    l.t("Використовується", "In use", "Используется"),
                    12.,
                    Medium,
                    p.good,
                );
            } else {
                self.mini(850., y, Icon::Trash, Action::RemovePack(i))
            }
        }
        self.text(
            L,
            573.,
            "TinyASR  ·  Telegram Messenger  ·  GPL-3.0-or-later",
            12.,
            Regular,
            p.sub,
        );
        self.pager(v.installed.len(), 3, 573.);
    }
    fn recording(&mut self) {
        let p = self.p;
        let l = self.l;
        let v = self.v;
        let row = if cfg!(windows) { 52.8 } else { 66. };
        let first = 86. + row * 0.5;
        let mode = 350. - row * 2.5;
        let mic = 350. - row * 1.5;
        let live = 350. - row * 0.5;
        self.card(L, 86., WIDTH, 264.);
        self.title_row(
            L + 20.,
            first,
            Icon::Keyboard,
            l.t("Гарячі клавіші", "Shortcut", "Горячие клавиши"),
            if v.conflict {
                l.t(
                    "Зайняті. Виберіть інші",
                    "In use. Choose another",
                    "Заняты. Выберите другие",
                )
            } else {
                l.t(
                    "Натисніть, щоб змінити",
                    "Click the shortcut to change it",
                    "Нажмите, чтобы изменить",
                )
            },
        );
        self.hotkey(598., first, 273.);
        self.sep(L + 20., 86. + row, WIDTH - 40.);
        #[cfg(windows)]
        {
            let extra = v.prefs.secondary;
            let capturing = v.capturing && v.capturing_secondary;
            let y = first + row;
            let hint = if v.secondary_conflict {
                l.t(
                    "Зайнято. Виберіть інше",
                    "In use. Choose another",
                    "Занято. Выберите другое",
                )
            } else if extra.is_some_and(|k| k.modifiers == 0 && matches!(k.key, 1 | 2)) {
                l.t(
                    "Утримуйте 0,45 с. Клік працює як завжди",
                    "Hold 0.45 s. Normal clicks still work",
                    "Удерживайте 0,45 с. Клик работает как обычно",
                )
            } else {
                l.t(
                    "Кнопка миші або ще одна клавіша",
                    "Mouse button or another key",
                    "Кнопка мыши или ещё одна клавиша",
                )
            };
            self.title_row(
                L + 20.,
                y,
                Icon::Mouse,
                l.t("Друга комбінація", "Second shortcut", "Вторая комбинация"),
                hint,
            );
            let label = if capturing {
                l.t("Натисніть кнопку…", "Press a button…", "Нажмите кнопку…")
                    .to_owned()
            } else if let Some(key) = extra {
                key.names(l).join(" + ")
            } else {
                l.t("Призначити", "Assign", "Назначить").to_owned()
            };
            let clear = extra.is_some() && !capturing;
            self.btn(
                598.,
                y - 19.,
                if clear { 226. } else { 273. },
                38.,
                &label,
                if extra.is_none() && !capturing {
                    Some(Icon::Plus)
                } else {
                    None
                },
                capturing,
                Action::BindSecondary,
            );
            if clear {
                self.mini(852., y, Icon::Close, Action::ClearSecondary);
            }
            self.sep(L + 20., 86. + 2. * row, WIDTH - 40.);
        }
        self.title_row(
            L + 20.,
            mode,
            Icon::Mic,
            l.t("Режим запису", "Recording mode", "Режим записи"),
            "",
        );
        self.segments(
            544.,
            mode - 19.,
            327.,
            &[
                (
                    l.t("Утримання", "Hold", "Удержание"),
                    Action::Mode(Mode::Hold),
                    v.prefs.mode == Mode::Hold,
                ),
                (
                    l.t("Два натискання", "Toggle", "Два нажатия"),
                    Action::Mode(Mode::Toggle),
                    v.prefs.mode == Mode::Toggle,
                ),
            ],
        );
        self.sep(L + 20., 350. - row * 2., WIDTH - 40.);
        self.title_row(
            L + 20.,
            mic,
            Icon::Speaker,
            l.t("Мікрофон", "Microphone", "Микрофон"),
            "",
        );
        self.select(538., mic - 19., 333., v.mic(), Action::Microphone);
        self.sep(L + 20., 350. - row, WIDTH - 40.);
        let can_type = v.prefs.output.types();
        self.title_row(
            L + 20.,
            live,
            Icon::File,
            l.t(
                "Вводити під час диктування",
                "Type as I speak",
                "Вводить во время диктовки",
            ),
            if !can_type {
                l.t(
                    "Щоб увімкнути, виберіть один із режимів вставки нижче.",
                    "Choose a typing option below to enable this.",
                    "Чтобы включить, выберите один из режимов вставки ниже.",
                )
            } else if v.prefs.live_typing {
                l.t(
                    "Esc зупинить запис. Уже введені слова залишаться в полі.",
                    "Esc stops dictation and leaves the words already typed.",
                    "Esc остановит запись. Уже введённые слова останутся в поле.",
                )
            } else {
                l.t(
                    "Слова з’являтимуться в полі, поки ви говорите.",
                    "Words will appear in the active field as you speak.",
                    "Слова будут появляться в поле, пока вы говорите.",
                )
            },
        );
        if can_type {
            self.toggle(829., live, v.prefs.live_typing, Action::LiveTyping);
        } else {
            self.g.rect(829., live - 11., 40., 22., 11., p.line);
            self.g.dot(840., live, 8., p.panel, 255);
        }
        self.text(
            L + 1.,
            380.,
            l.t("Куди додавати текст", "Text output", "Куда добавлять текст"),
            17.,
            Bold,
            p.ink,
        );
        self.card(L, 401., WIDTH, 155.);
        for (i, (output, label, ex)) in [
            (
                Output::Type,
                l.t("Вставляти текст", "Type text", "Вставлять текст"),
                l.t(
                    "Буфер без змін",
                    "Keep clipboard intact",
                    "Буфер без изменений",
                ),
            ),
            (
                Output::Both,
                l.t(
                    "Вставляти й копіювати",
                    "Type and copy",
                    "Вставлять и копировать",
                ),
                l.t("Копія в буфері", "Also copy to clipboard", "Копия в буфере"),
            ),
            (
                Output::Copy,
                l.t("Лише копіювати", "Copy only", "Только копировать"),
                l.t("Без автовставки", "No automatic typing", "Без автовставки"),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = L + 14. + i as f32 * 217.;
            let act = Action::Target(output);
            let on = v.prefs.output == output;
            self.g.rect(
                x,
                416.,
                209.,
                89.,
                11.,
                if on || self.hover(act) {
                    p.accent
                } else {
                    p.line
                },
            );
            self.g.rect(
                x + 1.3,
                417.3,
                206.4,
                86.4,
                9.7,
                if on { p.soft } else { p.panel },
            );
            self.g
                .dot(x + 20., 436., 6.5, if on { p.cta } else { p.sub }, 255);
            self.g
                .dot(x + 20., 436., if on { 2.6 } else { 5.2 }, p.panel, 255);
            self.text(
                x + 14.,
                461.,
                label,
                13.4,
                Medium,
                if on { p.accent } else { p.ink },
            );
            self.text(x + 14., 484., ex, 12.5, Regular, p.sub);
            self.hit(x, 416., 209., 89., act);
        }
        self.text(
            L + 22.,
            530.,
            l.t(
                "Якщо фокус вікна зміниться, результат з’явиться в EasySTT.",
                "If the target changes, your text will appear in EasySTT.",
                "Если фокус окна изменится, текст появится в EasySTT.",
            ),
            13.,
            Regular,
            p.muted,
        );
        self.text(
            L + 2.,
            583.,
            if can_type && v.prefs.live_typing {
                l.t(
                    "Для швидшого початку виберіть мову вручну. Один запис — до 5 хвилин.",
                    "Choose a language manually for a faster start. Record up to 5 minutes.",
                    "Для быстрого старта выберите язык вручную. Одна запись — до 5 минут.",
                )
            } else {
                l.t(
                    "Esc скасовує диктування. Один запис може тривати до 5 хвилин.",
                    "Esc cancels dictation. Each recording can last up to 5 minutes.",
                    "Esc отменяет диктовку. Одна запись может длиться до 5 минут.",
                )
            },
            13.,
            Regular,
            p.sub,
        )
    }
    fn appearance(&mut self) {
        let v = self.v;
        let l = self.l;
        let p = self.p;
        self.text(
            L + 1.,
            106.,
            l.t(
                "Під час диктування",
                "During dictation",
                "Во время диктовки",
            ),
            18.,
            Bold,
            p.ink,
        );
        self.text(
            L + 1.,
            136.,
            l.t(
                "Виберіть, як індикатор реагуватиме на голос.",
                "Choose how the indicator moves with your voice.",
                "Выберите, как индикатор будет реагировать на голос.",
            ),
            14.,
            Regular,
            p.muted,
        );
        for (i, (style, label)) in [
            (Style::Pulse, l.t("Пульс", "Pulse", "Пульс")),
            (Style::Ribbon, l.t("Хвиля", "Ribbon", "Волна")),
            (Style::Orbit, l.t("Орбіта", "Orbit", "Орбита")),
        ]
        .into_iter()
        .enumerate()
        {
            let x = L + i as f32 * 228.;
            let act = Action::Indicator(style);
            let on = v.prefs.style == style;
            self.g.rect(
                x,
                168.,
                216.,
                162.,
                15.,
                if on || self.hover(act) {
                    p.accent
                } else {
                    p.line
                },
            );
            let b = if on { 2. } else { 1. };
            self.g.rect(
                x + b,
                168. + b,
                216. - 2. * b,
                162. - 2. * b,
                15. - b,
                p.panel,
            );
            self.g.rect(
                x + 10.,
                178.,
                196.,
                95.,
                10.,
                if v.dark() { p.bg } else { p.hover },
            );
            let t = if v.prefs.reduce_motion {
                2.45
            } else {
                v.time + 4.
            };
            let meter = Meter::demo(t);
            let scale = self.g.scale;
            self.g.scale *= 0.76;
            Indicator {
                style,
                meter: &meter,
                phase: Phase::Live,
                elapsed: t,
            }
            .paint(&mut self.g, (x + 108.) / 0.76, 225. / 0.76);
            self.g.scale = scale;
            self.text(
                x + 19.,
                299.,
                label,
                15.,
                Medium,
                if on { p.accent } else { p.ink },
            );
            self.g
                .dot(x + 187., 300., 8., if on { p.cta } else { p.line }, 255);
            if on {
                check(&mut self.g, x + 187., 300., 0.75, 0xffffff)
            } else {
                self.g.dot(x + 187., 300., 6.5, p.panel, 255)
            }
            self.hit(x, 168., 216., 162., act);
        }
        self.card(L, 350., WIDTH, 230.);
        self.title_row(
            L + 20.,
            389.,
            Icon::Monitor,
            l.t("Розташування", "Position", "Положение"),
            l.t(
                "На активному моніторі",
                "On the active screen",
                "На активном мониторе",
            ),
        );
        self.select(
            564.,
            370.,
            307.,
            position_label(l, v.prefs.position),
            Action::Positions,
        );
        self.sep(L + 20., 427., WIDTH - 40.);
        self.title_row(
            L + 20.,
            465.,
            Icon::Home,
            l.t("Зменшити рух", "Reduce motion", "Уменьшить движение"),
            l.t(
                "Залишити спокійний індикатор і таймер",
                "Use a still indicator during recording",
                "Оставить спокойный индикатор и таймер",
            ),
        );
        self.toggle(829., 465., v.prefs.reduce_motion, Action::ReduceMotion);
        self.sep(L + 20., 503., WIDTH - 40.);
        self.title_row(
            L + 20.,
            541.,
            Icon::Eye,
            l.t(
                "Показувати індикатор",
                "Show indicator",
                "Показывать индикатор",
            ),
            l.t(
                "Не перехоплює фокус і натискання миші",
                "Passes clicks through and never takes focus",
                "Не перехватывает фокус и нажатия мыши",
            ),
        );
        self.toggle(829., 541., v.prefs.show_indicator, Action::ShowIndicator);
    }
    fn pager(&mut self, n: usize, per_page: usize, y: f32) {
        if n <= per_page {
            return;
        }
        let pages = n.div_ceil(per_page);
        let pg = self.v.list_page;
        if pg > 0 {
            self.mini(774., y, Icon::Back, Action::PrevList)
        }
        self.g.center(
            818.,
            y,
            &format!("{} / {pages}", pg + 1),
            12.5,
            Medium,
            self.p.muted,
        );
        if pg + 1 < pages {
            self.mini(865., y, Icon::Arrow, Action::NextList)
        }
    }
    fn history(&mut self) {
        let p = self.p;
        let l = self.l;
        let v = self.v;
        self.card(L, 88., WIDTH, 89.);
        self.title_row(
            L + 20.,
            133.,
            Icon::History,
            l.t(
                "Зберігати історію тексту",
                "Save dictation history",
                "Сохранять историю текста",
            ),
            l.t(
                "До 50 останніх фраз, лише на цьому комп’ютері",
                "Keep up to 50 entries on this computer",
                "До 50 последних фраз, только на этом компьютере",
            ),
        );
        self.toggle(829., 133., v.prefs.history, Action::History);
        self.card(L, 197., WIDTH, 336.);
        if v.entries.is_empty() || !v.prefs.history {
            self.g.dot(557., 293., 37., p.soft, 255);
            icon(&mut self.g, Icon::Shield, 557., 293., 34., p.accent);
            self.g.center(
                557.,
                364.,
                if v.prefs.history {
                    l.t(
                        "Тут з’являться ваші фрази",
                        "Your dictations will appear here",
                        "Здесь появятся ваши фразы",
                    )
                } else {
                    l.t("Історію вимкнено", "History is off", "История отключена")
                },
                21.,
                Bold,
                p.ink,
            );
            self.g.center(
                557.,
                403.,
                l.t(
                    "Аудіо не зберігається. Історію тексту зашифровано.",
                    "Audio is never saved. Saved text history is encrypted.",
                    "Аудио не сохраняется. История текста зашифрована.",
                ),
                14.,
                Regular,
                p.muted,
            );
        } else {
            for (i, row) in v.entries.iter().enumerate().skip(v.list_page * 5).take(5) {
                let j = i % 5;
                let y = 231. + j as f32 * 67.;
                if j > 0 {
                    self.sep(L + 20., y - 33., WIDTH - 40.)
                }
                let details = Action::Details(TextSource::Saved(i));
                self.hit(L + 10., y - 28., 540., 56., details);
                self.text(
                    L + 20.,
                    y - 11.,
                    &fit(&row.text.replace('\n', " "), 516., 14., Medium),
                    14.,
                    Medium,
                    if self.hover(details) { p.accent } else { p.ink },
                );
                self.text(
                    L + 20.,
                    y + 12.,
                    &format!("{}    ·    {}", row.at, l.language(&row.code)),
                    12.,
                    Regular,
                    p.sub,
                );
                self.mini(806., y, Icon::Copy, Action::Copy(i));
                self.mini(851., y, Icon::Trash, Action::Remove(i));
            }
            self.btn(
                L,
                552.,
                195.,
                39.,
                l.t("Очистити історію", "Clear history", "Очистить историю"),
                Some(Icon::Trash),
                false,
                Action::ClearHistory,
            );
            self.pager(v.entries.len(), 5, 571.);
        }
    }
    fn general(&mut self) {
        let p = self.p;
        let l = self.l;
        let v = self.v;
        self.card(L, 86., WIDTH, 141.);
        self.title_row(
            L + 20.,
            122.,
            Icon::Languages,
            l.t("Мова інтерфейсу", "Interface language", "Язык интерфейса"),
            "",
        );
        self.locale(536., 103., 336.);
        self.sep(L + 20., 156., WIDTH - 40.);
        self.title_row(L + 20., 191., Icon::Sun, l.t("Тема", "Theme", "Тема"), "");
        self.segments(
            536.,
            172.,
            336.,
            &[
                (
                    l.t("Системна", "System", "Системная"),
                    Action::Theme(Theme::System),
                    v.prefs.theme == Theme::System,
                ),
                (
                    l.t("Світла", "Light", "Светлая"),
                    Action::Theme(Theme::Light),
                    v.prefs.theme == Theme::Light,
                ),
                (
                    l.t("Темна", "Dark", "Тёмная"),
                    Action::Theme(Theme::Dark),
                    v.prefs.theme == Theme::Dark,
                ),
            ],
        );
        self.card(L, 244., WIDTH, 273.);
        for (i, (ic, label, desc, on, act)) in [
            (
                Icon::Power,
                l.t("Автозапуск", "Launch at login", "Автозапуск"),
                l.t(
                    "Під час входу в цей обліковий запис",
                    "At sign-in for this account",
                    "При входе в эту учётную запись",
                ),
                v.startup,
                Action::Autostart,
            ),
            (
                Icon::Monitor,
                l.t("Запускати в треї", "Start in tray", "Запускать в трее"),
                l.t(
                    "Після першого налаштування",
                    "After setup is complete",
                    "После первоначальной настройки",
                ),
                v.prefs.start_hidden,
                Action::StartHidden,
            ),
            (
                Icon::Chip,
                l.t("Швидкий режим", "Fast mode", "Быстрый режим"),
                l.t(
                    "Менша затримка, можливі додаткові помилки",
                    "Lower latency, possibly more errors",
                    "Меньше задержка, возможны дополнительные ошибки",
                ),
                v.prefs.fast,
                Action::Fast,
            ),
            (
                Icon::File,
                l.t("Поділ на абзаци", "Paragraph breaks", "Разбивка на абзацы"),
                l.t(
                    "Лише для тексту після запису · TinyPar, 0,7 МБ",
                    "For output after recording only · TinyPar, 0.7 MB",
                    "Только для текста после записи · TinyPar, 0,7 МБ",
                ),
                v.prefs.paragraphs,
                Action::Paragraphs,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 279. + i as f32 * 68.;
            if i > 0 {
                self.sep(L + 20., y - 34., WIDTH - 40.)
            }
            self.title_row(L + 20., y, ic, label, desc);
            self.toggle(829., y, on, act)
        }
        self.btn(
            L,
            543.,
            194.,
            40.,
            l.t("Відкрити майстер", "Setup wizard", "Открыть мастер"),
            Some(Icon::Star),
            false,
            Action::Help,
        );
        self.btn(
            L + 205.,
            543.,
            205.,
            40.,
            l.t(
                "Доступ до мікрофона",
                "Microphone privacy",
                "Доступ к микрофону",
            ),
            Some(Icon::Shield),
            false,
            Action::Privacy,
        );
        self.text(
            L + 468.,
            562.,
            "TinyASR · GPL-3.0-or-later",
            12.,
            Medium,
            if self.hover(Action::License) {
                p.accent
            } else {
                p.sub
            },
        );
        self.hit(L + 455., 543., 210., 40., Action::License)
    }
}
pub fn position_label(l: Locale, pos: Position) -> &'static str {
    match pos {
        Position::Bottom => l.t("Внизу по центру", "Bottom center", "Внизу по центру"),
        Position::Top => l.t("Вгорі по центру", "Top center", "Вверху по центру"),
        Position::Corner => l.t("Внизу праворуч", "Bottom right", "Внизу справа"),
        Position::Pointer => l.t(
            "Поруч із вказівником",
            "Near the pointer",
            "Рядом с указателем",
        ),
    }
}
