//! Developer integration check. Reads only the explicit test fixtures.
use easystt::{prefs::Prefs, speech::*};
use std::time::Instant;
fn main() {
    let dir = std::path::Path::new("target/checks");
    let mut engine = Engine::new(dir.join("models"));
    let live = std::env::args().any(|arg| arg == "--live");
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
            let r = if live {
                let samples = std::cell::Cell::new(0);
                let blocks = audio.chunks(1280).map(|part| {
                    samples.set(samples.get() + part.len());
                    part.to_vec()
                });
                let mut last = String::new();
                let mut count = 0;
                let result = engine
                    .recognize_live(
                        blocks,
                        &req,
                        || false,
                        |prefix| {
                            if count == 0 {
                                println!(
                                    "First insertion at {:.2} s",
                                    samples.get() as f32 / 16000.
                                );
                                assert!(samples.get() < audio.len() / 2);
                            }
                            assert!(prefix.starts_with(&last) && prefix.len() > last.len());
                            last = prefix.into();
                            count += 1;
                        },
                    )
                    .unwrap();
                assert!(count >= 2 && result.text.starts_with(&last));
                println!("{count} insertions");
                result
            } else {
                engine.recognize(&audio, &req, || false).unwrap()
            };
            println!(
                "{name} auto={auto}: {} ({} ms, {:.1}s) {}",
                r.language,
                now.elapsed().as_millis(),
                audio.len() as f32 / 16000.,
                r.text
            );
            assert_eq!(&r.language, name);
            assert!(r.text.len() > 12);
            if live && name == "uk" {
                assert_eq!(r.text.matches("Веселка").count(), 1);
                assert!(!r.text.contains("що що ") && !r.text.contains("проти проти "));
            }
        }
        if live {
            let silent = std::iter::repeat_with(|| vec![0.; 1280]).take(54);
            assert!(matches!(
                engine.recognize_live(silent, &req, || false, |_| panic!("typed silence")),
                Err(Failure::Quiet)
            ));
            let canceled = std::cell::Cell::new(false);
            let mut reader = hound::WavReader::open(dir.join("uk.wav")).unwrap();
            let pcm = reader
                .samples::<i16>()
                .map(|v| v.unwrap() as f32 / 32768.)
                .collect::<Vec<_>>();
            req.language = "uk".into();
            let stream = std::iter::repeat_with(|| vec![0.; 1280])
                .take(50)
                .chain(pcm.chunks(1280).map(|p| p.to_vec()));
            let result = engine.recognize_live(
                stream,
                &req,
                || canceled.get(),
                |prefix| {
                    assert!(
                        !canceled.replace(true),
                        "received another update after cancel"
                    );
                    assert!(prefix.starts_with("Веселка"));
                },
            );
            assert!(matches!(result, Err(Failure::Canceled)));
            println!("Silence, delayed onset and cancel passed (auto={auto})");
        }
    }
    assert!(matches!(
        engine.recognize(&[0.; 16000], &req, || false),
        Err(Failure::Quiet)
    ));
}
