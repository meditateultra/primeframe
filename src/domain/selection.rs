use std::collections::HashSet;

use super::{Decision, PhotoDecision, PhotoLibrary};

#[derive(Debug, Clone, Copy)]
pub enum SelectionRule {
    MinimumScore(u8),
    TopPercent(u8),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SelectionSummary {
    pub kept: usize,
    pub rejected: usize,
}

struct ScoredPhoto {
    id: usize,
    percent: u8,
}

pub fn apply_selection(
    library: &mut PhotoLibrary,
    rule: SelectionRule,
) -> Option<SelectionSummary> {
    let mut scored = Vec::new();
    for photo in &library.photos {
        if let Some(score) = photo.score {
            scored.push(ScoredPhoto {
                id: photo.id,
                percent: score.percent(),
            });
        }
    }
    if scored.is_empty() {
        return None;
    }

    let keep_ids = picked_ids(scored, rule);
    let mut decisions = Vec::new();
    let mut summary = SelectionSummary::default();
    for photo in &library.photos {
        let decision = if photo.score.is_none() {
            Decision::Unrated
        } else if keep_ids.contains(&photo.id) {
            summary.kept += 1;
            Decision::Keep
        } else {
            summary.rejected += 1;
            Decision::Reject
        };
        decisions.push(PhotoDecision {
            id: photo.id,
            decision,
        });
    }
    library.apply_decisions(&decisions);
    Some(summary)
}

fn picked_ids(mut scored: Vec<ScoredPhoto>, rule: SelectionRule) -> HashSet<usize> {
    let mut kept = HashSet::new();
    match rule {
        SelectionRule::MinimumScore(minimum) => {
            for photo in scored {
                if photo.percent >= minimum {
                    kept.insert(photo.id);
                }
            }
        }
        SelectionRule::TopPercent(percent) => {
            scored.sort_by(|a, b| b.percent.cmp(&a.percent).then_with(|| a.id.cmp(&b.id)));
            let keep_count = (scored.len() * usize::from(percent)).div_ceil(100).max(1);
            for photo in scored.into_iter().take(keep_count) {
                kept.insert(photo.id);
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::domain::{PhotoAsset, PhotoScore};

    #[test]
    fn minimum_score_includes_the_boundary() {
        let kept = picked_ids(
            vec![
                ScoredPhoto { id: 1, percent: 69 },
                ScoredPhoto { id: 2, percent: 70 },
                ScoredPhoto { id: 3, percent: 88 },
            ],
            SelectionRule::MinimumScore(70),
        );
        assert_eq!(kept, HashSet::from([2, 3]));
    }

    #[test]
    fn top_percent_rounds_up_to_a_whole_photo() {
        let kept = picked_ids(
            vec![
                ScoredPhoto { id: 1, percent: 40 },
                ScoredPhoto { id: 2, percent: 90 },
                ScoredPhoto { id: 3, percent: 70 },
            ],
            SelectionRule::TopPercent(34),
        );
        assert_eq!(kept, HashSet::from([2, 3]));
    }

    #[test]
    fn top_percent_breaks_ties_by_id() {
        let kept = picked_ids(
            vec![
                ScoredPhoto { id: 8, percent: 70 },
                ScoredPhoto { id: 3, percent: 70 },
            ],
            SelectionRule::TopPercent(1),
        );
        assert_eq!(kept, HashSet::from([3]));
    }

    #[test]
    fn applying_a_rule_resets_unscored_photos_only_when_scores_exist() {
        let mut library = PhotoLibrary {
            root: PathBuf::new(),
            photos: vec![PhotoAsset {
                id: 4,
                stem: "A".into(),
                relative_dir: PathBuf::new(),
                jpeg: PathBuf::from("A.jpg"),
                raw_files: Vec::new(),
                dimensions: None,
                score: None,
                decision: Decision::Keep,
                similarity_decision: None,
            }],
        };
        assert_eq!(
            apply_selection(&mut library, SelectionRule::MinimumScore(70)),
            None
        );
        assert_eq!(library.photos[0].decision, Decision::Keep);

        let mut scored = library.photos[0].clone();
        scored.id = 9;
        scored.score = Some(PhotoScore {
            mean: 7.0,
            deviation: 1.0,
        });
        library.photos.push(scored);
        let summary = apply_selection(&mut library, SelectionRule::MinimumScore(70)).unwrap();
        assert_eq!(
            summary,
            SelectionSummary {
                kept: 1,
                rejected: 0
            }
        );
        assert_eq!(library.photos[0].decision, Decision::Unrated);
        assert_eq!(library.photos[1].decision, Decision::Keep);
    }
}
