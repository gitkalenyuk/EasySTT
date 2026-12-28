//! The only allowed downloads. Integrity is checked again before decoding any model.
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path, sync::OnceLock};

pub const VAD: &str = "silero_vad.onnx.gz";
pub const LID: &str = "tinylid.bin.gz";
pub const PARA: &str = "tinypar.tpar.gz";
pub const TRIO: &str = "en-ru-uk.tzf.gz";

#[derive(Deserialize, Debug)]
pub struct Asset {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Deserialize, Debug)]
pub struct Catalog {
    pub revision: String,
    pub files: Vec<Asset>,
}
pub fn catalog() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/models.json")).expect("embedded manifest")
    })
}
pub fn find(name: &str) -> Option<&'static Asset> {
    catalog().files.iter().find(|f| f.name == name)
}
impl Asset {
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/TelegramMessenger/TinyASR/resolve/{}/models/{}",
            catalog().revision,
            self.name
        )
    }
    pub fn present(&self, dir: &Path) -> bool {
        dir.join(&self.name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == self.bytes)
    }
    pub fn validate(&self, data: &[u8]) -> bool {
        data.len() as u64 == self.bytes && format!("{:x}", Sha256::digest(data)) == self.sha256
    }
    pub fn read(&self, dir: &Path) -> Result<Vec<u8>, String> {
        if !self.present(dir) {
            return Err(format!("Missing file: {}", self.name));
        }
        let compressed = std::fs::read(dir.join(&self.name)).map_err(|e| e.to_string())?;
        if !self.validate(&compressed) {
            return Err(format!("SHA-256: {}", self.name));
        }
        let mut bytes = Vec::with_capacity(compressed.len() * 2);
        let limit = 128 * 1024 * 1024;
        GzDecoder::new(&compressed[..])
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 >= limit {
            return Err(self.name.clone());
        }
        Ok(bytes)
    }
}
pub fn required(packs: &[String], auto: bool, para: bool) -> Vec<&'static Asset> {
    let mut res = vec![find(VAD).unwrap()];
    if auto {
        res.push(find(LID).unwrap());
    }
    if para {
        res.push(find(PARA).unwrap());
    }
    for pack in packs {
        if let Some(asset) = find(pack).filter(|s| s.name.ends_with(".tzf.gz"))
            && !res.iter().any(|a| a.name == *pack)
        {
            res.push(asset)
        }
    }
    res
}
pub fn total(files: &[&Asset]) -> u64 {
    files.iter().map(|f| f.bytes).sum()
}
pub fn languages() -> &'static std::collections::BTreeMap<String, Vec<String>> {
    static LANGUAGES: OnceLock<std::collections::BTreeMap<String, Vec<String>>> = OnceLock::new();
    LANGUAGES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/languages.json")).expect("language metadata")
    })
}
pub fn pack_for(code: &str, preferred: &[String]) -> Option<&'static str> {
    let data = languages();
    let has = |p: &str| {
        data.get(p)
            .is_some_and(|codes| codes.iter().any(|c| c == code))
    };
    for p in preferred {
        if has(p) {
            return data.get_key_value(p).map(|(key, _)| key.as_str());
        }
    }
    if has(TRIO) {
        return Some(TRIO);
    }
    data.keys()
        .filter(|p| has(p))
        .min_by_key(|p| p.len())
        .map(String::as_str)
}
/// Match TinyLID's spoken labels. Most suffixes are orthographies or accents.
/// The Kurdish labels are separate classes (kmr and ckb upstream).
pub fn spoken_code(code: &str) -> &str {
    if matches!(code, "ku-Sorani" | "ku-Kurmanji") {
        code
    } else {
        code.split(['-', '_']).next().unwrap_or(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_release() {
        let files = required(&[TRIO.to_owned(), TRIO.to_owned()], true, true);
        assert_eq!(files.len(), 4);
        assert_eq!(total(&files), 39_930_618);
        assert_eq!(catalog().files.len(), 41);
        assert!(find("../models").is_none());
        for f in &catalog().files {
            assert!(f.name.ends_with(".gz") && !f.name.contains(['\\', '/']));
            assert_eq!(f.sha256.len(), 64);
            assert!(!f.validate(b"not a valid model"));
        }
    }
    #[test]
    fn language_lookup() {
        assert_eq!(languages().len(), 38);
        assert_eq!(pack_for("en", &[]), Some(TRIO));
        assert_eq!(
            pack_for("en", &["en-es-it-pt.tzf.gz".into()]),
            Some("en-es-it-pt.tzf.gz")
        );
        assert!(pack_for("missing", &[]).is_none());
        for (p, l) in languages() {
            assert!(find(p).is_some());
            assert!(!l.is_empty())
        }
    }
}
