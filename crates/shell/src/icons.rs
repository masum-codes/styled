//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use styled_platform::image::Pixels;
use styled_platform::{apps, image};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Pictures of GIFs, by their address.
pub const GIF: &str = "gif:";

/// Our own wallpapers, by name.
pub const SCENE: &str = "scene:";

/// The wallpaper of the user, by its file.
pub const OWN: &str = "own:";

/// A picture for the widget with pictures.
pub const PHOTO: &str = "photo:";

/// The mark of the app in a colour.
pub const MARK: &str = "mark:";
/// The one Windows has for its Run window.
pub const RUN: &str = "run:";

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(u) = key.strip_prefix(GIF) {
        return image::decode(&styled_platform::web::fetch(u, 2 << 20, |_| {}).ok()?, 320).ok();
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(PHOTO) {
        return image::upright(p, 1000).ok();
    }
    if let Some(s) = key.strip_prefix(SCENE) {
        return crate::wall::small(s);
    }
    if let Some(p) = key.strip_prefix(OWN) {
        return crate::wall::small_own(p);
    }
    if let Some(s) = key.strip_prefix(crate::mate::SMALL) {
        return crate::mate::small(s);
    }
    if let Some(s) = key.strip_prefix(crate::cursor::SMALL) {
        return crate::cursor::small(s);
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key == RUN {
        return apps::run_icon(SIZE.load(Relaxed)).map(image::trim);
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}
