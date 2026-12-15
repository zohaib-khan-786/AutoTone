//! The `*.atedit.json` sidecar (docs/02 §10).
//!
//! One edit document per image: the adjustments, the per-parameter auto state,
//! the last suggestion, the look and the crop. File names, sizes and a hash of
//! the first MiB identify the source so a sidecar is never applied to a
//! different image by accident.

use std::collections::BTreeMap;
use std::path::Path;

use at_types::{Adjustments, Crop, LookId, PARAM_ORDER, PIPELINE_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::IoError;

/// Schema version of the sidecar JSON.
pub const SIDECAR_SCHEMA: u32 = 1;

/// Editing mode of the session (docs/06 §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// One tap suggests everything.
    Auto,
    /// Suggestions loaded, user may override.
    Semi,
    /// No suggestions.
    Manual,
}

/// Per-parameter auto state (docs/02 §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParamState {
    /// Tracks the suggestion.
    Auto,
    /// The user changed it.
    Overridden,
    /// Frozen against re-suggest.
    Locked,
}

/// Source identity recorded in the sidecar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRef {
    /// File name only (no directory), as the user sees it.
    pub filename: String,
    /// File size in bytes.
    pub size: u64,
    /// SHA-256 of the first MiB, lowercase hex.
    pub sha256_head_1mb: String,
}

/// The last suggestion, kept for diagnosis and for "reset to auto".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestionSummary {
    /// `classical`, `ml` or `hybrid`.
    pub source: String,
    /// Model id when the source is ML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// Model version when the source is ML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    /// A partial parameter set; absent entries mean neutral.
    pub adjustments: serde_json::Value,
}

/// The look applied on top of the pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// Look id.
    pub id: LookId,
    /// Blend strength, `[0, 1]`.
    pub strength: f32,
}

/// The edit document stored next to the image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// Schema version; bumping it requires a migration function and fixtures.
    pub schema: u32,
    /// Engine pipeline version that produced the suggestion.
    pub pipeline_version: String,
    /// Source identity.
    pub source: SourceRef,
    /// Editing mode.
    pub mode: Mode,
    /// Auto strength, `[0, 1.5]`.
    pub auto_strength: f32,
    /// Current adjustments.
    pub adjustments: Adjustments,
    /// Per-parameter auto state, keyed by parameter name.
    pub param_state: BTreeMap<String, ParamState>,
    /// Last suggestion, when one was applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<SuggestionSummary>,
    /// Look and strength.
    pub look: Look,
    /// Crop rectangle.
    pub crop: Crop,
    /// Straighten angle in degrees, `±5`.
    pub rotate: f32,
    /// RFC 3339 timestamp of the last edit.
    pub updated_at: String,
}

impl Sidecar {
    /// Build a sidecar for a file with neutral edits.
    pub fn neutral(source: SourceRef, updated_at: impl Into<String>) -> Self {
        Self {
            schema: SIDECAR_SCHEMA,
            pipeline_version: PIPELINE_VERSION.to_owned(),
            source,
            mode: Mode::Semi,
            auto_strength: 1.0,
            adjustments: Adjustments::default(),
            param_state: BTreeMap::new(),
            suggestion: None,
            look: Look {
                id: LookId::Natural,
                strength: 1.0,
            },
            crop: Crop::None,
            rotate: 0.0,
            updated_at: updated_at.into(),
        }
    }

    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, IoError> {
        let sidecar: Sidecar =
            serde_json::from_str(text).map_err(|e| IoError::Sidecar(e.to_string()))?;
        sidecar.validate()?;
        Ok(sidecar)
    }

    /// Serialise with stable key order and two-space indentation.
    pub fn to_json(&self) -> Result<String, IoError> {
        let mut text =
            serde_json::to_string_pretty(self).map_err(|e| IoError::Sidecar(e.to_string()))?;
        text.push('\n');
        Ok(text)
    }

    /// Read from disk.
    pub fn read(path: &Path) -> Result<Self, IoError> {
        let text = std::fs::read_to_string(path).map_err(|e| IoError::Io(e.to_string()))?;
        Self::from_json(&text)
    }

    /// Write to disk atomically (temp file + rename).
    pub fn write(&self, path: &Path) -> Result<(), IoError> {
        let text = self.to_json()?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(|e| IoError::Io(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| IoError::Io(e.to_string()))
    }

    /// Check the schema, versions and ranges the docs require.
    pub fn validate(&self) -> Result<(), IoError> {
        if self.schema != SIDECAR_SCHEMA {
            return Err(IoError::Sidecar(format!(
                "unsupported schema {} (this build reads {SIDECAR_SCHEMA})",
                self.schema
            )));
        }
        if self.pipeline_version.is_empty() {
            return Err(IoError::Sidecar("empty pipeline_version".to_owned()));
        }
        if !(0.0..=1.5).contains(&self.auto_strength) {
            return Err(IoError::Sidecar(format!(
                "auto_strength {} outside [0, 1.5]",
                self.auto_strength
            )));
        }
        if !(-5.0..=5.0).contains(&self.rotate) {
            return Err(IoError::Sidecar(format!(
                "rotate {} outside ±5 degrees",
                self.rotate
            )));
        }
        for key in self.param_state.keys() {
            if !PARAM_ORDER.contains(&key.as_str()) {
                return Err(IoError::Sidecar(format!("unknown parameter `{key}`")));
            }
        }
        let mut clamped = self.adjustments.clone();
        clamped.clamp();
        if clamped != self.adjustments {
            return Err(IoError::Sidecar("adjustments out of range".to_owned()));
        }
        Ok(())
    }
}

/// Identify a source file: name, size and SHA-256 of the first MiB.
pub fn source_ref(path: &Path) -> Result<SourceRef, IoError> {
    let mut file = std::fs::File::open(path).map_err(|e| IoError::Io(e.to_string()))?;
    let size = file
        .metadata()
        .map_err(|e| IoError::Io(e.to_string()))?
        .len();
    let mut head = vec![0u8; 1024 * 1024];
    let read = std::io::Read::read(&mut file, &mut head).map_err(|e| IoError::Io(e.to_string()))?;
    head.truncate(read);
    let digest = Sha256::digest(&head);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| IoError::Io("source file name is not valid UTF-8".to_owned()))?
        .to_owned();
    Ok(SourceRef {
        filename,
        size,
        sha256_head_1mb: hex,
    })
}
