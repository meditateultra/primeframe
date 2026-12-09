use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use async_lock::Semaphore;
use gpui::{
    App, AppContext, Entity, ImageCache, ImageCacheError, RenderImage, Resource, Task, WeakEntity,
    Window,
};

use crate::infrastructure::image_decode::decode_scaled;

struct CachedImage {
    result: Option<Result<Arc<RenderImage>, ImageCacheError>>,
    _task: Option<Task<()>>,
    last_used: u64,
}

pub(super) struct BoundedImageCache {
    images: HashMap<PathBuf, CachedImage>,
    weak: WeakEntity<Self>,
    max_edge: u32,
    capacity: usize,
    clock: u64,
}

impl BoundedImageCache {
    pub(super) fn new(max_edge: u32, capacity: usize, cx: &mut App) -> Entity<Self> {
        let cache = cx.new(|cx| Self {
            images: HashMap::new(),
            weak: cx.weak_entity(),
            max_edge,
            capacity: capacity.max(1),
            clock: 0,
        });
        cx.observe_release(&cache, |cache, cx| cache.clear(cx))
            .detach();
        cache
    }

    pub(super) fn clear(&mut self, cx: &mut App) {
        for (_, image) in self.images.drain() {
            if let Some(Ok(image)) = image.result {
                cx.drop_image(image, None);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.images.len()
    }
}

impl ImageCache for BoundedImageCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let Resource::Path(path) = resource else {
            return Some(Err(ImageCacheError::from(anyhow::anyhow!(
                "仅支持本地照片"
            ))));
        };
        let path = path.to_path_buf();
        self.clock += 1;
        if let Some(image) = self.images.get_mut(&path) {
            image.last_used = self.clock;
            return image.result.clone();
        }
        if self.images.len() >= self.capacity {
            let oldest = self
                .images
                .iter()
                .min_by_key(|(_, image)| image.last_used)
                .map(|(path, _)| path.clone());
            if let Some(oldest) = oldest
                && let Some(image) = self.images.remove(&oldest)
                && let Some(Ok(image)) = image.result
            {
                cx.drop_image(image, Some(window));
            }
        }

        // Bound active decodes across both thumbnail and large-preview caches.
        // Evicting a queued entry cancels its task before it allocates a raster.
        static DECODERS: OnceLock<Arc<Semaphore>> = OnceLock::new();
        let decoders = DECODERS.get_or_init(|| Arc::new(Semaphore::new(2))).clone();
        let weak = self.weak.clone();
        let max_edge = self.max_edge;
        let view = window.current_view();
        let source = path.clone();
        let loading_path = path.clone();
        let task = cx.spawn(async move |cx| {
            let permit = decoders.acquire_arc().await;
            let result = cx
                .background_executor()
                .spawn(async move {
                    // Keep the permit with the decoder even if a scrolling task is cancelled.
                    let _permit = permit;
                    let rgb = decode_scaled(&source, max_edge)?;
                    let mut bgra = image::DynamicImage::ImageRgb8(rgb).into_rgba8();
                    for pixel in bgra.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    Ok::<_, ImageCacheError>(Arc::new(RenderImage::new([image::Frame::new(bgra)])))
                })
                .await;
            weak.update(cx, |cache, cx| {
                if let Some(image) = cache.images.get_mut(&loading_path) {
                    image.result = Some(result);
                    image._task = None;
                }
                cx.defer(move |cx| cx.notify(view));
            })
            .ok();
        });
        self.images.insert(
            path,
            CachedImage {
                result: None,
                _task: Some(task),
                last_used: self.clock,
            },
        );
        None
    }
}
