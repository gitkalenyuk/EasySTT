use super::*;
impl App {
    pub(super) fn install(&mut self) {
        if self.downloading.is_some() || self.session.is_some() {
            return;
        }
        let files = self.view.prefs.assets(&self.view.installed);
        let stop = Arc::new(AtomicBool::new(false));
        self.downloading = Some(stop.clone());
        self.view.progress = Some((0, catalog::total(&files), "TinyASR".into()));
        let sender = self.tx.clone();
        let models = self.models.clone();
        thread::spawn(move || {
            let mut last = (0, String::new());
            let result = download::install(&models, files, &stop, |now, total, file| {
                if last.1 != file || now >= last.0 + 200_000 || now == total {
                    let _ = sender.send(Signal::Progress(now, total, file.into()));
                    last = (now, file.to_owned());
                }
            });
            let _ = sender.send(Signal::Download(result));
        });
        self.dirty = true;
    }
    pub(super) fn downloaded(&mut self, result: Result<bool, String>) {
        let l = self.view.prefs.locale;
        self.view.progress = None;
        self.downloading = None;
        self.scan();
        if matches!(result, Ok(true)) {
            self.view.verify_needed = false;
        } else if result.is_err() && self.view.pending_bytes == 0 {
            self.view.verify_needed = true;
        }
        self.dismiss();
        match result {
            Ok(true) => {
                if let Ok(mut e) = self.engine.try_lock() {
                    *e = None
                }
                if self.view.page == Page::Models && self.view.ready() {
                    self.navigate(Page::Practice)
                } else {
                    self.notice(
                        l.t("Моделі перевірено", "Models verified", "Модели проверены"),
                        false,
                    )
                }
            }
            Ok(false) => self.notice(
                l.t(
                    "Завантаження скасовано",
                    "Download canceled",
                    "Загрузка отменена",
                ),
                false,
            ),
            Err(e) => self.notice(
                &format!(
                    "{} · {e}",
                    l.t(
                        "Не вдалося завантажити",
                        "Download failed",
                        "Ошибка загрузки"
                    )
                ),
                true,
            ),
        }
        self.rebind();
        self.tray(false);
        self.dirty = true;
    }
    pub(super) fn begin(&mut self, internal: bool, hotkey: bool) {
        if self.session.is_some() || self.downloading.is_some() || self.view.capturing {
            return;
        }
        if self.view.paused && hotkey {
            return;
        }
        self.scan();
        let l = self.view.prefs.locale;
        if !self.view.ready() {
            if !self.view.page.setup() {
                self.navigate(Page::Speech)
            }
            self.notice(
                l.t(
                    "Спочатку завантажте модель",
                    "Please download the model first",
                    "Сначала загрузите модель",
                ),
                true,
            );
            self.rebind();
            return;
        }
        self.dismiss();
        self.windows.hide_hud();
        self.hide_deadline = None;
        self.view.test_text.clear();
        if internal && self.view.page != Page::Practice {
            self.navigate(Page::Home)
        }
        let target = if internal {
            None
        } else {
            win::Destination::now()
        };
        let monitor = win::foreground();
        let control = Arc::new(Control::default());
        let request = self.view.prefs.request(&self.view.installed);
        let input = self.view.prefs.microphone.clone();
        let path = self.models.clone();
        let cache = self.engine.clone();
        let sender = self.tx.clone();
        self.session = Some(Session {
            control: control.clone(),
            target,
            monitor,
            internal,
            held: hotkey && self.view.prefs.mode == Mode::Hold,
            started: Instant::now(),
            pending: None,
        });
        self.view.status = Status::Starting;
        self.view.elapsed = 0.;
        self.view.meter = Meter::default();
        win::cancel_binding(self.windows.main, true);
        self.tray(false);
        self.dirty = true;
        // Start cold model validation while the user is still speaking.
        // Do not open the microphone on startup or keep data after cancellation.
        {
            let cache = cache.clone();
            let path = path.clone();
            let request = request.clone();
            let control = control.clone();
            thread::spawn(move || {
                if control.is_canceled() {
                    return;
                }
                if let Ok(mut slot) = cache.try_lock() {
                    let engine = slot.get_or_insert_with(|| Engine::new(path));
                    // A load error is reported to the user by recognize().
                    let _ = engine.prepare(&request);
                }
            });
        }
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let audio = record::capture(input.as_deref(), &control).map_err(Problem::Mic)?;
                if control.is_canceled() {
                    return Err(Problem::Speech(Failure::Canceled));
                }
                let mut slot = cache.lock().unwrap_or_else(|e| e.into_inner());
                let engine = slot.get_or_insert_with(|| Engine::new(path));
                engine
                    .recognize(&audio, &request, || control.is_canceled())
                    .map_err(Problem::Speech)
            }))
            .unwrap_or_else(|_| Err(Problem::Speech(Failure::Model("TinyASR".into()))));
            let _ = sender.send(Signal::Heard(result));
        });
    }
    pub(super) fn stop(&mut self) {
        if let Some(s) = &self.session {
            s.control.finish();
            self.view.status = Status::Processing;
            self.dirty = true
        }
    }
    pub(super) fn cancel_recording(&mut self) {
        if let Some(s) = &self.session {
            s.control.cancel();
            if s.pending.is_some() {
                self.complete(Phase::Canceled)
            } else {
                self.windows.hide_hud();
                self.view.status = Status::Processing;
                self.dirty = true
            }
        }
    }
    pub(super) fn record_tick(&mut self) {
        if win::key_down(27) {
            self.cancel_recording();
            return;
        }
        let Some(s) = self.session.as_mut() else {
            return;
        };
        // A temporary focus change disarms delivery even when the user comes back.
        // Never try to focus or activate the original application ourselves.
        if s.target.is_some()
            && self.view.prefs.output.types()
            && s.target != win::Destination::now()
        {
            s.target = None;
        }
        if s.control.is_canceled() {
            return;
        }
        if s.pending.is_some() {
            if win::modifiers() == 0
                || s.pending
                    .as_ref()
                    .is_some_and(|(_, time)| time.elapsed() > Duration::from_secs(3))
            {
                let (t, _) = s.pending.take().unwrap();
                self.deliver(t);
                return;
            }
        } else if s.held
            && !s.control.stop.load(Ordering::Acquire)
            && !win::held(self.view.prefs.shortcut)
        {
            s.control.finish();
        }
        let last_status = self.view.status;
        if s.control.stop.load(Ordering::Acquire) {
            self.view.status = Status::Processing
        } else if s.control.live.load(Ordering::Acquire) {
            self.view.status = Status::Listening
        }
        self.view.elapsed = s.started.elapsed().as_secs_f32();
        self.view.meter.tick(s.control.level());
        let phase = if self.view.status == Status::Listening {
            Phase::Live
        } else {
            Phase::Processing
        };
        if !s.internal && self.view.prefs.show_indicator {
            self.windows.place_hud(
                s.monitor,
                self.view.prefs.position,
                self.view.prefs.reduce_motion,
                Indicator {
                    style: self.view.prefs.style,
                    phase,
                    elapsed: self.view.elapsed,
                    meter: &self.view.meter,
                },
            );
        }
        if self.windows.visible()
            && (self.view.status != last_status
                || s.internal && self.last_paint.elapsed().as_millis() > 66)
        {
            self.dirty = true
        }
    }
    pub(super) fn heard(&mut self, result: Result<Transcript, Problem>) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if s.control.is_canceled() {
            self.complete(Phase::Canceled);
            return;
        }
        let l = self.view.prefs.locale;
        match result {
            Err(Problem::Speech(Failure::Canceled)) => self.complete(Phase::Canceled),
            Err(Problem::Speech(Failure::Quiet)) => {
                self.complete(Phase::Canceled);
                self.notice(
                    l.t(
                        "Не вдалося почути мовлення",
                        "No speech detected",
                        "Речь не обнаружена",
                    ),
                    true,
                )
            }
            Err(Problem::Speech(Failure::Model(detail))) => {
                self.complete(Phase::Error);
                // A damaged file can still have exactly the expected size.
                // Keep the repair action accessible in the initial setup wizard.
                self.view.verify_needed = true;
                self.scan();
                self.rebind();
                if let Ok(mut engine) = self.engine.try_lock() {
                    *engine = None
                }
                if self.view.page.setup() {
                    self.navigate(Page::Models)
                } else {
                    self.navigate(Page::Speech)
                }
                self.notice(
                    &format!(
                        "{} · {detail}",
                        l.t(
                            "Перевірте моделі",
                            "Verify speech models",
                            "Проверьте модели"
                        )
                    ),
                    true,
                );
            }
            Err(Problem::Mic(detail)) => {
                self.complete(Phase::Error);
                let label = l.t(
                    "Перевірте мікрофон і дозвіл Windows",
                    "Check microphone and Windows privacy settings",
                    "Проверьте микрофон и разрешения Windows",
                );
                self.notice(&format!("{label} · {detail}"), true);
            }
            Ok(transcript) => {
                if s.internal {
                    self.view.test_text = transcript.text;
                    self.complete(Phase::Success)
                } else if self.view.prefs.output.types() && win::modifiers() != 0 {
                    s.pending = Some((transcript, Instant::now()));
                    self.view.status = Status::Processing;
                } else {
                    self.deliver(transcript)
                }
            }
        }
    }
    fn deliver(&mut self, t: Transcript) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let l = self.view.prefs.locale;
        if session.control.is_canceled() {
            self.complete(Phase::Canceled);
            return;
        }
        let output = self.view.prefs.output;
        let typed = !output.types()
            || session
                .target
                .is_some_and(|destination| destination.type_text(&t.text));
        let copied = !output.copies() || win::copy(self.windows.main, &t.text);
        self.complete(if typed && copied {
            Phase::Success
        } else {
            Phase::Error
        });
        if self.view.prefs.history {
            self.view.entries.insert(
                0,
                Row {
                    at: win::now(),
                    code: t.language,
                    text: t.text.clone(),
                },
            );
            self.view.entries.truncate(50);
            self.view.list_page = 0;
            self.remember();
        }
        if !typed || !copied {
            self.navigate(Page::Home);
            self.view.test_text = t.text;
            // The tray balloon lets the user open recovery on their own terms.
            // Do not steal focus or put the text itself in a system notification.
            self.dirty = true;
            self.notice(
                if !typed {
                    l.t(
                        "Введення зупинено. Скопіюйте текст із вікна EasySTT.",
                        "Typing stopped. Copy the text from EasySTT.",
                        "Ввод остановлен. Скопируйте текст из EasySTT.",
                    )
                } else {
                    l.t(
                        "Буфер зайнято. Спробуйте скопіювати ще раз.",
                        "Clipboard busy. Try copying again.",
                        "Буфер занят. Попробуйте скопировать снова.",
                    )
                },
                true,
            )
        }
    }
    fn complete(&mut self, phase: Phase) {
        if let Some(s) = self.session.take()
            && !s.internal
            && self.view.prefs.show_indicator
        {
            self.windows.place_hud(
                s.monitor,
                self.view.prefs.position,
                self.view.prefs.reduce_motion,
                Indicator {
                    style: self.view.prefs.style,
                    phase,
                    elapsed: 0.,
                    meter: &self.view.meter,
                },
            );
            self.hide_deadline = Some(Instant::now() + Duration::from_millis(570));
        }
        self.cache_deadline = Some(Instant::now() + Duration::from_secs(300));
        self.view.status = Status::Idle;
        win::cancel_binding(self.windows.main, false);
        self.tray(false);
        self.dirty = true
    }
}
