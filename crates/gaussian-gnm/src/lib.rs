//! GNM Body v4 evaluation and splat-to-surface binding.
//!
//! GNM is Google's parametric human model, released under Apache-2.0 at
//! <https://github.com/google/GNM>. This crate reimplements its linear forward pass and
//! swing-twist rig, and is tested against values from Google's evaluator.

mod binding;
mod crop;
mod model;
#[cfg(feature = "npz")]
mod npz;
mod pack;

pub use binding::{Alignment, BindError, Placement, SurfaceBinding};
pub use model::{GnmModel, GnmState, Parameter, Region};
#[cfg(feature = "npz")]
pub use npz::read_vertex_groups;

/// Why a model could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The file ends early or holds inconsistent data.
    #[error("malformed GNM model: {0}")]
    Malformed(String),
    /// The model uses something this evaluator does not implement.
    #[error("unsupported GNM model: {0}")]
    Unsupported(String),
}

/// A parameter array has the wrong length or holds a non-finite value.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ParameterError {
    /// The array does not match the model.
    #[error("{name} needs {expected} values, got {actual}")]
    Length {
        /// Parameter name.
        name: &'static str,
        /// Length that the model needs.
        expected: usize,
        /// Length that was passed.
        actual: usize,
    },
    /// The array has a NaN or infinite value.
    #[error("{0} has a non-finite value")]
    NonFinite(&'static str),
}
