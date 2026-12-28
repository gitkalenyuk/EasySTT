pub mod catalog;
pub mod download;
pub mod draw;
pub mod icons;
pub mod motion;
#[cfg(unix)]
pub mod portable;
pub mod prefs;
pub mod record;
pub mod speech;
pub mod ui;
/// A live fragment can be deferred while a modifier is held. A failed
/// insertion might be partial and must never be attempted a second time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Insertion {
    Sent,
    Deferred,
    Failed,
}
#[cfg(windows)]
pub mod win;
