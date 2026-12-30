//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod agents;
pub mod apps;
pub(crate) mod ask;
pub mod audio;
pub mod awake;
pub mod banner;
pub mod calls;
pub mod asked;
pub mod caught;
pub mod chime;
pub mod clipboard;
pub mod context;
pub mod cursors;
pub mod files;
pub mod film;
pub mod frames;
pub mod coming;
pub mod corners;
pub mod compat;
pub mod drives;
pub mod folder;
pub mod going;
pub mod hear;
pub mod image;
pub mod keys;
pub mod live;
pub mod media;
pub mod net;
pub mod notify;
pub mod options;
pub mod power;
pub mod privacy;
pub mod quiet;
pub mod sqlite;
pub mod stats;
pub mod rightclick;
pub mod run;
pub mod setstyle;
pub mod signin;
pub mod snapbar;
pub mod still;
pub mod taskbar;
pub mod tasks;
pub mod tray;
pub mod tz;
pub mod util;
pub mod vault;
pub mod wallpaper;
pub mod web;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
