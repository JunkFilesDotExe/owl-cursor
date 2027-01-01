//! The owl itself: a jointed skeleton (`rig`), its decisions (`brain`) and its paint (`draw`).
//! Nothing in here knows about Windows, so the same owl can be rendered to a file for previews.
pub mod brain;
pub mod calendar;
mod party;
pub mod draw;
mod ink;
pub mod shapes;
#[cfg(windows)]
pub mod gpu;
pub mod math;
pub mod mischief;
pub mod note;
pub mod rig;
pub mod update;
pub mod roam;
mod zone;
pub use brain::{CursorKind, Input, Owl, Trick, TRICKS};
pub use party::{Act, Hat};
pub use draw::Theme;
