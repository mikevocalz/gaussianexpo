//! Scenes, rigs and views, with the C ABI that Swift, Kotlin and C++ use.

pub mod ffi;
mod registry;
mod rig;
mod scene;
mod view;

pub use rig::{Frame, Rig};
pub use scene::{Scene, SceneSync};
pub use view::{RenderOutcome, View};
