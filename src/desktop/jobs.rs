use super::*;

// A model error or a decoder panic must also stop the microphone worker.
struct StopCapture<'a>(&'a Control);
impl Drop for StopCapture<'_> {
    fn drop(&mut self) {
        self.0.finish();
    }
}

impl Session {
    fn type_progress(&mut self) {
        let (Some(live), Some(target)) = (&mut self.live, self.target) else {
            return;
        };
        if self.internal
            || self.pending.is_some()
            || live.typed == live.text.len()
            || self.control.stop.load(Ordering::Acquire)
        {
            return;
        }
        let mods = win::modifiers();
        let allowed = if let Some(shortcut) = self.held.filter(|k| win::held(*k)) {
            shortcut.modifiers | shortcut.modifier_bit()
        } else {
            0
        };
        if mods & !allowed != 0 || (live.waiting_for_release && mods != 0) {
            return;
        }
        match target.type_live(&live.text[live.typed..], allowed) {
            Insertion::Sent => {
                live.typed = live.text.len();
                live.waiting_for_release = false;
            }
            Insertion::Deferred => live.waiting_for_release = true,
            Insertion::Failed => self.target = None,
        }
    }

    fn type_final(&self, text: &str) -> bool {
        let Some(target) = self.target else {
            return false;
        };
        let Some(live) = &self.live else {
            return target.type_text(text);
        };
        let Some(rest) = text.strip_prefix(&live.text[..live.typed]) else {
            return false;
        };
        rest.is_empty() || target.type_live(rest, 0) == Insertion::Sent
    }
}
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
    pub(super) fn begin(&mut self, internal: bool, hotkey: Option<Shortcut>) {
        if self.session.is_some() || self.downloading.is_some() || self.view.capturing {
            return;
        }
        if self.view.paused && hotkey.is_some() {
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
        let live = self.view.prefs.live_typing && self.view.prefs.output.types();
        let mut request = self.view.prefs.request(&self.view.installed);
        if live {
            request.paragraphs = false;
        }
        let input = self.view.prefs.microphone.clone();
        let path = self.models.clone();
        let cache = self.engine.clone();
        let sender = self.tx.clone();
        self.session = Some(Session {
            control: control.clone(),
            target,
            monitor,
            internal,
            held: hotkey.filter(|_| self.view.prefs.mode == Mode::Hold),
            live: live.then(LiveInput::default),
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
        if !live {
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
                if live {
                    return thread::scope(|scope| {
                        // Bounded by MAX_SECONDS. Capture must never wait on
                        // decoding or lose input while a model is loading.
                        let (tx, rx) = mpsc::channel();
                        let mic_control = &control;
                        let mic = scope.spawn(move || {
                            record::capture_into(input.as_deref(), mic_control, |block| {
                                if tx.send(block).is_err() {
                                    mic_control.finish()
                                }
                            })
                        });
                        let stop = StopCapture(&control);
                        let mut slot = cache.lock().unwrap_or_else(|e| e.into_inner());
                        let engine = slot.get_or_insert_with(|| Engine::new(path));
                        let decoded = engine.prepare(&request).and_then(|_| {
                            engine.recognize_live(
                                rx.into_iter(),
                                &request,
                                || control.is_canceled(),
                                |text| {
                                    if !control.stop.load(Ordering::Acquire) {
                                        let _ = sender.send(Signal::Live(text.to_owned()));
                                    }
                                },
                            )
                        });
                        drop(stop);
                        mic.join().expect("capture worker").map_err(Problem::Mic)?;
                        decoded.map_err(Problem::Speech)
                    });
                }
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
    pub(super) fn live_text(&mut self, text: String) {
        let Some(s) = &mut self.session else { return };
        let Some(live) = &mut s.live else { return };
        if s.control.stop.load(Ordering::Acquire) || s.pending.is_some() {
            return;
        }
        if s.internal {
            self.view.test_text = text;
            self.dirty = true;
        } else if text.starts_with(&live.text) {
            // Coalesce all decoder updates queued within a single UI frame.
            live.text = text;
        }
    }
    pub(super) fn cancel_recording(&mut self) {
        if let Some(s) = &self.session {
            s.control.cancel();
            if s.internal {
                self.view.test_text.clear();
            }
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
        } else if !s.control.stop.load(Ordering::Acquire)
            && s.held.is_some_and(|shortcut| !win::held(shortcut))
        {
            s.control.finish();
        }
        let last_status = self.view.status;
        s.type_progress();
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
                    "Перевірте мікрофон і дозвіл системи",
                    "Check the microphone and system permissions",
                    "Проверьте микрофон и разрешения системы",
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
        let typed = !output.types() || session.type_final(&t.text);
        #[cfg(all(target_os = "linux", not(test)))]
        if std::env::var_os("EASYSTT_UI_TEST").is_some()
            && std::env::var_os("GITHUB_ACTIONS").is_some()
        {
            use sha2::{Digest, Sha256};
            eprintln!("Expected characters: {}", t.text.chars().count());
            eprintln!("Fixture digest: {:x}", Sha256::digest(t.text.as_bytes()));
        }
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
