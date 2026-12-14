//! The look (preset) selector.

use serde::{Deserialize, Serialize};

/// Which look the look stage applies (docs/03 §9, docs/06 §2).
///
/// Names are deliberately neutral and carry no vendor or style-guide branding
/// (CLAUDE.md §6 rule 2). `Identity` disables the stage entirely and is what
/// the look-fitting reference render uses (docs/03 §145).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LookId {
    /// Look stage is a no-op.
    Identity,
    /// Default: a natural rendering in the spirit of a good in-camera JPEG.
    #[default]
    Natural,
    /// Punchier colour and contrast.
    Vivid,
    /// Softer contrast and gentler colour.
    Soft,
    /// Monochrome.
    Mono,
}

impl LookId {
    /// All variants in a stable order, for UI pickers and tests.
    pub const ALL: [LookId; 5] = [
        LookId::Identity,
        LookId::Natural,
        LookId::Vivid,
        LookId::Soft,
        LookId::Mono,
    ];

    /// Stable identifier used in sidecars and the UI; matches the variant name.
    pub fn as_str(self) -> &'static str {
        match self {
            LookId::Identity => "Identity",
            LookId::Natural => "Natural",
            LookId::Vivid => "Vivid",
            LookId::Soft => "Soft",
            LookId::Mono => "Mono",
        }
    }
}
