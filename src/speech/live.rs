//! Streaming dictation. Never send editable hypotheses as keystrokes:
//! a later decoder revision must not erase text in another application.
use super::{Engine, Failure, Request, Transcript, append_words};
use std::time::Instant;
use tinyasr::{Event, Options, Session, Word};

const RATE: usize = tinyasr::SAMPLE_RATE as usize;
const STEP: usize = RATE * 80 / 1000;

impl Engine {
    /// Consume new audio once. Each update is a strictly growing UTF-8 prefix
    /// of the returned transcript. The last, unsettled words arrive at finish.
    pub fn recognize_live(
        &mut self,
        mut audio: impl Iterator<Item = Vec<f32>>,
        req: &Request,
        canceled: impl Fn() -> bool,
        mut progress: impl FnMut(&str),
    ) -> Result<Transcript, Failure> {
        if canceled() {
            return Err(Failure::Canceled);
        }
        let mut start = Vec::new();
        let lang = if req.candidates.len() > 1 {
            let choices: Vec<_> = req.candidates.iter().map(String::as_str).collect();
            let lid = self.load_detector()?;
            // Wait for speech, not just wall time. Keep a little leading
            // silence, including the onset, and replay it to ASR only once.
            let mut probe = 18 * STEP;
            let mut first_voice = None;
            let mut last_guess = None;
            loop {
                let Some(mut block) = audio.next() else {
                    break lid.detect(&start, &choices).ok_or(Failure::Quiet)?.0;
                };
                if canceled() {
                    return Err(Failure::Canceled);
                }
                start.append(&mut block);
                if start.len() < probe {
                    continue;
                }
                probe = start.len() + 8 * STEP;
                if let Some((language, confidence)) = lid.detect(&start, &choices) {
                    let first = first_voice.get_or_insert(start.len());
                    let elapsed = start.len() - *first;
                    let agrees = last_guess.as_ref() == Some(&language);
                    if confidence >= 0.90
                        || (agrees && confidence >= 0.75)
                        || (agrees && elapsed >= 40 * STEP && confidence >= 0.40)
                        || elapsed >= 64 * STEP
                    {
                        break language;
                    }
                    last_guess = Some(language);
                } else if start.len() > 3 * RATE {
                    start.drain(..start.len() - RATE);
                    probe = start.len() + 8 * STEP;
                    first_voice = None;
                    last_guess = None;
                }
            }
        } else {
            req.candidates.first().unwrap_or(&req.language).clone()
        };
        if canceled() {
            return Err(Failure::Canceled);
        }
        let pack = req
            .pack_for(&lang)
            .ok_or_else(|| Failure::Model(lang.clone()))?;
        // Paragraph formatting changes already written sentences at finish.
        // Leave it to end-of-recording mode. Live typing never presses Enter.
        let model = self.model(pack, false)?;
        let clock = Instant::now();
        let mut session = Session::new(
            model,
            &lang,
            Options {
                clock: Some(Box::new(move || clock.elapsed().as_secs_f64())),
                beam: if req.fast { 1 } else { tinyasr::DEFAULT_BEAM },
                low_cpu: req.fast,
                ..Options::default()
            },
        )
        .map_err(Failure::Model)?;

        let mut words = StableText::default();
        let mut samples = 0;
        for block in std::iter::once(start).chain(audio) {
            for part in block.chunks(STEP) {
                if canceled() {
                    return Err(Failure::Canceled);
                }
                samples += part.len();
                let before = words.text.len();
                words.observe_audio(part, samples);
                words.update(session.push(part), samples);
                if words.text.len() > before && !canceled() {
                    progress(&words.text);
                }
            }
        }
        if canceled() {
            return Err(Failure::Canceled);
        }
        words.update(session.finish(), samples);
        if canceled() {
            return Err(Failure::Canceled);
        }
        if words.text.is_empty() {
            return Err(Failure::Quiet);
        }
        Ok(Transcript {
            text: words.text,
            language: lang,
        })
    }
}

#[derive(Default)]
struct StableText {
    text: String,
    published: Vec<Word>,
    previous: Vec<Word>,
    changed: usize,
    last_sound: usize,
}

impl StableText {
    fn observe_audio(&mut self, part: &[f32], samples: usize) {
        // A long word or a slow re-decode can leave the partial unchanged even
        // while speech continues. Only allow the pause shortcut in quiet audio.
        if part.iter().map(|x| x * x).sum::<f32>() > part.len() as f32 * 0.00001 {
            self.last_sound = samples;
        }
    }

    fn update(&mut self, events: Vec<Event>, samples: usize) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.complete_prefix(&words, false);
                    let at = boundary(&self.published, &words);
                    append_words(&mut self.text, &words[at..]);
                    // A late commit can cover just the first of several
                    // sentences that are already visible in the field.
                    let consumed = if at == words.len() {
                        boundary(&words, &self.published)
                    } else {
                        self.published.len()
                    };
                    self.published.drain(..consumed);
                    self.previous.clear();
                }
                Event::Partial { open, .. } => {
                    // Ignore the speculative streaming tail. Require agreement
                    // across full-context passes and keep the last word open.
                    if open == self.previous {
                        continue;
                    }
                    if !self.complete_prefix(&open, true) {
                        self.previous = open;
                        self.changed = samples;
                        continue;
                    }
                    let at = boundary(&self.published, &open);
                    let old = boundary(&self.published, &self.previous);
                    let count = open[at..]
                        .iter()
                        .take(open.len().saturating_sub(at + 1))
                        .zip(&self.previous[old..])
                        .take_while(|(a, b)| a.text == b.text && a.join == b.join)
                        .count();
                    self.publish(&open[at..at + count]);
                    self.previous = open;
                    self.changed = samples;
                }
                Event::Eou { .. } | Event::Replace(_) => {}
            }
        }
        // TinyASR suppresses duplicate events. During a pause even a single
        // word should reach the field without waiting for key release.
        if !self.previous.is_empty()
            && samples.saturating_sub(self.changed) >= RATE
            && samples.saturating_sub(self.last_sound) >= STEP * 5
        {
            let words = std::mem::take(&mut self.previous);
            self.complete_prefix(&words, false);
            let at = boundary(&self.published, &words);
            self.publish(&words[at..]);
        }
    }

    // The last published token can be the beginning of a longer word in a
    // later pass. Extend only the same stretch of audio, never the next word.
    // An unconfirmed extension must wait before we type anything after it.
    fn complete_prefix(&mut self, words: &[Word], partial: bool) -> bool {
        let Some(last) = self.published.last_mut() else {
            return true;
        };
        let Some((i, word)) = words
            .iter()
            .enumerate()
            .filter(|(_, w)| w.start < last.end && w.end > last.start)
            .min_by(|(_, a), (_, b)| {
                (a.start - last.start)
                    .abs()
                    .total_cmp(&(b.start - last.start).abs())
            })
        else {
            return true;
        };
        let Some(rest) = word.text.strip_prefix(&last.text) else {
            return true;
        };
        if (word.start - last.start).abs() > 0.24
            || !last.text.ends_with(char::is_alphanumeric)
            || !rest.contains(char::is_alphanumeric)
        {
            return true;
        }
        if partial
            && (i + 1 == words.len()
                || !self.previous.iter().any(|p| {
                    (p.start - word.start).abs() <= 0.24 && same_word(&p.text, &word.text)
                }))
        {
            return false;
        }
        self.text.push_str(rest);
        last.clone_from(word);
        true
    }

    fn publish(&mut self, words: &[Word]) {
        append_words(&mut self.text, words);
        self.published.extend_from_slice(words);
    }
}

// Return the first word of the new hypothesis beyond the published audio.
// TinyASR adjusts timestamps and occasionally splits or joins earlier words.
// Prefer the exact prefix, then align a matching local phrase, and only use
// time alone when the words at the boundary have themselves been rewritten.
fn boundary(published: &[Word], words: &[Word]) -> usize {
    let Some(last) = published.last() else {
        return 0;
    };
    if published
        .iter()
        .zip(words)
        .all(|(a, b)| same_word(&a.text, &b.text))
    {
        return published.len().min(words.len());
    }
    let mut at = words.partition_point(|w| (w.start + w.end) * 0.5 <= last.end);
    let mut best = (0, f32::INFINITY);
    for (i, w) in words.iter().enumerate() {
        let distance = (w.end - last.end).abs();
        if distance > 0.6 {
            continue;
        }
        let same = published
            .iter()
            .rev()
            .zip(words[..=i].iter().rev())
            .take(6)
            .take_while(|(a, b)| same_word(&a.text, &b.text))
            .count();
        if same > 0 && (same > best.0 || (same == best.0 && distance < best.1)) {
            best = (same, distance);
            at = i + 1;
        }
    }
    at
}

fn same_word(a: &str, b: &str) -> bool {
    fn stem(s: &str) -> &str {
        s.trim_end_matches([
            '.', '!', '?', ',', '…', '。', '！', '？', '،', '，', ':', ';',
        ])
    }
    a == b || (!stem(a).is_empty() && stem(a).to_lowercase() == stem(b).to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn words(text: &str, start: f32) -> Vec<Word> {
        text.split_whitespace()
            .enumerate()
            .map(|(i, w)| Word {
                text: w.into(),
                join: false,
                start: start + i as f32 * 0.3,
                end: start + i as f32 * 0.3 + 0.2,
            })
            .collect()
    }
    fn partial(text: &str, start: f32) -> Event {
        Event::Partial {
            open: words(text, start),
            tail: words("непевно", start + 1.),
        }
    }
    #[test]
    fn never_publishes_tail_or_repeats_a_retimed_phrase() {
        let mut out = StableText::default();
        out.update(vec![partial("Привіт як ваш", 0.)], STEP);
        assert!(out.text.is_empty());
        out.update(vec![partial("Привіт як ваші справи", 0.26)], 5 * STEP);
        assert_eq!(out.text, "Привіт як");
        out.update(vec![partial("Привіт як ваші справи сьо", 0.0)], 9 * STEP);
        assert_eq!(out.text, "Привіт як ваші справи");
        out.update(
            vec![Event::Commit(words(
                "Привіт, як ваші справи сьогодні?",
                0.25,
            ))],
            12 * STEP,
        );
        assert_eq!(out.text, "Привіт як ваші справи сьогодні?");
    }
    #[test]
    fn late_commit_and_deliberate_repetitions_survive() {
        let mut out = StableText::default();
        out.publish(&words("Так. Дуже, дуже", 0.));
        out.update(vec![Event::Commit(words("Так.", 0.))], RATE);
        out.update(
            vec![Event::Commit(words("Дуже, дуже добре.", 0.3))],
            2 * RATE,
        );
        out.update(vec![Event::Commit(words("Добре.", 1.2))], 3 * RATE);
        assert_eq!(out.text, "Так. Дуже, дуже добре. Добре.");
    }
    #[test]
    fn sentence_boundary_survives_word_merges_and_case_changes() {
        let mut out = StableText::default();
        out.publish(&words("Рай дуга над містом", 0.));
        out.update(
            vec![Event::Commit(words("Райдуга над містом. Завтра", 0.2))],
            RATE,
        );
        assert_eq!(out.text, "Рай дуга над містом Завтра");
        assert_eq!(boundary(&words("дуже", 0.), &words("дуже дуже", 0.)), 1);
    }
    #[test]
    fn one_word_survives_a_silent_pause_and_finish() {
        let mut out = StableText::default();
        out.update(vec![partial("Гаразд.", 0.)], RATE);
        assert!(out.text.is_empty());
        out.update(vec![], 2 * RATE);
        assert_eq!(out.text, "Гаразд.");
        out.update(vec![Event::Commit(words("Гаразд.", 0.32))], 3 * RATE);
        assert_eq!(out.text, "Гаразд.");
    }
    #[test]
    fn growing_word_is_completed_once_without_retyping_its_prefix() {
        let mut out = StableText::default();
        out.publish(&words("Це рай", 0.));
        out.update(vec![partial("Це райдуга над", 0.04)], STEP);
        assert_eq!(out.text, "Це рай");
        out.update(vec![partial("Це райдуга, над містом", 0.)], 4 * STEP);
        assert_eq!(out.text, "Це райдуга, над");
        out.update(
            vec![Event::Commit(words("Це райдуга, над містом.", 0.))],
            RATE,
        );
        assert_eq!(out.text, "Це райдуга, над містом.");
        out.publish(&words("День", 2.));
        out.update(vec![Event::Commit(words("Деньок.", 2.))], 3 * RATE);
        assert_eq!(out.text, "Це райдуга, над містом. Деньок.");
    }

    #[test]
    fn a_later_word_with_the_same_prefix_is_still_separate() {
        let mut out = StableText::default();
        out.publish(&words("I", 0.));
        out.update(vec![Event::Commit(words("I imagine", 0.))], RATE);
        assert_eq!(out.text, "I imagine");
        out.publish(&words("я", 2.));
        out.update(vec![Event::Commit(words("я яблуко.", 2.))], 3 * RATE);
        assert_eq!(out.text, "I imagine я яблуко.");
    }

    #[test]
    fn continuing_speech_is_not_a_pause_during_a_slow_update() {
        let mut out = StableText::default();
        out.update(vec![partial("Метеор.", 0.)], RATE);
        out.observe_audio(&[0.1; STEP], 2 * RATE);
        out.update(vec![], 2 * RATE);
        assert!(out.text.is_empty());
        out.update(
            vec![Event::Commit(words("Метеорологічне явище.", 0.))],
            3 * RATE,
        );
        assert_eq!(out.text, "Метеорологічне явище.");
    }

    #[test]
    fn a_lengthened_word_with_new_punctuation_is_not_repeated() {
        let mut out = StableText::default();
        out.publish(&words("Оптичне та метеорологічне.", 0.));
        let mut corrected = words("Оптичне та метеорологічне явище.", 0.);
        corrected[2].end += 0.94;
        corrected[3].start += 0.94;
        corrected[3].end += 0.94;
        out.update(vec![Event::Commit(corrected)], 3 * RATE);
        assert_eq!(out.text, "Оптичне та метеорологічне. явище.");
    }
    #[test]
    fn cancellation_does_not_read_audio_or_load_models() {
        let mut engine = Engine::new("unused".into());
        let never = std::iter::from_fn(|| panic!("read after cancellation"));
        let result = engine.recognize_live(
            never,
            &crate::prefs::Prefs::default().request(&[]),
            || true,
            |_| panic!(),
        );
        assert!(matches!(result, Err(Failure::Canceled)));
    }
}
