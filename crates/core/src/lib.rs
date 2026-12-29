//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod ask;
pub mod aurora;
pub mod brain;
pub mod calc;
pub mod claude;
pub mod codes;
pub mod config;
pub mod date;
pub mod day;
pub mod deed;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod line;
pub mod looks;
pub mod missed;
pub mod orb;
pub mod place;
pub mod plug;
pub mod question;
pub mod quickadd;
pub mod release;
pub mod remind;
pub mod removal;
pub mod reply;
pub mod search;
pub mod small;
pub mod speech;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod wheel;
pub mod when;
pub mod who;

pub use smooth_shapes::{color, geom, is_rtl, rect, rtl, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
