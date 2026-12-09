use std::{cmp::Ordering, collections::HashMap, path::PathBuf};

use super::photo::{Decision, PhotoAsset, PhotoDecision};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoFilter {
    All,
    Keep,
    Reject,
    Unrated,
    Similarity,
}

impl PhotoFilter {
    pub fn matches(self, photo: &PhotoAsset) -> bool {
        match self {
            Self::All => true,
            Self::Keep => photo.decision == Decision::Keep,
            Self::Reject => photo.decision == Decision::Reject,
            Self::Unrated => photo.decision == Decision::Unrated,
            Self::Similarity => {
                photo.decision == Decision::Keep
                    && photo.similarity_decision == Some(Decision::Keep)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoSort {
    Score,
    Name,
}

#[derive(Debug, Clone)]
pub struct PhotoLibrary {
    pub root: PathBuf,
    pub photos: Vec<PhotoAsset>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LibraryCounts {
    pub total: usize,
    pub kept: usize,
    pub rejected: usize,
    pub unrated: usize,
    pub with_raw: usize,
    pub similarity_kept: usize,
}

impl PhotoLibrary {
    pub fn photo(&self, id: usize) -> Option<&PhotoAsset> {
        self.photos
            .get(id)
            .filter(|photo| photo.id == id)
            .or_else(|| self.photos.iter().find(|photo| photo.id == id))
    }

    pub fn counts(&self) -> LibraryCounts {
        let mut counts = LibraryCounts::default();
        for photo in &self.photos {
            counts.total += 1;
            if photo.has_raw() {
                counts.with_raw += 1;
            }
            if PhotoFilter::Similarity.matches(photo) {
                counts.similarity_kept += 1;
            }
            match photo.decision {
                Decision::Keep => counts.kept += 1,
                Decision::Reject => counts.rejected += 1,
                Decision::Unrated => counts.unrated += 1,
            }
        }
        counts
    }

    pub fn visible_photos(&self, filter: PhotoFilter, sort: PhotoSort) -> Vec<&PhotoAsset> {
        let mut photos = Vec::new();
        for photo in &self.photos {
            if filter.matches(photo) {
                photos.push(photo);
            }
        }
        match sort {
            PhotoSort::Score => photos.sort_by(|a, b| {
                let a_score = a.score.map(|score| score.mean);
                let b_score = b.score.map(|score| score.mean);
                b_score.partial_cmp(&a_score).unwrap_or(Ordering::Equal)
            }),
            PhotoSort::Name => photos.sort_by(|a, b| a.stem.cmp(&b.stem)),
        }
        photos
    }

    pub fn has_similarity_candidates(&self) -> bool {
        self.photos.iter().any(PhotoAsset::can_compare_similarity)
    }

    pub fn set_decision(&mut self, id: usize, decision: Decision) -> Option<&PhotoAsset> {
        let photo = self.photos.iter_mut().find(|photo| photo.id == id)?;
        photo.decision = decision;
        photo.similarity_decision = None;
        Some(photo)
    }

    pub fn apply_decisions(&mut self, decisions: &[PhotoDecision]) {
        let mut by_id = HashMap::new();
        for update in decisions {
            by_id.insert(update.id, update.decision);
        }
        for photo in &mut self.photos {
            if let Some(decision) = by_id.get(&photo.id) {
                photo.decision = *decision;
                photo.similarity_decision = None;
            }
        }
    }

    pub fn apply_similarity_decisions(&mut self, decisions: &[PhotoDecision]) {
        let by_id: HashMap<_, _> = decisions
            .iter()
            .map(|update| (update.id, update.decision))
            .collect();
        for photo in &mut self.photos {
            photo.similarity_decision = by_id.get(&photo.id).copied();
            if let Some(decision) = photo.similarity_decision {
                photo.decision = decision;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PhotoScore;

    fn library() -> PhotoLibrary {
        PhotoLibrary {
            root: PathBuf::from("photos"),
            photos: vec![
                PhotoAsset {
                    id: 7,
                    stem: "B".into(),
                    relative_dir: PathBuf::new(),
                    jpeg: PathBuf::from("B.jpg"),
                    raw_files: vec![PathBuf::from("B.NEF")],
                    dimensions: None,
                    score: Some(PhotoScore {
                        mean: 8.0,
                        deviation: 1.0,
                    }),
                    decision: Decision::Keep,
                    similarity_decision: None,
                },
                PhotoAsset {
                    id: 2,
                    stem: "A".into(),
                    relative_dir: PathBuf::new(),
                    jpeg: PathBuf::from("A.jpg"),
                    raw_files: Vec::new(),
                    dimensions: None,
                    score: None,
                    decision: Decision::Unrated,
                    similarity_decision: None,
                },
            ],
        }
    }

    #[test]
    fn updates_by_id_and_preserves_other_photos() {
        let mut library = library();
        library.photos.reverse();
        library.apply_decisions(&[
            PhotoDecision {
                id: 7,
                decision: Decision::Reject,
            },
            PhotoDecision {
                id: 99,
                decision: Decision::Keep,
            },
        ]);

        assert_eq!(library.photo(7).unwrap().decision, Decision::Reject);
        assert_eq!(library.photo(2).unwrap().decision, Decision::Unrated);
        assert_eq!(
            library.counts(),
            LibraryCounts {
                total: 2,
                rejected: 1,
                unrated: 1,
                with_raw: 1,
                kept: 0,
                similarity_kept: 0
            }
        );
    }

    #[test]
    fn filters_and_sorts_without_changing_library_order() {
        let library = library();
        let by_name = library.visible_photos(PhotoFilter::All, PhotoSort::Name);
        assert_eq!(by_name[0].id, 2);
        let by_score = library.visible_photos(PhotoFilter::All, PhotoSort::Score);
        assert_eq!(by_score[0].id, 7);
        let kept = library.visible_photos(PhotoFilter::Keep, PhotoSort::Name);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, 7);
        assert_eq!(library.photos[0].id, 7);
    }

    #[test]
    fn similarity_results_exclude_skipped_and_manually_changed_photos() {
        let mut library = library();
        library.set_decision(2, Decision::Keep);
        library.apply_similarity_decisions(&[PhotoDecision {
            id: 7,
            decision: Decision::Keep,
        }]);

        assert_eq!(library.counts().kept, 2);
        assert_eq!(library.counts().similarity_kept, 1);
        let detected = library.visible_photos(PhotoFilter::Similarity, PhotoSort::Name);
        assert_eq!(
            detected.iter().map(|photo| photo.id).collect::<Vec<_>>(),
            [7]
        );

        library.set_decision(7, Decision::Reject);
        assert_eq!(library.counts().similarity_kept, 0);
        assert!(
            library
                .visible_photos(PhotoFilter::Similarity, PhotoSort::Name)
                .is_empty()
        );
        assert_eq!(library.photo(7).unwrap().similarity_decision, None);

        library.apply_similarity_decisions(&[PhotoDecision {
            id: 2,
            decision: Decision::Keep,
        }]);
        assert_eq!(library.counts().similarity_kept, 1);
        library.apply_decisions(&[PhotoDecision {
            id: 2,
            decision: Decision::Keep,
        }]);
        assert_eq!(library.counts().similarity_kept, 0);
    }
}
