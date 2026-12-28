//! Run the full-context pass after the key is released. No audio is written to disk.
use crate::catalog::{LID, PARA, VAD, find};
use std::path::PathBuf;
use tinyasr::{Files, Models, Transcription, lid};
mod live;
#[derive(Clone, Debug)]
pub struct Request {
    /// An empty list means manual language selection.
    pub candidates: Vec<String>,
    pub language: String,
    pub packs: Vec<(String, Vec<String>)>,
    pub paragraphs: bool,
    pub fast: bool,
}
impl Request {
    pub fn pack_for(&self, lang: &str) -> Option<&str> {
        self.packs
            .iter()
            .find(|(_, codes)| codes.iter().any(|code| code == lang))
            .map(|(pack, _)| pack.as_str())
    }
}
#[derive(Debug)]
pub struct Transcript {
    pub text: String,
    pub language: String,
}
#[derive(Debug)]
pub enum Failure {
    Quiet,
    Model(String),
    Canceled,
}
pub struct Engine {
    dir: PathBuf,
    detector: Option<lid::Model>,
    active: Option<(String, bool, Models)>,
}
impl Engine {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            detector: None,
            active: None,
        }
    }
    fn bytes(&self, id: &str) -> Result<Vec<u8>, Failure> {
        find(id)
            .ok_or_else(|| Failure::Model(id.into()))?
            .read(&self.dir)
            .map_err(Failure::Model)
    }
    fn threads() -> usize {
        std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4))
    }
    fn load_detector(&mut self) -> Result<&lid::Model, Failure> {
        if self.detector.is_none() {
            let mut lid = lid::Model::from_bytes(&self.bytes(LID)?).map_err(model_error)?;
            lid.set_vad(&self.bytes(VAD)?).map_err(model_error)?;
            lid.set_threads(Self::threads());
            self.detector = Some(lid);
        }
        Ok(self.detector.as_ref().unwrap())
    }
    fn model(&mut self, id: &str, para: bool) -> Result<&Models, Failure> {
        if !self
            .active
            .as_ref()
            .is_some_and(|(key, p, _)| key == id && *p == para)
        {
            self.active = None;
            let mut models = Models::load(Files {
                asr: &self.bytes(id)?,
                vad: &self.bytes(VAD)?,
            })
            .map_err(model_error)?;
            if para {
                models
                    .set_para(Some(&self.bytes(PARA)?))
                    .map_err(model_error)?;
            }
            models.set_threads(Self::threads());
            self.active = Some((id.into(), para, models));
        }
        Ok(&self.active.as_ref().unwrap().2)
    }
    pub fn prepare(&mut self, req: &Request) -> Result<(), Failure> {
        if req.candidates.len() > 1 {
            self.load_detector()?;
        }
        if req.packs.len() == 1 {
            self.model(&req.packs[0].0, req.paragraphs)?;
        }
        Ok(())
    }
    pub fn recognize(
        &mut self,
        pcm: &[f32],
        req: &Request,
        cancel: impl Fn() -> bool,
    ) -> Result<Transcript, Failure> {
        if pcm.len() < 1600 || !pcm.iter().any(|x| x.abs() > 0.001) {
            return Err(Failure::Quiet);
        }
        if cancel() {
            return Err(Failure::Canceled);
        }
        let lang = if req.candidates.len() > 1 {
            let choices: Vec<_> = req.candidates.iter().map(String::as_str).collect();
            let audio = &pcm[..pcm.len().min(60 * 16000)];
            let (lang, _) = self
                .load_detector()?
                .detect(audio, &choices)
                .ok_or(Failure::Quiet)?;
            lang
        } else {
            req.candidates.first().unwrap_or(&req.language).clone()
        };
        if cancel() {
            return Err(Failure::Canceled);
        }
        let pack = req
            .pack_for(&lang)
            .ok_or_else(|| Failure::Model(lang.clone()))?;
        let model = self.model(pack, req.paragraphs)?;
        let mut decoder = Transcription::new(
            model,
            &lang,
            if req.fast { 1 } else { tinyasr::DEFAULT_BEAM },
        )
        .map_err(Failure::Model)?;
        let mut text = String::new();
        for part in pcm.chunks(16000 * 15) {
            if cancel() {
                return Err(Failure::Canceled);
            }
            decoder.push(part);
            for words in decoder.by_ref() {
                if cancel() {
                    return Err(Failure::Canceled);
                }
                append_words(&mut text, &words);
            }
        }
        decoder.finish();
        for words in decoder {
            if cancel() {
                return Err(Failure::Canceled);
            }
            append_words(&mut text, &words)
        }
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err(Failure::Quiet);
        }
        Ok(Transcript {
            text,
            language: lang,
        })
    }
}
fn model_error(err: &str) -> Failure {
    Failure::Model(err.to_owned())
}
fn append_words(out: &mut String, words: &[tinyasr::Word]) {
    for w in words {
        if !w.join
            && !out.is_empty()
            && !out.ends_with(char::is_whitespace)
            && !w.text.starts_with(char::is_whitespace)
        {
            out.push(' ')
        }
        out.push_str(&w.text)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Run tools/test-models.ps1 first"]
    fn every_language_in_the_picker_matches_the_pinned_detector() {
        let mut engine = Engine::new("target/checks/models".into());
        let model = engine.load_detector().unwrap();
        let labels = model.languages();
        let codes = crate::catalog::languages()
            .values()
            .flatten()
            .collect::<std::collections::BTreeSet<_>>();
        let unmatched: Vec<_> = codes
            .iter()
            .filter(|code| {
                !labels
                    .iter()
                    .any(|label| label.as_str() == crate::catalog::spoken_code(code))
            })
            .collect();
        assert!(
            unmatched.is_empty(),
            "Unexpected detector mapping: {unmatched:?}. Detector labels: {labels:?}"
        );
    }
    #[test]
    fn punctuation_and_joined_units() {
        let mut result = String::new();
        let data = [
            ("Тест", false),
            ("!", true),
            ("\n\n", true),
            ("День", true),
            ("другий.", false),
            ("你好", true),
        ];
        let words = data.map(|(t, join)| tinyasr::Word {
            text: t.into(),
            join,
            start: 0.,
            end: 0.,
        });
        append_words(&mut result, &words);
        assert_eq!(result, "Тест!\n\nДень другий.你好");
    }
}
