//! The owl itself: a jointed skeleton (`rig`), its decisions (`brain`) and its paint (`draw`).
//! Nothing in here knows about Windows, so the same owl can be rendered to a file for previews.
pub mod brain;
pub mod draw;
mod ink;
pub mod math;
pub mod rig;
pub use brain::{CursorKind, Input, Owl, Trick, TRICKS};
pub use draw::Theme;
