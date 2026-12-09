use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Keep,
    Reject,
    #[default]
    Unrated,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhotoScore {
    /// NIMA expected rating, in the original 1..=10 range.
    pub mean: f32,
    /// Standard deviation of the NIMA rating distribution.
    pub deviation: f32,
}

impl PhotoScore {
    pub fn percent(self) -> u8 {
        (self.mean * 10.0).round().clamp(0.0, 100.0) as u8
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoAsset {
    pub id: usize,
    pub stem: String,
    pub relative_dir: PathBuf,
    pub jpeg: PathBuf,
    pub raw_files: Vec<PathBuf>,
    pub dimensions: Option<(u32, u32)>,
    pub score: Option<PhotoScore>,
    pub decision: Decision,
    #[serde(default)]
    pub similarity_decision: Option<Decision>,
}

impl PhotoAsset {
    pub fn file_count(&self) -> usize {
        1 + self.raw_files.len()
    }

    pub fn has_raw(&self) -> bool {
        !self.raw_files.is_empty()
    }

    pub fn all_files(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.jpeg).chain(self.raw_files.iter())
    }

    pub fn can_compare_similarity(&self) -> bool {
        if self.decision == Decision::Reject && self.similarity_decision != Some(Decision::Reject) {
            return false;
        }
        match self.score {
            Some(score) => score.mean.is_finite(),
            None => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PhotoDecision {
    pub id: usize,
    pub decision: Decision,
}
