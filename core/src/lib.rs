//! NapZip core: everything the app does with archives, without any window code.
//!
//! The heavy lifting is done by 7-Zip (`7z.exe` + `7z.dll`), started as a child
//! process. This crate builds the commands, reads the answers, and adds what
//! 7-Zip does not decide by itself: smart folders, Arabic names in old ZIP
//! files, safe replacing, and warnings about suspicious files.

pub mod archive;
pub mod create;
pub mod engine;
pub mod names;
pub mod paths;
pub mod risk;

pub use archive::{Conflict, Entry, ExtractOpts, Extracted, Listing, Mode};
pub use create::{CreateOpts, Created};
pub use engine::{Cancel, Engine, Error, Progress};
