use std::error::Error;
use std::fmt::{Display, Formatter};

use crate::{ANDROID_XR_BLENDSHAPE_COUNT, CanonicalFaceFrame};

/// A row-major linear projection from 68 `OpenXR` parameters to GNM PCA coefficients.
///
/// Google's Apache-2.0 GNM conversion documentation describes OpenXR-to-PCA conversion as a
/// regularized least-squares projection. This type is the runtime boundary for a matrix generated
/// by that public conversion process; it does not embed or derive any matrix by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenXrToGnmProjection {
    matrix: Vec<f32>,
    expression_len: usize,
    bounded: bool,
}

impl OpenXrToGnmProjection {
    /// Creates a projection from a row-major matrix with shape `68 × expression_len`.
    ///
    /// Row `i` is the contribution of `OpenXR` channel `i` to every PCA coefficient.
    ///
    /// # Errors
    /// Returns an error when the matrix shape is wrong, `expression_len` is zero, or a value is not
    /// finite.
    pub fn from_row_major(matrix: Vec<f32>, expression_len: usize) -> Result<Self, ProjectionError> {
        if expression_len == 0 {
            return Err(ProjectionError::EmptyExpressionSpace);
        }
        let expected = ANDROID_XR_BLENDSHAPE_COUNT * expression_len;
        if matrix.len() != expected {
            return Err(ProjectionError::Length { expected, actual: matrix.len() });
        }
        if let Some(index) = matrix.iter().position(|value| !value.is_finite()) {
            return Err(ProjectionError::NonFinite { index });
        }
        let bounded = matrix.iter().all(|v| v.abs() <= f32::MAX / 256.0);
        Ok(Self { matrix, expression_len, bounded })
    }

    /// Creates a projection from little-endian `f32` bytes in the same row-major layout.
    ///
    /// This is the format produced by the projection generation pipeline. Matrix provenance and
    /// checksums must be verified by the caller or asset pipeline before use.
    ///
    /// # Errors
    /// Returns an error when the byte length is wrong, `expression_len` is zero, or a value is not
    /// finite.
    pub fn from_le_bytes(bytes: &[u8], expression_len: usize) -> Result<Self, ProjectionError> {
        if expression_len == 0 {
            return Err(ProjectionError::EmptyExpressionSpace);
        }
        let expected = ANDROID_XR_BLENDSHAPE_COUNT * expression_len * size_of::<f32>();
        if bytes.len() != expected {
            return Err(ProjectionError::ByteLength { expected, actual: bytes.len() });
        }
        let values: Vec<f32> = bytes.as_chunks::<4>().0.iter().copied().map(f32::from_le_bytes).collect();
        Self::from_row_major(values, expression_len)
    }

    /// Number of GNM PCA expression coefficients produced by the projection.
    #[must_use]
    pub const fn expression_len(&self) -> usize {
        self.expression_len
    }

    /// Projects one canonical `OpenXR` frame into GNM PCA coefficients.
    #[must_use]
    pub fn project(&self, frame: &CanonicalFaceFrame) -> Vec<f32> {
        let mut output = vec![0.0; self.expression_len];
        self.accumulate(frame, &mut output);
        output
    }

    /// Writes a full expression frame into reusable storage. Supply a same-basis detail vector
    /// to add independent animation controls or pass `None` for pure tracking. Never accumulates
    /// across ticks. A rejected frame leaves the previous output untouched.
    ///
    /// # Errors
    /// Rejects wrong lengths, non-finite controls and values that could overflow the output.
    pub fn project_into(
        &self,
        frame: &CanonicalFaceFrame,
        detail: Option<&[f32]>,
        output: &mut [f32],
    ) -> Result<(), &'static str> {
        if output.len() != self.expression_len {
            return Err("wrong output length");
        }
        if !frame.blendshapes.iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err("invalid tracking weights");
        }
        if !self.bounded {
            return Err("unsafe projection range");
        }
        if let Some(values) = detail {
            if values.len() != self.expression_len || !values.iter().all(|v| v.abs() <= f32::MAX / 2.0) {
                return Err("invalid detail vector");
            }
            output.copy_from_slice(values);
        } else {
            output.fill(0.0);
        }
        self.accumulate(frame, output);
        Ok(())
    }

    fn accumulate(&self, frame: &CanonicalFaceFrame, output: &mut [f32]) {
        for (row, weight) in frame.blendshapes.iter().enumerate() {
            if *weight == 0.0 {
                continue;
            }
            let start = row * self.expression_len;
            for (coefficient, matrix_value) in
                output.iter_mut().zip(&self.matrix[start..start + self.expression_len])
            {
                *coefficient += weight * matrix_value;
            }
        }
    }
}

/// Why a projection matrix was rejected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    /// GNM must have at least one expression coefficient.
    EmptyExpressionSpace,
    /// Matrix byte length does not equal `68 × expression_len × 4`.
    ByteLength {
        /// Required byte count.
        expected: usize,
        /// Byte count supplied by the caller.
        actual: usize,
    },
    /// Matrix length does not equal `68 × expression_len`.
    Length {
        /// Required element count.
        expected: usize,
        /// Element count supplied by the caller.
        actual: usize,
    },
    /// Matrix has NaN or infinite data.
    NonFinite {
        /// Index of the invalid value.
        index: usize,
    },
}

impl Display for ProjectionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyExpressionSpace => write!(formatter, "GNM expression space is empty"),
            Self::ByteLength { expected, actual } => {
                write!(formatter, "projection matrix needs {expected} bytes, got {actual}")
            }
            Self::Length { expected, actual } => {
                write!(formatter, "projection matrix needs {expected} values, got {actual}")
            }
            Self::NonFinite { index } => write!(formatter, "projection matrix[{index}] is not finite"),
        }
    }
}

impl Error for ProjectionError {}
