//! Scenes, rigs and views, with the C ABI that Swift, Kotlin and C++ use.

pub mod ffi;
mod registry;
mod rig;
mod scene;
#[cfg(test)]
mod testing;
mod view;

pub use rig::{Frame, Rig};
pub use scene::{Bound, RegionError, Scene, SceneSync};
pub use view::{RenderOutcome, View};
