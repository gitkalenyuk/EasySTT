use easystt::{catalog, prefs::*, ui::*};
fn main() {
    let out = std::path::Path::new("target/checks/ui");
    std::fs::create_dir_all(out).unwrap();
    let mut v = View::default();
    let full = std::env::args().any(|a| a == "--all");
    for locale in [Locale::Uk, Locale::En, Locale::Ru] {
        v.prefs.locale = locale;
        if !full && locale != Locale::Uk {
            continue;
        }
        for theme in [Theme::Light, Theme::Dark] {
            v.prefs.theme = theme;
            for page in [
                Page::Welcome,
                Page::Models,
                Page::Practice,
                Page::Home,
                Page::Recording,
                Page::Speech,
                Page::Appearance,
                Page::History,
                Page::General,
            ] {
                v.page = page;
                v.pending_bytes = 0;
                v.installed = vec![catalog::TRIO.to_owned()];
                if page == Page::Models {
                    v.pending_bytes = 39930618;
                    v.installed.clear()
                }
                let (g, hits) = render(&v, 1.);
                assert!(
                    hits.iter()
                        .all(|h| h.x >= 0. && h.y >= 0. && h.x + h.w <= W && h.y + h.h <= H)
                );
                let filename = format!("{}-{theme:?}-{page:?}.png", locale.code());
                g.image.save_png(out.join(filename)).unwrap();
                if full && matches!(page, Page::Recording | Page::Home) {
                    v.prefs.live_typing = true;
                    let (g, hits) = render(&v, 1.);
                    if page == Page::Recording {
                        assert!(hits.iter().any(|h| h.action == Action::LiveTyping));
                    }
                    g.image
                        .save_png(
                            out.join(format!("{}-{theme:?}-{page:?}-Live.png", locale.code())),
                        )
                        .unwrap();
                    #[cfg(windows)]
                    {
                        v.prefs.secondary = Some(Shortcut {
                            modifiers: 0,
                            key: 5,
                        });
                        let (g, hits) = render(&v, 1.);
                        if page == Page::Recording {
                            assert!(hits.iter().any(|h| h.action == Action::ClearSecondary));
                        }
                        g.image
                            .save_png(
                                out.join(format!("{}-{theme:?}-{page:?}-Mouse.png", locale.code())),
                            )
                            .unwrap();
                        v.prefs.secondary = None;
                    }
                    v.prefs.live_typing = false;
                }
            }
        }
    }
}
