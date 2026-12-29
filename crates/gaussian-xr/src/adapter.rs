use std::error::Error;
use std::fmt::{Display, Formatter};

/// Number of blendshape parameters in `XR_ANDROID_face_tracking`.
pub const ANDROID_XR_BLENDSHAPE_COUNT: usize = 68;
/// Number of face confidence regions in `XR_ANDROID_face_tracking`.
pub const ANDROID_XR_CONFIDENCE_REGION_COUNT: usize = 3;

/// Face confidence regions in `XrFaceConfidenceRegionsANDROID` order.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(usize)]
pub enum FaceConfidenceRegion {
    /// Lower face.
    Lower = 0,
    /// Left upper face.
    LeftUpper = 1,
    /// Right upper face.
    RightUpper = 2,
}

/// Canonical platform-independent blendshape channels.
///
/// The order is deliberately the public `XrFaceParameterIndicesANDROID` order. Keeping the
/// canonical order explicit makes reordering mistakes testable when another platform adapter is
/// added.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(usize)]
pub enum CanonicalBlendshape {
    /// Left brow lowerer.
    BrowLowererL = 0,
    /// Right brow lowerer.
    BrowLowererR = 1,
    /// Left cheek puff.
    CheekPuffL = 2,
    /// Right cheek puff.
    CheekPuffR = 3,
    /// Left cheek raiser.
    CheekRaiserL = 4,
    /// Right cheek raiser.
    CheekRaiserR = 5,
    /// Left cheek suck.
    CheekSuckL = 6,
    /// Right cheek suck.
    CheekSuckR = 7,
    /// Bottom chin raiser.
    ChinRaiserB = 8,
    /// Top chin raiser.
    ChinRaiserT = 9,
    /// Left dimpler.
    DimplerL = 10,
    /// Right dimpler.
    DimplerR = 11,
    /// Left eye closed.
    EyesClosedL = 12,
    /// Right eye closed.
    EyesClosedR = 13,
    /// Left eye looks down.
    EyesLookDownL = 14,
    /// Right eye looks down.
    EyesLookDownR = 15,
    /// Left eye looks left.
    EyesLookLeftL = 16,
    /// Right eye looks left.
    EyesLookLeftR = 17,
    /// Left eye looks right.
    EyesLookRightL = 18,
    /// Right eye looks right.
    EyesLookRightR = 19,
    /// Left eye looks up.
    EyesLookUpL = 20,
    /// Right eye looks up.
    EyesLookUpR = 21,
    /// Left inner brow raiser.
    InnerBrowRaiserL = 22,
    /// Right inner brow raiser.
    InnerBrowRaiserR = 23,
    /// Jaw drop.
    JawDrop = 24,
    /// Jaw moves left.
    JawSidewaysLeft = 25,
    /// Jaw moves right.
    JawSidewaysRight = 26,
    /// Jaw thrust.
    JawThrust = 27,
    /// Left lid tightener.
    LidTightenerL = 28,
    /// Right lid tightener.
    LidTightenerR = 29,
    /// Left lip corner depressor.
    LipCornerDepressorL = 30,
    /// Right lip corner depressor.
    LipCornerDepressorR = 31,
    /// Left lip corner puller.
    LipCornerPullerL = 32,
    /// Right lip corner puller.
    LipCornerPullerR = 33,
    /// Left-bottom lip funneler.
    LipFunnelerLb = 34,
    /// Left-top lip funneler.
    LipFunnelerLt = 35,
    /// Right-bottom lip funneler.
    LipFunnelerRb = 36,
    /// Right-top lip funneler.
    LipFunnelerRt = 37,
    /// Left lip pressor.
    LipPressorL = 38,
    /// Right lip pressor.
    LipPressorR = 39,
    /// Left lip pucker.
    LipPuckerL = 40,
    /// Right lip pucker.
    LipPuckerR = 41,
    /// Left lip stretcher.
    LipStretcherL = 42,
    /// Right lip stretcher.
    LipStretcherR = 43,
    /// Left-bottom lip suck.
    LipSuckLb = 44,
    /// Left-top lip suck.
    LipSuckLt = 45,
    /// Right-bottom lip suck.
    LipSuckRb = 46,
    /// Right-top lip suck.
    LipSuckRt = 47,
    /// Left lip tightener.
    LipTightenerL = 48,
    /// Right lip tightener.
    LipTightenerR = 49,
    /// Lips move toward each other.
    LipsToward = 50,
    /// Left lower-lip depressor.
    LowerLipDepressorL = 51,
    /// Right lower-lip depressor.
    LowerLipDepressorR = 52,
    /// Mouth moves left.
    MouthLeft = 53,
    /// Mouth moves right.
    MouthRight = 54,
    /// Left nose wrinkler.
    NoseWrinklerL = 55,
    /// Right nose wrinkler.
    NoseWrinklerR = 56,
    /// Left outer brow raiser.
    OuterBrowRaiserL = 57,
    /// Right outer brow raiser.
    OuterBrowRaiserR = 58,
    /// Left upper-lid raiser.
    UpperLidRaiserL = 59,
    /// Right upper-lid raiser.
    UpperLidRaiserR = 60,
    /// Left upper-lip raiser.
    UpperLipRaiserL = 61,
    /// Right upper-lip raiser.
    UpperLipRaiserR = 62,
    /// Tongue out.
    TongueOut = 63,
    /// Tongue moves left.
    TongueLeft = 64,
    /// Tongue moves right.
    TongueRight = 65,
    /// Tongue moves up.
    TongueUp = 66,
    /// Tongue moves down.
    TongueDown = 67,
}

impl CanonicalBlendshape {
    /// Every canonical channel in canonical order.
    pub const ALL: [Self; ANDROID_XR_BLENDSHAPE_COUNT] = [
        Self::BrowLowererL,
        Self::BrowLowererR,
        Self::CheekPuffL,
        Self::CheekPuffR,
        Self::CheekRaiserL,
        Self::CheekRaiserR,
        Self::CheekSuckL,
        Self::CheekSuckR,
        Self::ChinRaiserB,
        Self::ChinRaiserT,
        Self::DimplerL,
        Self::DimplerR,
        Self::EyesClosedL,
        Self::EyesClosedR,
        Self::EyesLookDownL,
        Self::EyesLookDownR,
        Self::EyesLookLeftL,
        Self::EyesLookLeftR,
        Self::EyesLookRightL,
        Self::EyesLookRightR,
        Self::EyesLookUpL,
        Self::EyesLookUpR,
        Self::InnerBrowRaiserL,
        Self::InnerBrowRaiserR,
        Self::JawDrop,
        Self::JawSidewaysLeft,
        Self::JawSidewaysRight,
        Self::JawThrust,
        Self::LidTightenerL,
        Self::LidTightenerR,
        Self::LipCornerDepressorL,
        Self::LipCornerDepressorR,
        Self::LipCornerPullerL,
        Self::LipCornerPullerR,
        Self::LipFunnelerLb,
        Self::LipFunnelerLt,
        Self::LipFunnelerRb,
        Self::LipFunnelerRt,
        Self::LipPressorL,
        Self::LipPressorR,
        Self::LipPuckerL,
        Self::LipPuckerR,
        Self::LipStretcherL,
        Self::LipStretcherR,
        Self::LipSuckLb,
        Self::LipSuckLt,
        Self::LipSuckRb,
        Self::LipSuckRt,
        Self::LipTightenerL,
        Self::LipTightenerR,
        Self::LipsToward,
        Self::LowerLipDepressorL,
        Self::LowerLipDepressorR,
        Self::MouthLeft,
        Self::MouthRight,
        Self::NoseWrinklerL,
        Self::NoseWrinklerR,
        Self::OuterBrowRaiserL,
        Self::OuterBrowRaiserR,
        Self::UpperLidRaiserL,
        Self::UpperLidRaiserR,
        Self::UpperLipRaiserL,
        Self::UpperLipRaiserR,
        Self::TongueOut,
        Self::TongueLeft,
        Self::TongueRight,
        Self::TongueUp,
        Self::TongueDown,
    ];

    /// The `OpenXR` integer index for this channel.
    #[must_use]
    pub const fn openxr_index(self) -> usize {
        self as usize
    }
}

/// A canonical face-driving frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalFaceFrame {
    /// Normalized blendshape values in [`CanonicalBlendshape::ALL`] order.
    pub blendshapes: [f32; ANDROID_XR_BLENDSHAPE_COUNT],
    /// Normalized confidence in [`FaceConfidenceRegion`] order.
    pub region_confidence: [f32; ANDROID_XR_CONFIDENCE_REGION_COUNT],
}

impl CanonicalFaceFrame {
    /// The neutral face.
    #[must_use]
    pub const fn neutral() -> Self {
        Self {
            blendshapes: [0.0; ANDROID_XR_BLENDSHAPE_COUNT],
            region_confidence: [0.0; ANDROID_XR_CONFIDENCE_REGION_COUNT],
        }
    }

    /// Confidence for one face region.
    #[must_use]
    pub const fn confidence(&self, region: FaceConfidenceRegion) -> f32 {
        self.region_confidence[region as usize]
    }

    /// Linear interpolation toward `other`, where `amount` is clamped to `[0, 1]`.
    #[must_use]
    pub fn lerp(self, other: Self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let mut output = Self::neutral();
        for ((out, start), end) in output.blendshapes.iter_mut().zip(self.blendshapes).zip(other.blendshapes)
        {
            *out = start + (end - start) * amount;
        }
        for ((out, start), end) in
            output.region_confidence.iter_mut().zip(self.region_confidence).zip(other.region_confidence)
        {
            *out = start + (end - start) * amount;
        }
        output
    }
}

/// Why an Android XR frame was rejected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdapterError {
    /// A parameter array has the wrong length.
    Length {
        /// Which array was wrong.
        name: &'static str,
        /// Required length.
        expected: usize,
        /// Length supplied by the caller.
        actual: usize,
    },
    /// A value is NaN or infinite.
    NonFinite {
        /// Which array held the value.
        name: &'static str,
        /// Index of the invalid value.
        index: usize,
    },
    /// A value is outside the normalized `[0, 1]` range.
    OutOfRange {
        /// Which array held the value.
        name: &'static str,
        /// Index of the invalid value.
        index: usize,
    },
}

impl Display for AdapterError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Length { name, expected, actual } => {
                write!(formatter, "{name} needs {expected} values, got {actual}")
            }
            Self::NonFinite { name, index } => write!(formatter, "{name}[{index}] is not finite"),
            Self::OutOfRange { name, index } => write!(formatter, "{name}[{index}] is outside 0..=1"),
        }
    }
}

impl Error for AdapterError {}

pub(crate) fn validate(name: &'static str, values: &[f32], expected: usize) -> Result<(), AdapterError> {
    if values.len() != expected {
        return Err(AdapterError::Length { name, expected, actual: values.len() });
    }
    for (index, value) in values.iter().enumerate() {
        if !value.is_finite() {
            return Err(AdapterError::NonFinite { name, index });
        }
        if !(0.0..=1.0).contains(value) {
            return Err(AdapterError::OutOfRange { name, index });
        }
    }
    Ok(())
}

/// Maps the 68 public Android XR/OpenXR channels into the canonical driving schema.
///
/// # Errors
/// Returns an error when a length is wrong or a value is non-finite or outside `[0, 1]`.
pub fn adapt_android_xr(
    parameters: &[f32],
    region_confidences: &[f32],
) -> Result<CanonicalFaceFrame, AdapterError> {
    validate("parameters", parameters, ANDROID_XR_BLENDSHAPE_COUNT)?;
    validate("regionConfidences", region_confidences, ANDROID_XR_CONFIDENCE_REGION_COUNT)?;
    let mut frame = CanonicalFaceFrame::neutral();
    frame.blendshapes.copy_from_slice(parameters);
    frame.region_confidence.copy_from_slice(region_confidences);
    Ok(frame)
}
