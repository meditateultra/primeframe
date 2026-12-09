use std::{fs, path::Path};

use anyhow::{Context, Result, bail};

use crate::domain::{Decision, PhotoLibrary};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportSummary {
    pub assets: usize,
    pub files: usize,
}

pub fn export_kept(library: &PhotoLibrary, destination: &Path) -> Result<ExportSummary> {
    if library.counts().kept == 0 {
        bail!("尚未选择要保留的照片");
    }
    fs::create_dir_all(destination)
        .with_context(|| format!("无法创建导出目录 {}", destination.display()))?;

    let mut summary = ExportSummary::default();
    for photo in &library.photos {
        if photo.decision != Decision::Keep {
            continue;
        }
        let target_dir = destination.join(&photo.relative_dir);
        fs::create_dir_all(&target_dir)?;
        for source in photo.all_files() {
            let file_name = source.file_name().context("照片文件没有有效的文件名")?;
            fs::copy(source, target_dir.join(file_name))
                .with_context(|| format!("复制 {} 失败", source.display()))?;
            summary.files += 1;
        }
        summary.assets += 1;
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::scanner::scan_directory;

    #[test]
    fn exports_selected_jpeg_and_raw_together() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        let trip = source.path().join("trip");
        fs::create_dir(&trip).unwrap();
        write_jpeg(&trip.join("A001.jpg"));
        fs::write(trip.join("A001.dng"), b"raw").unwrap();
        write_jpeg(&trip.join("A002.jpg"));

        let mut library = scan_directory(source.path()).unwrap();
        library.set_decision(0, Decision::Keep);
        let summary = export_kept(&library, destination.path()).unwrap();

        assert_eq!(
            summary,
            ExportSummary {
                assets: 1,
                files: 2
            }
        );
        assert!(destination.path().join("trip/A001.jpg").exists());
        assert!(destination.path().join("trip/A001.dng").exists());
        assert!(!destination.path().join("trip/A002.jpg").exists());
        assert!(trip.join("A001.jpg").exists());
        assert!(trip.join("A001.dng").exists());
    }

    #[test]
    fn refuses_export_when_nothing_is_kept() {
        let library = PhotoLibrary {
            root: Default::default(),
            photos: Vec::new(),
        };
        let destination = tempfile::tempdir().unwrap();
        let target = destination.path().join("export");
        assert!(export_kept(&library, &target).is_err());
        assert!(!target.exists());
    }

    fn write_jpeg(path: &Path) {
        image::RgbImage::from_pixel(8, 6, image::Rgb([12, 34, 56]))
            .save(path)
            .unwrap();
    }
}
