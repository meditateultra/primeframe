use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use walkdir::WalkDir;

use crate::domain::{Decision, PhotoAsset, PhotoLibrary};

const JPEG_EXTENSIONS: &[&str] = &["jpg", "jpeg"];
const RAW_EXTENSIONS: &[&str] = &[
    "3fr", "arw", "cr2", "cr3", "dng", "erf", "fff", "iiq", "kdc", "mef", "mos", "mrw", "nef",
    "nrw", "orf", "pef", "raf", "raw", "rw2", "rwl", "sr2", "srf", "srw", "x3f",
];

#[derive(Default)]
struct FileGroup {
    jpeg: Option<PathBuf>,
    raw_files: Vec<PathBuf>,
}

impl FileGroup {
    fn add_jpeg(&mut self, path: PathBuf, extension: &str) {
        // Prefer .jpg over .jpeg when a camera generated both.
        let replace = match &self.jpeg {
            None => true,
            Some(current) => {
                let current_extension = current.extension().and_then(|value| value.to_str());
                match current_extension {
                    Some(value) => value.eq_ignore_ascii_case("jpeg") && extension == "jpg",
                    None => false,
                }
            }
        };
        if replace {
            self.jpeg = Some(path);
        }
    }

    fn into_photo(mut self, id: usize, relative_dir: PathBuf) -> Option<PhotoAsset> {
        let jpeg = self.jpeg?;
        let stem = jpeg.file_stem()?.to_string_lossy().into_owned();
        self.raw_files.sort();
        let dimensions = super::image_decode::jpeg_dimensions(&jpeg).ok();
        Some(PhotoAsset {
            id,
            stem,
            relative_dir,
            jpeg,
            raw_files: self.raw_files,
            dimensions,
            score: None,
            decision: Decision::Unrated,
            similarity_decision: None,
        })
    }
}

pub fn scan_directory(root: &Path) -> Result<PhotoLibrary> {
    let root = root
        .canonicalize()
        .with_context(|| format!("无法读取目录 {}", root.display()))?;
    let mut groups: BTreeMap<(PathBuf, String), FileGroup> = BTreeMap::new();

    for entry in WalkDir::new(&root).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let is_jpeg = JPEG_EXTENSIONS.contains(&extension.as_str());
        if !is_jpeg && !RAW_EXTENSIONS.contains(&extension.as_str()) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        let relative_dir = path
            .parent()
            .and_then(|parent| parent.strip_prefix(&root).ok())
            .unwrap_or_else(|| Path::new(""))
            .to_path_buf();
        let group = groups
            .entry((relative_dir, stem.to_ascii_lowercase()))
            .or_default();
        if is_jpeg {
            group.add_jpeg(path, &extension);
        } else {
            group.raw_files.push(path);
        }
    }

    let mut photos = Vec::new();
    for ((relative_dir, _), group) in groups {
        if let Some(photo) = group.into_photo(photos.len(), relative_dir) {
            photos.push(photo);
        }
    }
    Ok(PhotoLibrary { root, photos })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn pairs_jpeg_and_raw_by_directory_and_stem() {
        let temp = tempfile::tempdir().unwrap();
        let trip = temp.path().join("trip");
        fs::create_dir(&trip).unwrap();
        write_jpeg(&trip.join("DSC_0001.JPG"));
        fs::write(trip.join("DSC_0001.NEF"), b"raw").unwrap();
        write_jpeg(&trip.join("DSC_0002.jpeg"));
        fs::write(trip.join("DSC_0002.CR3"), b"raw").unwrap();
        fs::write(trip.join("orphan.RAF"), b"raw").unwrap();

        let library = scan_directory(temp.path()).unwrap();

        assert_eq!(library.photos.len(), 2);
        assert!(library.photos.iter().all(PhotoAsset::has_raw));
        assert_eq!(library.photos[0].relative_dir, PathBuf::from("trip"));
    }

    #[test]
    fn prefers_jpg_and_keeps_same_stems_in_different_directories_separate() {
        let source = tempfile::tempdir().unwrap();
        let subdir = source.path().join("trip");
        fs::create_dir(&subdir).unwrap();
        write_jpeg(&source.path().join("A.jpeg"));
        write_jpeg(&source.path().join("A.JPG"));
        fs::write(source.path().join("a.NEF"), b"raw").unwrap();
        write_jpeg(&subdir.join("A.jpg"));

        let library = scan_directory(source.path()).unwrap();

        assert_eq!(library.photos.len(), 2);
        assert_eq!(library.photos[0].jpeg.file_name().unwrap(), "A.JPG");
        assert!(library.photos[0].has_raw());
        assert!(!library.photos[1].has_raw());
        assert_eq!(library.photos[1].id, 1);
    }

    fn write_jpeg(path: &Path) {
        image::RgbImage::from_pixel(8, 6, image::Rgb([12, 34, 56]))
            .save(path)
            .unwrap();
    }
}
