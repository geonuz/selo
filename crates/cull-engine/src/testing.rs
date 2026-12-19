use crate::{Engine, EngineConfig, EventSink};
use std::path::Path;
use std::sync::Arc;

pub(crate) fn test_engine(dir: &Path, events: Arc<dyn EventSink>) -> Arc<Engine> {
    Engine::open(EngineConfig {
        data_dir: dir.join("data"),
        cache_dir: dir.join("cache"),
        models_dir: dir.join("no-models"),
        pack_dir: None,
        url_mapper: Arc::new(|p: &Path| p.display().to_string()),
        events,
    })
    .unwrap()
}
