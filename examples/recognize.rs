//! Developer integration check. Reads only the explicit test fixtures.
use easystt::{prefs::Prefs, speech::*};
use std::time::Instant;
fn main() {
    let dir = std::path::Path::new("target/checks");
    let mut engine = Engine::new(dir.join("models"));
    let mut prefs = Prefs::default();
    if std::env::args().any(|arg| arg == "--extended") {
        prefs.candidates.push("pl".into());
    }
    let mut req = prefs.request(&[]);
    for auto in [true, false] {
        if !auto {
            req.candidates.clear()
        }
        for name in &prefs.candidates {
            req.language = name.clone();
            let mut reader = hound::WavReader::open(dir.join(format!("{name}.wav"))).unwrap();
            let audio = reader
                .samples::<i16>()
                .map(|x| x.unwrap() as f32 / 32768.)
                .collect::<Vec<_>>();
            let now = Instant::now();
            let r = engine.recognize(&audio, &req, || false).unwrap();
            println!(
                "{name} auto={auto}: {} ({} ms, {:.1}s) {}",
                r.language,
                now.elapsed().as_millis(),
                audio.len() as f32 / 16000.,
                r.text
            );
            assert_eq!(&r.language, name);
            assert!(r.text.len() > 12);
        }
    }
    assert!(matches!(
        engine.recognize(&[0.; 16000], &req, || false),
        Err(Failure::Quiet)
    ));
}
