//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod beat;
pub mod board;
pub mod calc;
pub mod cities;
pub mod codes;
pub mod config;
pub mod cursors;
pub mod date;
pub mod edit;
pub mod emoji;
pub mod feeds;
pub mod folders;
pub mod i18n;
pub mod ics;
pub mod isle;
pub mod keys;
pub mod live;
pub mod layout;
pub mod options;
pub mod places;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod scene;
pub mod search;
pub mod setups;
pub mod share;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tongue;
pub mod tray_menu;
pub mod usage;
pub mod zones;

pub use styled_shapes::{around, color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Styled";
