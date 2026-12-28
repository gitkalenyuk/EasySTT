use super::*;
use easystt::ui::{Picker, position_label};
impl App {
    pub(super) fn action(&mut self, act: Action) {
        let l = self.view.prefs.locale;
        if self.session.is_some() && !matches!(act, Action::Stop | Action::Dismiss | Action::Pause)
        {
            return;
        }
        if self.downloading.is_some()
            && !matches!(
                act,
                Action::CancelDownload | Action::Dismiss | Action::License | Action::CycleTheme
            )
        {
            return;
        }
        let mut persist = false;
        self.dirty = true;
        if act != Action::Dismiss {
            self.dismiss()
        }
        if self.view.capturing && act != Action::Bind {
            self.view.capturing = false
        }
        match act {
            Action::Go(p) => self.navigate(p),
            Action::Previous => self.navigate(if self.view.page == Page::Practice {
                Page::Models
            } else {
                Page::Welcome
            }),
            Action::Next => {
                if self.view.page == Page::Welcome {
                    self.navigate(Page::Models)
                } else if self.view.ready() {
                    self.navigate(Page::Practice)
                } else {
                    self.install()
                }
                persist = true
            }
            Action::Finish => {
                if !self.view.ready() {
                    self.navigate(Page::Models)
                } else if self.view.conflict {
                    self.notice(
                        l.t(
                            "Змініть зайняту комбінацію клавіш",
                            "Choose an available shortcut",
                            "Смените занятое сочетание клавиш",
                        ),
                        true,
                    )
                } else {
                    self.view.prefs.setup = true;
                    if self.save() {
                        #[cfg(all(target_os = "macos", not(test)))]
                        if self.view.prefs.output.types() {
                            win::input_access()
                        }
                        self.view.test_text.clear();
                        self.navigate(Page::Home);
                        self.tray(false);
                        let ready = if self.windows.can_hide() {
                            l.t(
                                "Готово. Можна закрити вікно. EasySTT працюватиме у фоні.",
                                "Ready. Close the window to keep EasySTT in the background.",
                                "Готово. Можно закрыть окно. EasySTT продолжит работать в фоне.",
                            )
                        } else {
                            l.t(
                                "Готово. Згорніть вікно, щоб продовжити диктування.",
                                "Ready. Minimize this window to keep dictating.",
                                "Готово. Сверните окно, чтобы продолжить диктовку.",
                            )
                        };
                        self.notice(ready, false);
                    } else {
                        self.view.prefs.setup = false
                    }
                }
            }
            Action::Locale(locale) => {
                self.view.prefs.locale = locale;
                if !self.view.prefs.setup && self.view.prefs.auto {
                    self.view.prefs.language = locale.code().into()
                }
                persist = true
            }
            Action::Theme(theme) => {
                self.view.prefs.theme = theme;
                persist = true
            }
            Action::CycleTheme => {
                self.view.prefs.theme = if self.view.dark() {
                    Theme::Light
                } else {
                    Theme::Dark
                };
                persist = true
            }
            Action::Microphone => {
                let mut devices = vec![l.t("Системний", "System default", "Системный").to_owned()];
                devices.extend(record::devices());
                let entries = devices
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        (
                            s.as_str(),
                            if i == 0 {
                                self.view.prefs.microphone.is_none()
                            } else {
                                self.view.prefs.microphone.as_ref() == Some(s)
                            },
                        )
                    })
                    .collect::<Vec<_>>();
                if let Some(i) = self.windows.popup(&entries, Some(act))
                    && i < devices.len()
                {
                    self.view.prefs.microphone = if i == 0 {
                        None
                    } else {
                        Some(devices[i].clone())
                    };
                    persist = true
                }
            }
            Action::Bind => {
                self.view.capturing = !self.view.capturing;
                self.view.capturing_secondary = false;
                #[cfg(windows)]
                {
                    self.pending_modifier = None;
                }
                if self.view.capturing {
                    self.notice(
                        l.t(
                            "Натисніть нову комбінацію або Esc, щоб скасувати",
                            "Press the new shortcut or Esc to cancel",
                            "Нажмите новую комбинацию или Esc для отмены",
                        ),
                        false,
                    )
                }
            }
            #[cfg(windows)]
            Action::BindSecondary => {
                self.view.capturing = true;
                self.view.capturing_secondary = true;
                self.pending_modifier = None;
                self.notice(
                    l.t(
                        "Натисніть кнопку миші у вікні або клавішу. Esc для скасування.",
                        "Press a mouse button in this window or a key. Esc cancels.",
                        "Нажмите кнопку мыши в окне или клавишу. Esc для отмены.",
                    ),
                    false,
                );
            }
            #[cfg(windows)]
            Action::ClearSecondary => {
                self.view.prefs.secondary = None;
                self.view.capturing_secondary = false;
                persist = true;
            }
            Action::Mode(m) => {
                self.view.prefs.mode = m;
                persist = true
            }
            Action::LiveTyping => {
                if self.view.prefs.output.types() {
                    self.view.prefs.live_typing = !self.view.prefs.live_typing;
                    persist = true
                }
            }
            Action::Target(o) => {
                #[cfg(all(target_os = "macos", not(test)))]
                if o.types() {
                    win::input_access()
                }
                self.view.prefs.output = o;
                persist = true
            }
            Action::Language | Action::AutoLanguages | Action::AddPack => {
                self.view.picker = Some(Picker::new(
                    &self.view,
                    act == Action::AutoLanguages,
                    act == Action::AddPack,
                ));
                self.view.focused = None;
            }
            Action::Pick(i) => {
                if let Some(p) = self.view.picker.as_mut() {
                    p.pick(i);
                    if !p.multiple {
                        self.action(Action::Confirm);
                        return;
                    }
                }
            }
            Action::Confirm => persist = self.apply_picker(),
            Action::Cancel => {
                self.view.picker = None;
                self.view.details = None;
                self.view.focused = None
            }
            Action::ResetSearch => {
                if let Some(p) = self.view.picker.as_mut() {
                    p.query.clear();
                    p.page = 0
                }
            }
            Action::PrevList | Action::NextList => {
                let next = act == Action::NextList;
                let step = |i: usize, n: usize| {
                    if next {
                        (i + 1).min(n.saturating_sub(1))
                    } else {
                        i.saturating_sub(1)
                    }
                };
                if let Some(p) = self.view.picker.as_mut() {
                    p.page = step(p.page, p.pages(l))
                } else {
                    let n = if self.view.page == Page::Speech {
                        self.view.installed.len().div_ceil(3)
                    } else {
                        self.view.entries.len().div_ceil(5)
                    };
                    self.view.list_page = step(self.view.list_page, n)
                }
                self.view.focused = None
            }
            Action::Download => self.install(),
            Action::CancelDownload => {
                if let Some(stop) = &self.downloading {
                    stop.store(true, Ordering::Release)
                }
                self.notice(l.t("Скасування…", "Canceling…", "Отмена…"), false)
            }
            Action::Test => self.begin(true, None),
            Action::Stop => {
                if self.view.status == Status::Processing {
                    self.cancel_recording()
                } else {
                    self.stop()
                }
            }
            Action::Pause => {
                if self.session.is_some() {
                    self.cancel_recording()
                }
                self.view.paused = !self.view.paused;
            }
            Action::Indicator(style) => {
                self.view.prefs.style = style;
                self.view.prefs.show_indicator = true;
                persist = true
            }
            Action::ShowIndicator => {
                self.view.prefs.show_indicator = !self.view.prefs.show_indicator;
                persist = true
            }
            Action::Positions => {
                let positions = [
                    Position::Bottom,
                    Position::Top,
                    Position::Corner,
                    Position::Pointer,
                ];
                let items =
                    positions.map(|p| (position_label(l, p), p == self.view.prefs.position));
                if let Some(i) = self.windows.popup(&items, Some(act))
                    && let Some(&pos) = positions.get(i)
                {
                    self.view.prefs.position = pos;
                    persist = true
                }
            }
            Action::ReduceMotion => {
                self.view.prefs.reduce_motion = !self.view.prefs.reduce_motion;
                persist = true
            }
            Action::History => {
                if !self.view.prefs.history {
                    #[cfg(all(unix, not(test)))]
                    if !win::check_keyring(&self.root) {
                        self.notice(
                            l.t(
                                "Розблокуйте системне сховище ключів",
                                "Unlock your system keyring to enable history",
                                "Разблокируйте системную связку ключей",
                            ),
                            true,
                        );
                        return;
                    }
                    if let Ok(rows) = win::load_history(&self.root) {
                        self.view.prefs.history = true;
                        persist = true;
                        self.view.entries = rows
                            .into_iter()
                            .take(50)
                            .map(|e| Row {
                                at: e.at,
                                code: e.code,
                                text: e.text,
                            })
                            .collect()
                    } else {
                        self.notice(
                            l.t(
                                "Не вдалося прочитати історію. Попередні дані збережено.",
                                "Cannot open history. Your previous data is unchanged.",
                                "Не удалось открыть историю. Прежние данные сохранены.",
                            ),
                            true,
                        );
                    }
                } else if self.view.entries.is_empty()
                    || self.windows.confirm(l.t(
                        "Вимкнути історію та видалити всі збережені фрази?",
                        "Turn off history and delete all saved text?",
                        "Отключить историю и удалить все сохранённые фразы?",
                    ))
                {
                    let entries = std::mem::take(&mut self.view.entries);
                    if self.remember() {
                        self.view.list_page = 0;
                        self.view.prefs.history = false;
                        persist = true
                    } else {
                        self.view.entries = entries
                    }
                }
            }
            Action::ClearHistory => {
                if self.windows.confirm(l.t(
                    "Видалити всі збережені фрази?",
                    "Delete all saved text?",
                    "Удалить все сохранённые фразы?",
                )) {
                    let old = std::mem::take(&mut self.view.entries);
                    if self.remember() {
                        self.view.list_page = 0
                    } else {
                        self.view.entries = old
                    }
                }
            }
            Action::Copy(i) => {
                if let Some(row) = self.view.entries.get(i) {
                    self.copy_text(&row.text.clone())
                }
            }
            Action::Remove(i) => {
                if i < self.view.entries.len() {
                    let old = self.view.entries.remove(i);
                    if !self.remember() {
                        self.view.entries.insert(i, old)
                    }
                    self.view.list_page = self
                        .view
                        .list_page
                        .min(self.view.entries.len().saturating_sub(1) / 5);
                }
            }
            Action::CopyTest => self.copy_text(&self.view.test_text.clone()),
            Action::ClearTest => self.view.test_text.clear(),
            Action::Details(source) => {
                if self.view.detail_text(source).is_some() {
                    self.view.details = Some(source);
                    self.view.focused = None;
                    self.view.hover = None;
                }
            }
            Action::Autostart => {
                let on = !self.view.startup;
                if win::autostart(on) {
                    self.view.startup = on
                } else {
                    self.notice(
                        l.t(
                            "Не вдалося змінити автозапуск",
                            "Could not change startup option",
                            "Не удалось изменить автозапуск",
                        ),
                        true,
                    )
                }
            }
            Action::StartHidden => {
                self.view.prefs.start_hidden = !self.view.prefs.start_hidden;
                persist = true
            }
            Action::Fast => {
                self.view.prefs.fast = !self.view.prefs.fast;
                persist = true
            }
            Action::Paragraphs => {
                self.view.prefs.paragraphs = !self.view.prefs.paragraphs;
                self.scan();
                if !self.view.ready() {
                    self.navigate(Page::Speech)
                }
                persist = true
            }
            Action::Help => {
                self.view.paused = false;
                self.navigate(Page::Welcome)
            }
            Action::GitHub => win::url("https://github.com/gitkalenyuk/EasySTT"),
            Action::Privacy => win::url("ms-settings:privacy-microphone"),
            Action::License => win::url("https://huggingface.co/TelegramMessenger/TinyASR#license"),
            Action::RemovePack(i) => {
                if let Some(pack) = self.view.installed.get(i)
                    && !self.view.prefs.plan(&self.view.installed).contains(pack)
                    && self.windows.confirm(&format!(
                        "{}\n{pack}",
                        l.t(
                            "Видалити цей мовний пакет?",
                            "Remove this language pack?",
                            "Удалить языковой пакет?"
                        )
                    ))
                {
                    if std::fs::remove_file(self.models.join(pack)).is_err() {
                        self.notice(
                            l.t(
                                "Не вдалося видалити файл",
                                "Could not delete the file",
                                "Не удалось удалить файл",
                            ),
                            true,
                        )
                    }
                    self.scan();
                    self.view.list_page = self
                        .view
                        .list_page
                        .min(self.view.installed.len().saturating_sub(1) / 3);
                    if let Ok(mut e) = self.engine.try_lock() {
                        *e = None
                    }
                }
            }
            Action::Dismiss => self.dismiss(),
        }
        if persist {
            self.save();
        }
        self.rebind();
        if self.view.picker.is_none() {
            self.windows.theme(self.view.dark());
            self.tray(false)
        }
    }
    fn apply_picker(&mut self) -> bool {
        let Some(p) = self.view.picker.take() else {
            return false;
        };
        let l = self.view.prefs.locale;
        self.view.focused = None;
        if p.multiple {
            if p.selected.len() < 2 {
                self.view.picker = Some(p);
                return false;
            }
            self.view.prefs.candidates = p.selected;
            self.view.prefs.auto = true;
        } else {
            let Some(chosen) = p.selected.first() else {
                return false;
            };
            if chosen.is_empty() {
                self.view.prefs.auto = true;
                if self.view.prefs.candidates.len() < 2 {
                    self.view.picker = Some(Picker::new(&self.view, true, false));
                    self.view.prefs.auto = false;
                    return false;
                }
            } else {
                self.view.prefs.language = chosen.clone();
                self.view.prefs.auto = false;
            }
        }
        self.scan();
        if !self.view.ready() && !self.view.page.setup() {
            self.navigate(Page::Speech);
            self.notice(
                l.t(
                    "Завантажте потрібні моделі, щоб диктувати",
                    "Download required models to start dictating",
                    "Загрузите нужные модели для диктовки",
                ),
                false,
            )
        }
        true
    }
    fn copy_text(&mut self, text: &str) {
        let l = self.view.prefs.locale;
        if win::copy(self.windows.main, text) {
            self.notice(l.t("Скопійовано", "Copied", "Скопировано"), false)
        } else {
            self.notice(
                l.t(
                    "Буфер обміну зайнятий",
                    "Clipboard busy",
                    "Буфер обмена занят",
                ),
                true,
            )
        }
    }
    #[cfg(any(windows, not(test)))]
    pub(super) fn tray_items(&self) -> [(&'static str, bool); 7] {
        let l = self.view.prefs.locale;
        let active = self.session.is_some();
        [
            (
                l.t("Відкрити EasySTT", "Open EasySTT", "Открыть EasySTT"),
                false,
            ),
            ("", false),
            (
                if active {
                    l.t("Скасувати запис", "Cancel dictation", "Отменить диктовку")
                } else if self.view.paused {
                    l.t(
                        "Продовжити диктування",
                        "Resume dictation",
                        "Продолжить диктовку",
                    )
                } else {
                    l.t(
                        "Призупинити диктування",
                        "Pause dictation",
                        "Приостановить диктовку",
                    )
                },
                false,
            ),
            (
                l.t("Мова диктування…", "Dictation language…", "Язык диктовки…"),
                false,
            ),
            (l.t("Налаштування…", "Settings…", "Настройки…"), false),
            ("", false),
            (l.t("Вийти", "Quit", "Выйти"), false),
        ]
    }
    #[cfg(windows)]
    pub(super) fn tray_menu(&mut self) {
        let choice = self.windows.popup(&self.tray_items(), None);
        self.tray_action(choice)
    }
    pub(super) fn tray_action(&mut self, choice: Option<usize>) {
        let active = self.session.is_some();
        match choice {
            Some(0) => self.open(),
            Some(2) if active => self.cancel_recording(),
            Some(2) if self.view.prefs.setup => self.action(Action::Pause),
            Some(3 | 4) if !self.view.prefs.setup || active || self.downloading.is_some() => {
                self.open()
            }
            Some(3) => {
                self.navigate(Page::Speech);
                self.open();
                self.action(Action::Language)
            }
            Some(4) => {
                self.navigate(Page::General);
                self.open()
            }
            Some(6) => self.exit = true,
            _ => (),
        }
    }
}
