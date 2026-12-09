use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::{Context, Result, anyhow, bail};
use image::imageops::FilterType;
use ort::{environment::Environment, session::Session, value::Tensor};

use super::image_decode::decode_scaled;
use crate::domain::PhotoScore;

pub const MODEL_RELATIVE_PATH: &str = "assets/models/nima_mobilenet.onnx";

// ONNX Runtime allows only one environment per process, including repeated scoring runs.
static NIMA_ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);

pub struct NimaEngine {
    session: Session,
    model_path: PathBuf,
    backend: InferenceBackend,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum InferenceBackend {
    #[default]
    Cpu,
    #[cfg(target_os = "macos")]
    CoreMl,
    #[cfg(target_os = "windows")]
    DirectMl,
}

impl InferenceBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            #[cfg(target_os = "macos")]
            Self::CoreMl => "CoreML · GPU 优先",
            #[cfg(target_os = "windows")]
            Self::DirectMl => "DirectML · GPU",
        }
    }
}

fn gpu_provider() -> Option<(ort::ep::ExecutionProviderDispatch, InferenceBackend)> {
    #[cfg(target_os = "macos")]
    {
        use ort::ep::{CoreML, coreml::ComputeUnits};
        let mut provider = CoreML::default()
            .with_compute_units(ComputeUnits::CPUAndGPU)
            .with_static_input_shapes(true);
        // Tests must not write the user's persistent model cache.
        if !cfg!(test)
            && let Ok(directory) = super::settings::data_directory()
        {
            let cache = directory.join(concat!("coreml-cache/", env!("CARGO_PKG_VERSION")));
            if std::fs::create_dir_all(&cache).is_ok() {
                provider = provider.with_model_cache_dir(cache.to_string_lossy());
            }
        }
        Some((
            provider.build().error_on_failure(),
            InferenceBackend::CoreMl,
        ))
    }
    #[cfg(target_os = "windows")]
    {
        use ort::ep::{
            DirectML,
            directml::{DeviceFilter, PerformancePreference},
        };
        Some((
            DirectML::default()
                .with_device_filter(DeviceFilter::Gpu)
                .with_performance_preference(PerformancePreference::HighPerformance)
                .build()
                .error_on_failure(),
            InferenceBackend::DirectMl,
        ))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    None
}

fn load_session(
    model_path: &Path,
    provider: Option<ort::ep::ExecutionProviderDispatch>,
) -> Result<Session> {
    let environment = shared_environment()?;
    let mut builder = Session::builder(&environment)?
        .with_intra_threads(
            std::thread::available_parallelism()
                .map(usize::from)
                .unwrap_or(2)
                .min(8),
        )
        .map_err(|error| anyhow!("{error}"))?;
    if let Some(provider) = provider {
        // DirectML requires sequential execution and disabled memory patterns.
        builder = builder
            .with_parallel_execution(false)
            .map_err(|error| anyhow!("{error}"))?
            .with_memory_pattern(false)
            .map_err(|error| anyhow!("{error}"))?
            .with_execution_providers([provider])
            .map_err(|error| anyhow!("{error}"))?;
    }
    builder
        .commit_from_file(model_path)
        .with_context(|| format!("无法加载 NIMA 模型 {}", model_path.display()))
}

impl NimaEngine {
    pub fn load(model_path: impl AsRef<Path>) -> Result<Self> {
        Self::load_with_preference(model_path.as_ref(), true)
    }

    fn load_with_preference(model_path: &Path, prefer_gpu: bool) -> Result<Self> {
        Self::load_with_provider(model_path, prefer_gpu.then(gpu_provider).flatten())
    }

    fn load_with_provider(
        model_path: &Path,
        provider: Option<(ort::ep::ExecutionProviderDispatch, InferenceBackend)>,
    ) -> Result<Self> {
        if !model_path.exists() {
            bail!(
                "未找到 NIMA 模型：{}。请先运行 scripts/prepare_model.sh",
                model_path.display()
            );
        }

        if let Some((provider, backend)) = provider
            && let Ok(session) = load_session(model_path, Some(provider))
        {
            let mut engine = Self {
                session,
                model_path: model_path.to_path_buf(),
                backend,
            };
            // Registration alone does not prove the device can run this model.
            if engine.infer(&vec![0.0; 224 * 224 * 3]).is_ok() {
                return Ok(engine);
            }
        }
        Ok(Self {
            session: load_session(model_path, None)?,
            model_path: model_path.to_path_buf(),
            backend: InferenceBackend::Cpu,
        })
    }

    pub fn backend(&self) -> InferenceBackend {
        self.backend
    }

    fn infer(&mut self, input: &[f32]) -> Result<PhotoScore> {
        let tensor = Tensor::from_array(([1_usize, 224, 224, 3], input.to_vec()))?;
        let outputs = self.session.run(ort::inputs![tensor])?;
        let (_, probabilities) = outputs[0].try_extract_tensor::<f32>()?;
        if probabilities.len() != 10
            || probabilities
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
        {
            bail!("NIMA 模型返回了无效的评分分布");
        }
        let sum = probabilities.iter().copied().sum::<f32>();
        if sum <= f32::EPSILON {
            bail!("NIMA 模型返回了空的评分分布");
        }
        let mean: f32 = probabilities
            .iter()
            .enumerate()
            .map(|(index, probability)| (index as f32 + 1.0) * probability / sum)
            .sum();
        let variance: f32 = probabilities
            .iter()
            .enumerate()
            .map(|(index, probability)| (index as f32 + 1.0 - mean).powi(2) * probability / sum)
            .sum();
        Ok(PhotoScore {
            mean,
            deviation: variance.sqrt(),
        })
    }

    pub fn score(&mut self, image_path: impl AsRef<Path>) -> Result<PhotoScore> {
        let image = decode_scaled(image_path.as_ref(), 448)?;
        let resized = image::imageops::resize(&image, 224, 224, FilterType::Triangle);

        // Keras MobileNet preprocess_input maps RGB bytes from [0, 255] to [-1, 1].
        // The exported model keeps the original NHWC input layout.
        let mut input = Vec::with_capacity(224 * 224 * 3);
        for pixel in resized.pixels() {
            for channel in pixel.0 {
                input.push(channel as f32 / 127.5 - 1.0);
            }
        }

        match self.infer(&input) {
            Ok(score) => Ok(score),
            Err(_) if self.backend != InferenceBackend::Cpu => {
                // Retry this very photo on CPU, and keep CPU for the remaining batch.
                self.session = load_session(&self.model_path, None)?;
                self.backend = InferenceBackend::Cpu;
                self.infer(&input)
            }
            Err(error) => Err(error),
        }
    }
}

fn shared_environment() -> Result<Environment> {
    let mut shared = NIMA_ENVIRONMENT
        .lock()
        .map_err(|_| anyhow!("NIMA 运行环境锁不可用"))?;
    match shared.as_ref() {
        Some(environment) => Ok(environment.clone()),
        None => {
            let environment = ort::init().with_name("primeframe-nima").build()?;
            *shared = Some(environment.clone());
            Ok(environment)
        }
    }
}

pub fn default_model_path() -> PathBuf {
    let packaged_model = match std::env::current_exe() {
        Ok(executable) => model_for_executable(&executable),
        Err(_) => None,
    };
    packaged_model
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(MODEL_RELATIVE_PATH))
}

fn model_for_executable(executable: &Path) -> Option<PathBuf> {
    let directory = executable.parent()?;
    let beside_executable = directory.join(MODEL_RELATIVE_PATH);
    if beside_executable.exists() {
        return Some(beside_executable);
    }
    #[cfg(target_os = "macos")]
    {
        let contents = directory.parent()?;
        let bundled_model = contents.join("Resources").join(MODEL_RELATIVE_PATH);
        if bundled_model.exists() {
            return Some(bundled_model);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_location_is_stable() {
        assert!(default_model_path().ends_with(MODEL_RELATIVE_PATH));
    }

    #[test]
    fn finds_a_model_beside_the_executable() {
        let temp = tempfile::tempdir().unwrap();
        let model = temp.path().join(MODEL_RELATIVE_PATH);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, b"model").unwrap();
        assert_eq!(
            model_for_executable(&temp.path().join("primeframe")),
            Some(model)
        );
        assert_eq!(
            model_for_executable(&temp.path().join("missing/primeframe")),
            None
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finds_a_model_in_mac_app_resources() {
        let temp = tempfile::tempdir().unwrap();
        let contents = temp.path().join("PrimeFrame.app/Contents");
        let model = contents.join("Resources").join(MODEL_RELATIVE_PATH);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, b"model").unwrap();
        let executable = contents.join("MacOS/primeframe");
        assert_eq!(model_for_executable(&executable), Some(model));
    }

    #[test]
    fn scores_an_image_after_reloading_the_model() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sample.jpg");
        let image = image::RgbImage::from_fn(320, 240, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, ((x + y) % 255) as u8])
        });
        image.save(&path).unwrap();

        let mut engine = NimaEngine::load(default_model_path()).unwrap();
        eprintln!("Automatic inference backend: {}", engine.backend().label());
        let score = engine.score(&path).unwrap();

        assert!((1.0..=10.0).contains(&score.mean));
        assert!(score.deviation.is_finite());

        drop(engine);
        let mut reloaded = NimaEngine::load(default_model_path()).unwrap();
        let second_score = reloaded.score(&path).unwrap();
        assert!((second_score.mean - score.mean).abs() < 0.001);
    }

    #[test]
    fn cpu_remains_available_and_matches_automatic_inference() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sample.jpg");
        image::RgbImage::from_fn(320, 240, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, ((x + y) % 255) as u8])
        })
        .save(&path)
        .unwrap();
        let mut cpu = NimaEngine::load_with_preference(&default_model_path(), false).unwrap();
        assert_eq!(cpu.backend(), InferenceBackend::Cpu);
        let cpu_score = cpu.score(&path).unwrap();
        let mut automatic = NimaEngine::load(default_model_path()).unwrap();
        let score = automatic.score(&path).unwrap();
        assert!((cpu_score.mean - score.mean).abs() < 0.03);
        assert!((cpu_score.deviation - score.deviation).abs() < 0.03);
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn unavailable_gpu_provider_falls_back_to_cpu() {
        #[cfg(target_os = "macos")]
        let provider = {
            use ort::ep::ArbitrarilyConfigurableExecutionProvider;
            (
                ort::ep::CoreML::default()
                    .with_arbitrary_config("MLComputeUnits", "INVALID")
                    .build()
                    .error_on_failure(),
                InferenceBackend::CoreMl,
            )
        };
        #[cfg(target_os = "windows")]
        let provider = (
            ort::ep::DirectML::default()
                .with_device_id(i32::MAX)
                .build()
                .error_on_failure(),
            InferenceBackend::DirectMl,
        );
        let mut engine =
            NimaEngine::load_with_provider(&default_model_path(), Some(provider)).unwrap();
        assert_eq!(engine.backend(), InferenceBackend::Cpu);
        let score = engine.infer(&vec![0.0; 224 * 224 * 3]).unwrap();
        assert!((1.0..=10.0).contains(&score.mean));
    }
}
