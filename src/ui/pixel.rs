//! A small true-colour pixel surface for terminal cells.
//!
//! Every cell is split into four pixels. When the surface is painted, each cell
//! picks the quadrant block and the two colours that fit its pixels best, which
//! gives scenes twice the terminal resolution in both directions. Glyphs such as
//! rain or stars sit on top of the pixels and blend with whatever is behind them.

pub mod canvas;
pub mod color;
pub mod curve;
pub mod label;
pub mod noise;

pub use canvas::{PixelCanvas, Stage};
pub use color::{Rgb, blend};
