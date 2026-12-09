use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Result, anyhow};

use crate::{
    domain::PhotoLibrary,
    infrastructure::{
        exporter::{self, ExportSummary},
        nima::{InferenceBackend, NimaEngine},
        scanner,
        similarity::{SimilarityDetector, SimilaritySummary},
    },
};

#[derive(Clone)]
pub struct PhotoService {
    model_path: PathBuf,
    engine: Arc<Mutex<Option<NimaEngine>>>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ScoringSummary {
    pub scored: usize,
    pub failed: usize,
    pub backend: InferenceBackend,
}

impl PhotoService {
    pub fn new(model_path: PathBuf) -> Self {
        Self {
            model_path,
            engine: Arc::new(Mutex::new(None)),
        }
    }

    pub fn scan(&self, root: &Path) -> Result<PhotoLibrary> {
        scanner::scan_directory(root)
    }

    pub fn score_all(
        &self,
        library: &mut PhotoLibrary,
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<ScoringSummary> {
        let mut shared = self.engine.lock().map_err(|_| anyhow!("推理引擎不可用"))?;
        if shared.is_none() {
            *shared = Some(NimaEngine::load(&self.model_path)?);
        }
        let engine = shared.as_mut().ok_or_else(|| anyhow!("推理引擎未初始化"))?;
        let mut summary = ScoringSummary::default();
        let total = library.photos.len();
        on_progress(0, total);
        for (index, photo) in library.photos.iter_mut().enumerate() {
            match engine.score(&photo.jpeg) {
                Ok(score) => {
                    photo.score = Some(score);
                    summary.scored += 1;
                }
                // A failed rerun preserves the previous score and manual decision.
                Err(_) => summary.failed += 1,
            }
            on_progress(index + 1, total);
        }
        summary.backend = engine.backend();
        Ok(summary)
    }

    pub fn filter_similar(
        &self,
        library: &mut PhotoLibrary,
        max_distance: u32,
        on_progress: impl FnMut(usize, usize),
    ) -> SimilaritySummary {
        let result = SimilarityDetector::new(max_distance).filter(&library.photos, on_progress);
        library.apply_similarity_decisions(&result.decisions);
        result.summary
    }

    pub fn export_kept(&self, library: &PhotoLibrary, destination: &Path) -> Result<ExportSummary> {
        exporter::export_kept(library, destination)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{
        domain::{Decision, PhotoScore},
        infrastructure::nima::default_model_path,
    };

    #[test]
    fn keeps_the_highest_unrounded_score_and_exports_its_raw() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        write_pattern(&source.path().join("A.jpg"));
        fs::copy(source.path().join("A.jpg"), source.path().join("B.jpg")).unwrap();
        fs::write(source.path().join("A.NEF"), b"raw-a").unwrap();
        fs::write(source.path().join("B.NEF"), b"raw-b").unwrap();

        let service = PhotoService::new(default_model_path());
        let mut library = service.scan(source.path()).unwrap();
        library.photos[0].score = Some(PhotoScore {
            mean: 7.01,
            deviation: 1.0,
        });
        library.photos[1].score = Some(PhotoScore {
            mean: 7.04,
            deviation: 1.0,
        });

        let result = service.filter_similar(
            &mut library,
            crate::infrastructure::similarity::DEFAULT_DISTANCE,
            |_, _| {},
        );
        assert_eq!(
            result,
            SimilaritySummary {
                groups: 1,
                kept: 1,
                rejected: 1,
                skipped: 0
            }
        );
        assert_eq!(library.photos[0].decision, Decision::Reject);
        assert_eq!(library.photos[1].decision, Decision::Keep);
        let summary = service.export_kept(&library, destination.path()).unwrap();
        assert_eq!((summary.assets, summary.files), (1, 2));
        assert!(destination.path().join("B.jpg").exists());
        assert!(destination.path().join("B.NEF").exists());
        assert!(!destination.path().join("A.jpg").exists());
        assert!(source.path().join("A.jpg").exists());
        assert!(source.path().join("A.NEF").exists());
    }

    #[test]
    fn scoring_counts_failures_and_preserves_previous_scores_and_decisions() {
        let source = tempfile::tempdir().unwrap();
        write_pattern(&source.path().join("A.jpg"));
        fs::write(source.path().join("B.jpg"), b"broken jpeg").unwrap();
        let service = PhotoService::new(default_model_path());
        let mut library = service.scan(source.path()).unwrap();
        let previous = PhotoScore {
            mean: 7.04,
            deviation: 1.0,
        };
        library.photos[1].score = Some(previous);
        library.set_decision(1, Decision::Keep);

        let mut progress = Vec::new();
        let summary = service
            .score_all(&mut library, |done, total| progress.push((done, total)))
            .unwrap();

        assert_eq!(progress, [(0, 2), (1, 2), (2, 2)]);
        assert_eq!((summary.scored, summary.failed), (1, 1));
        assert!(library.photos[0].score.is_some());
        assert_eq!(library.photos[1].score, Some(previous));
        assert_eq!(library.photos[1].decision, Decision::Keep);
    }

    #[test]
    fn similarity_export_only_includes_detected_survivors_and_their_raw() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        for name in ["A.jpg", "B.jpg", "C.jpg"] {
            write_pattern(&source.path().join(name));
        }
        fs::write(source.path().join("A.NEF"), b"raw-a").unwrap();
        let service = PhotoService::new(default_model_path());
        let mut library = service.scan(source.path()).unwrap();
        for (photo, mean) in library.photos.iter_mut().take(2).zip([8.0, 7.0]) {
            photo.score = Some(PhotoScore {
                mean,
                deviation: 1.0,
            });
        }
        library.set_decision(2, Decision::Keep);
        let mut progress = Vec::new();
        service.filter_similar(
            &mut library,
            crate::infrastructure::similarity::DEFAULT_DISTANCE,
            |done, total| progress.push((done, total)),
        );
        assert_eq!(progress, [(0, 3), (1, 3), (2, 3), (3, 3)]);
        assert_eq!(library.counts().kept, 2);
        assert_eq!(library.counts().similarity_kept, 1);

        let mut results = library.clone();
        results
            .photos
            .retain(|photo| crate::domain::PhotoFilter::Similarity.matches(photo));
        let summary = service.export_kept(&results, destination.path()).unwrap();
        assert_eq!((summary.assets, summary.files), (1, 2));
        assert!(destination.path().join("A.jpg").exists());
        assert!(destination.path().join("A.NEF").exists());
        assert!(!destination.path().join("B.jpg").exists());
        assert!(!destination.path().join("C.jpg").exists());
    }

    fn write_pattern(path: &Path) {
        image::RgbImage::from_fn(256, 192, |x, y| {
            let value = if (x / 32 + y / 24) % 2 == 0 { 35 } else { 190 };
            image::Rgb([value, value, value])
        })
        .save(path)
        .unwrap();
    }
}
