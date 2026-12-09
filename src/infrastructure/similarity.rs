use std::collections::HashSet;

use bk_tree::{BKTree, Metric};
use image_hasher::{FilterType, HashAlg, Hasher, HasherConfig, ImageHash};

use crate::domain::{Decision, PhotoAsset, PhotoDecision};

type PerceptualHash = ImageHash<[u8; 8]>;

// Czkawka 12.0.2's "Medium" preset for an 8 × 8 perceptual hash.
pub const DEFAULT_DISTANCE: u32 = 5;
pub const MAX_DISTANCE: u32 = 64;

struct Hamming;

impl Metric<PerceptualHash> for Hamming {
    fn distance(&self, a: &PerceptualHash, b: &PerceptualHash) -> u32 {
        a.dist(b)
    }

    fn threshold_distance(
        &self,
        a: &PerceptualHash,
        b: &PerceptualHash,
        threshold: u32,
    ) -> Option<u32> {
        let distance = self.distance(a, b);
        if distance <= threshold {
            Some(distance)
        } else {
            None
        }
    }
}

#[derive(Default)]
pub struct SimilarityResult {
    pub decisions: Vec<PhotoDecision>,
    pub summary: SimilaritySummary,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SimilaritySummary {
    pub groups: usize,
    pub kept: usize,
    pub rejected: usize,
    pub skipped: usize,
}

struct RankedPhoto<'a> {
    photo: &'a PhotoAsset,
    score: f32,
}

pub struct SimilarityDetector {
    hasher: Hasher<[u8; 8]>,
    max_distance: u32,
}

impl SimilarityDetector {
    pub fn new(max_distance: u32) -> Self {
        let hasher = HasherConfig::with_bytes_type::<[u8; 8]>()
            .hash_size(8, 8)
            .hash_alg(HashAlg::Gradient)
            .resize_filter(FilterType::Lanczos3)
            .to_hasher();
        Self {
            hasher,
            max_distance: max_distance.min(MAX_DISTANCE),
        }
    }

    pub fn filter(
        &self,
        photos: &[PhotoAsset],
        mut on_progress: impl FnMut(usize, usize),
    ) -> SimilarityResult {
        let mut result = SimilarityResult::default();
        let mut ranked = Vec::new();
        let total = photos.len();
        let mut completed = 0;
        on_progress(completed, total);
        for photo in photos {
            if photo.decision == Decision::Reject
                && photo.similarity_decision != Some(Decision::Reject)
            {
                completed += 1;
                on_progress(completed, total);
                continue;
            }
            match photo.score {
                Some(score) if score.mean.is_finite() => {
                    ranked.push(RankedPhoto {
                        photo,
                        score: score.mean,
                    });
                }
                _ => {
                    result.summary.skipped += 1;
                    completed += 1;
                    on_progress(completed, total);
                }
            }
        }
        ranked.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.photo.jpeg.cmp(&b.photo.jpeg))
        });

        let mut representatives = BKTree::new(Hamming);
        let mut duplicate_groups = HashSet::new();
        for candidate in ranked {
            let photo = candidate.photo;
            let Some(hash) = self.hash_photo(photo) else {
                result.summary.skipped += 1;
                completed += 1;
                on_progress(completed, total);
                continue;
            };

            // Compare only against kept photos to avoid merging distant images through a chain.
            let nearest = representatives
                .find(&hash, self.max_distance)
                .min_by_key(|(distance, _)| *distance);
            let decision = match nearest {
                Some((_, representative)) => {
                    duplicate_groups.insert(representative.clone());
                    result.summary.rejected += 1;
                    Decision::Reject
                }
                None => {
                    representatives.add(hash);
                    result.summary.kept += 1;
                    Decision::Keep
                }
            };
            result.decisions.push(PhotoDecision {
                id: photo.id,
                decision,
            });
            completed += 1;
            on_progress(completed, total);
        }
        result.summary.groups = duplicate_groups.len();
        result
    }

    fn hash_photo(&self, photo: &PhotoAsset) -> Option<PerceptualHash> {
        let image = image::DynamicImage::ImageRgb8(
            super::image_decode::decode_scaled(&photo.jpeg, 256).ok()?,
        );
        let hash = self.hasher.hash_image(&image);
        // Czkawka also skips empty hashes: flat images cannot be compared reliably.
        let all_zero = hash.as_bytes().iter().all(|byte| *byte == 0);
        let all_one = hash.as_bytes().iter().all(|byte| *byte == 255);
        if all_zero || all_one {
            return None;
        }
        Some(hash)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;
    use crate::domain::PhotoScore;
    use crate::infrastructure::scanner::scan_directory;

    #[test]
    fn detects_a_resized_copy_and_preserves_a_different_photo() {
        let source = tempfile::tempdir().unwrap();
        write_pattern(&source.path().join("A.jpg"));
        let image = image::open(source.path().join("A.jpg")).unwrap();
        image
            .resize_exact(128, 96, image::imageops::FilterType::Triangle)
            .save(source.path().join("B.jpg"))
            .unwrap();
        let mut different = image.to_rgb8();
        image::imageops::invert(&mut different);
        different.save(source.path().join("C.jpg")).unwrap();
        let mut library = scan_directory(source.path()).unwrap();
        score(&mut library.photos[0], 8.0);
        score(&mut library.photos[1], 6.0);
        score(&mut library.photos[2], 7.0);

        let result = SimilarityDetector::new(DEFAULT_DISTANCE).filter(&library.photos, |_, _| {});
        assert_eq!(
            (
                result.summary.groups,
                result.summary.kept,
                result.summary.skipped
            ),
            (1, 2, 0)
        );
        library.apply_decisions(&result.decisions);
        assert_eq!(library.photos[0].decision, Decision::Keep);
        assert_eq!(library.photos[1].decision, Decision::Reject);
        assert_eq!(library.photos[2].decision, Decision::Keep);
    }

    #[test]
    fn preserves_unscored_failed_and_already_rejected_photos() {
        let source = tempfile::tempdir().unwrap();
        for name in ["A.jpg", "B.jpg", "C.jpg", "D.jpg"] {
            write_pattern(&source.path().join(name));
        }
        fs::write(source.path().join("E.jpg"), b"broken jpeg").unwrap();
        let mut library = scan_directory(source.path()).unwrap();
        score(&mut library.photos[0], 8.0);
        score(&mut library.photos[1], 6.0);
        library.photos[2].decision = Decision::Keep;
        score(&mut library.photos[3], 9.0);
        library.photos[3].decision = Decision::Reject;
        score(&mut library.photos[4], 9.0);

        let mut progress = Vec::new();
        let result = SimilarityDetector::new(DEFAULT_DISTANCE)
            .filter(&library.photos, |done, total| progress.push((done, total)));
        assert_eq!(progress, (0..=5).map(|done| (done, 5)).collect::<Vec<_>>());
        assert_eq!(
            (
                result.summary.groups,
                result.summary.kept,
                result.summary.skipped
            ),
            (1, 1, 2)
        );
        library.apply_decisions(&result.decisions);
        assert_eq!(library.photos[0].decision, Decision::Keep);
        assert_eq!(library.photos[1].decision, Decision::Reject);
        assert_eq!(library.photos[2].decision, Decision::Keep);
        assert_eq!(library.photos[3].decision, Decision::Reject);
        assert_eq!(library.photos[4].decision, Decision::Unrated);
    }

    #[test]
    fn skips_flat_images_and_non_finite_scores() {
        let source = tempfile::tempdir().unwrap();
        image::RgbImage::from_pixel(80, 60, image::Rgb([20, 20, 20]))
            .save(source.path().join("A.jpg"))
            .unwrap();
        write_pattern(&source.path().join("B.jpg"));
        let mut library = scan_directory(source.path()).unwrap();
        score(&mut library.photos[0], 8.0);
        score(&mut library.photos[1], f32::NAN);

        let detector = SimilarityDetector::new(DEFAULT_DISTANCE);
        let result = detector.filter(&library.photos, |_, _| {});
        assert!(result.decisions.is_empty());
        assert_eq!(result.summary.skipped, 2);
        let mut progress = Vec::new();
        assert!(
            detector
                .filter(&[], |done, total| progress.push((done, total)))
                .decisions
                .is_empty()
        );
        assert_eq!(progress, [(0, 0)]);
    }

    #[test]
    fn equal_scores_keep_the_first_path_regardless_of_input_order() {
        let source = tempfile::tempdir().unwrap();
        write_pattern(&source.path().join("A.jpg"));
        fs::copy(source.path().join("A.jpg"), source.path().join("B.jpg")).unwrap();
        let mut library = scan_directory(source.path()).unwrap();
        for photo in &mut library.photos {
            score(photo, 7.0);
        }
        library.photos.reverse();

        let result = SimilarityDetector::new(DEFAULT_DISTANCE).filter(&library.photos, |_, _| {});
        library.apply_decisions(&result.decisions);
        assert_eq!(library.photos[0].decision, Decision::Reject);
        assert_eq!(library.photos[1].decision, Decision::Keep);
    }

    #[test]
    fn hamming_search_includes_the_boundary_and_preserves_distant_images() {
        let hash = |value: u64| PerceptualHash::from_bytes(&value.to_le_bytes()).unwrap();
        let mut tree = BKTree::new(Hamming);
        tree.add(hash(0));

        assert_eq!(tree.find(&hash(0b1_1111), DEFAULT_DISTANCE).count(), 1);
        assert_eq!(tree.find(&hash(0b11_1111), DEFAULT_DISTANCE).count(), 0);
        tree.add(hash(0xffff));
        assert_eq!(tree.find(&hash(0xffff), DEFAULT_DISTANCE).count(), 1);
    }

    #[test]
    fn adjusting_distance_rechecks_automatic_rejects_but_preserves_manual_rejects() {
        let source = tempfile::tempdir().unwrap();
        write_pattern(&source.path().join("A.jpg"));
        let mut variant = image::open(source.path().join("A.jpg")).unwrap().to_rgb8();
        for (x, _, pixel) in variant.enumerate_pixels_mut() {
            if x < 128 {
                for channel in &mut pixel.0 {
                    *channel = 255 - *channel;
                }
            }
        }
        variant.save(source.path().join("B.jpg")).unwrap();
        let mut library = scan_directory(source.path()).unwrap();
        score(&mut library.photos[0], 8.0);
        score(&mut library.photos[1], 7.0);
        let detector = SimilarityDetector::new(DEFAULT_DISTANCE);
        let distance = detector
            .hash_photo(&library.photos[0])
            .unwrap()
            .dist(&detector.hash_photo(&library.photos[1]).unwrap());
        assert!(distance > 0 && distance < MAX_DISTANCE);
        let service = crate::application::PhotoService::new("unused-model.onnx".into());

        let strict = service.filter_similar(&mut library, distance - 1, |_, _| {});
        assert_eq!((strict.kept, strict.rejected), (2, 0));
        let loose = service.filter_similar(&mut library, distance, |_, _| {});
        assert_eq!((loose.kept, loose.rejected), (1, 1));
        assert_eq!(library.photos[1].decision, Decision::Reject);
        assert_eq!(
            library.photos[1].similarity_decision,
            Some(Decision::Reject)
        );

        let strict_again = service.filter_similar(&mut library, distance - 1, |_, _| {});
        assert_eq!((strict_again.kept, strict_again.rejected), (2, 0));
        assert_eq!(library.photos[1].decision, Decision::Keep);

        library.set_decision(1, Decision::Reject);
        let manual = service.filter_similar(&mut library, u32::MAX, |_, _| {});
        assert_eq!((manual.kept, manual.rejected), (1, 0));
        assert_eq!(library.photos[1].decision, Decision::Reject);
        assert_eq!(library.photos[1].similarity_decision, None);
    }

    fn write_pattern(path: &Path) {
        image::RgbImage::from_fn(256, 192, |x, y| {
            let value = if (x / 32 + y / 24) % 2 == 0 { 35 } else { 190 };
            image::Rgb([value, value, value])
        })
        .save(path)
        .unwrap();
    }

    fn score(photo: &mut PhotoAsset, mean: f32) {
        photo.score = Some(PhotoScore {
            mean,
            deviation: 1.0,
        });
    }
}
