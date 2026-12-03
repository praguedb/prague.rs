//! praguec's plain Rust emission of schemas/*.prague
//! (`praguec generate --lang rust --emit plain`), kept exactly as emitted:
//! rustfmt skips them so a regeneration diffs clean.
#[rustfmt::skip]
pub mod catalog;
#[rustfmt::skip]
pub mod shop;
#[rustfmt::skip]
pub mod shop_writer;
#[rustfmt::skip]
pub mod showfeed;
#[rustfmt::skip]
pub mod tenant;
#[rustfmt::skip]
pub mod wide;
