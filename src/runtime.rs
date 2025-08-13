//! Runtime module - Core Crux runtime implementation

use std::path::PathBuf;
use std::sync::Arc;

use crate::cog::CogRegistry;
use crate::error::Result;
use crate::mind::{MindRegistry, PluginType};
use crate::model_manager::ModelManager;
use crate::topology::TopologyRouter;
use crux_apis::{Context, EmbeddingStore, MemoryAccess, Mind, MindLoader};
use tokio::runtime::Handle;
use tokio::sync::Mutex;

/// Crux Runtime configuration
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub minds_path: PathBuf,
    pub cogs_path: PathBuf,
    pub models_path: PathBuf,
    pub memory_path: PathBuf,
    pub max_execution_time_ms: u64,
    pub max_memory_mb: u64,
    pub debug: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            minds_path: PathBuf::from("./minds"),
            cogs_path: PathBuf::from("./cogs"),
            models_path: PathBuf::from("./models"),
            memory_path: PathBuf::from("./memory"),
            max_execution_time_ms: 30000,
            max_memory_mb: 1024,
            debug: false,
        }
    }
}

/// Main Crux Runtime
#[derive(Debug)]
pub struct CruxRuntime {
    pub config: RuntimeConfig,
    pub mind_registry: MindRegistry,
    pub cog_registry: CogRegistry,
    pub model_manager: ModelManager,
    pub topology_router: TopologyRouter,
}

impl CruxRuntime {
    /// Create new runtime with default configuration
    pub fn new() -> Self {
        Self::with_config(RuntimeConfig::default())
    }

    /// Create new runtime with custom configuration
    pub fn with_config(config: RuntimeConfig) -> Self {
        Self {
            config,
            mind_registry: MindRegistry::new(),
            cog_registry: CogRegistry::new(),
            model_manager: ModelManager::new(),
            topology_router: TopologyRouter::new(),
        }
    }

    /// Initialize the runtime
    pub async fn initialize(&mut self) -> Result<()> {
        tracing::info!("Initializing Crux Runtime");

        // Load minds
        if self.config.minds_path.exists() {
            let count = self
                .mind_registry
                .load_from_directory(&self.config.minds_path)
                .await?;
            tracing::info!("Loaded {} minds", count);
        }

        // Load cogs
        if self.config.cogs_path.exists() {
            let count = self
                .cog_registry
                .load_from_directory(&self.config.cogs_path)
                .await?;
            tracing::info!("Loaded {} cogs", count);
        }

        tracing::info!("Crux Runtime initialized successfully");
        Ok(())
    }

    /// Validate the runtime state
    pub fn validate(&self) -> Result<Vec<String>> {
        let mut warnings = Vec::new();

        // Check mind-cog dependencies
        for mind in self.mind_registry.list() {
            for dep in &mind.manifest.cogs_dependencies {
                if self.cog_registry.get(&dep.name).is_none() {
                    warnings.push(format!(
                        "Mind '{}' requires cog '{}' v{} but it's not available",
                        mind.manifest.name, dep.name, dep.version
                    ));
                }
            }
        }

        // Check cog integrity
        for cog in self.cog_registry.list() {
            if !cog.verify_hash() {
                warnings.push(format!("Cog '{}' has hash mismatch", cog.manifest.name));
            }
        }

        Ok(warnings)
    }

    /// Execute a mind with proper Context integration
    pub async fn execute_mind(&self, mind_name: &str, input: &str) -> Result<String> {
        let mind = self
            .mind_registry
            .get(mind_name)
            .ok_or_else(|| crate::error::invalid_mind(format!("Mind '{}' not found", mind_name)))?;

        // Create proper Context for mind execution using core patterns
        let memory_access = Arc::new(Mutex::new(self.create_memory_backend()));
        let pipeline = Arc::new(Mutex::new(Vec::new()));
        let plugin_loader = Arc::new(Mutex::new(())); // Use empty tuple for PluginType
        let mind_loader = Arc::new(self.create_mind_loader());
        let runtime_handle = Handle::current();
        let embedding_store = Arc::new(Mutex::new(self.create_embedding_store()));

        let mut context = Context::<PluginType>::new(
            memory_access,
            pipeline,
            plugin_loader,
            mind_loader,
            runtime_handle,
            embedding_store,
        );

        // Set input using core Context pattern
        context
            .set_input_string(input.to_string())
            .map_err(|e| crate::error::config(e.to_string()))?;

        // Execute the mind
        let mut mind_instance = mind.clone();
        let result = mind_instance
            .run(&mut context)
            .await
            .map_err(|e| crate::error::execution(e.to_string()))?;

        // Extract output from MindOutput following core patterns
        match result {
            crux_apis::MindOutput::Text(text) => Ok(text),
            crux_apis::MindOutput::Structured(json) => Ok(json.to_string()),
            crux_apis::MindOutput::Action(action) => Ok(format!("Action: {:?}", action)),
            crux_apis::MindOutput::Done => Ok("Done".to_string()),
        }
    }

    /// Create a memory backend for Context
    fn create_memory_backend(&self) -> impl MemoryAccess + Send {
        // This will be properly implemented based on the runtime's memory backend
        // For now, return a simple implementation
        #[derive(Debug)]
        struct SimpleMemoryAccess;
        impl MemoryAccess for SimpleMemoryAccess {
            fn store(&mut self, _key: String, _value: String) -> anyhow::Result<()> {
                Ok(())
            }
            fn retrieve(&self, _key: &str) -> anyhow::Result<Option<String>> {
                Ok(None)
            }
            fn delete(&mut self, _key: &str) -> anyhow::Result<bool> {
                Ok(false)
            }
            fn list_keys(&self) -> anyhow::Result<Vec<String>> {
                Ok(Vec::new())
            }
            fn retrieve_all(&self) -> anyhow::Result<std::collections::HashMap<String, String>> {
                Ok(std::collections::HashMap::new())
            }
            fn entries(&self) -> anyhow::Result<Vec<(String, String)>> {
                Ok(Vec::new())
            }
            fn clear(&mut self) -> anyhow::Result<()> {
                Ok(())
            }
        }
        SimpleMemoryAccess
    }

    /// Create a mind loader for Context
    fn create_mind_loader(&self) -> impl MindLoader<PluginType> + Send + Sync {
        #[derive(Debug)]
        struct SimpleMindLoader {
            registry: MindRegistry,
        }
        impl SimpleMindLoader {
            fn new(registry: MindRegistry) -> Self {
                Self { registry }
            }
        }
        #[async_trait::async_trait]
        impl MindLoader<PluginType> for SimpleMindLoader {
            async fn load_mind(
                &self,
                mind_name: &str,
            ) -> crux_apis::MindResult<Arc<dyn Mind<PluginType>>> {
                match self.registry.get(mind_name) {
                    Some(mind) => Ok(Arc::new(mind.clone())),
                    None => Err(crux_apis::MindError::MindNotFound(mind_name.to_string())),
                }
            }
            async fn load_manifest_from_file(&self, _path: &str) -> Result<()> {
                Err(crux_apis::MindError::Configuration(
                    "Not implemented".to_string(),
                ))
            }
            fn get_available_minds(&self) -> Vec<String> {
                self.registry
                    .list()
                    .into_iter()
                    .map(|m| m.manifest.name.clone())
                    .collect()
            }
        }
        SimpleMindLoader::new(self.mind_registry.clone())
    }

    /// Create an embedding store for Context
    fn create_embedding_store(&self) -> impl EmbeddingStore + Send {
        #[derive(Debug)]
        struct SimpleEmbeddingStore;
        #[async_trait::async_trait]
        impl EmbeddingStore for SimpleEmbeddingStore {
            async fn store_embedding(
                &mut self,
                _key: String,
                _embedding: Vec<f32>,
            ) -> anyhow::Result<()> {
                Ok(())
            }
            async fn get_embedding(&self, _key: &str) -> anyhow::Result<Option<Vec<f32>>> {
                Ok(None)
            }
            async fn find_similar_embeddings(
                &self,
                _query_embedding: Vec<f32>,
                _top_k: usize,
            ) -> anyhow::Result<Vec<(String, f32)>> {
                Ok(Vec::new())
            }
        }
        SimpleEmbeddingStore
    }
}

impl Default for CruxRuntime {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cog::{CogManifest, CogType, ResourceRequirements};
    use crate::mind::{MindManifest, MindTool};
    use crate::topology::Topology;
    use std::collections::HashMap;
    use std::fs::{self, File};
    use tempfile::tempdir;

    fn create_test_mind_manifest(name: &str) -> MindManifest {
        MindManifest {
            name: name.to_string(),
            description: "Test Mind".to_string(),
            permission: vec![],
            tool: MindTool {
                name: "test-tool".to_string(),
                input: serde_json::json!({}),
                output: serde_json::json!({}),
            },
            topology: vec![Topology::Cylinder],
            cogs_dependencies: vec![],
            downstream_minds: vec![],
            version: "1.0.0".to_string(),
            dynamic_library: None,
            usage: None,
        }
    }

    fn create_test_cog_manifest(name: &str) -> CogManifest {
        CogManifest {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            description: "Test Cog".to_string(),
            cog_type: CogType::Binary,
            model_info: None,
            resource_requirements: ResourceRequirements {
                min_ram_gb: 1,
                recommended_ram_gb: 1,
                min_vram_gb: 0,
                recommended_vram_gb: 0,
                cpu_cores: 1,
            },
            entrypoints: [("main".to_string(), "main".to_string())].into(),
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            capabilities: vec![],
            topology_affinity: vec![],
            hash: None,
        }
    }

    #[tokio::test]
    async fn test_runtime_new() {
        let runtime = CruxRuntime::new();
        assert!(!runtime.config.debug);
    }

    #[tokio::test]
    async fn test_runtime_initialize() {
        let dir = tempdir().unwrap();
        let minds_path = dir.path().join("minds");
        let cogs_path = dir.path().join("cogs");
        fs::create_dir_all(&minds_path).unwrap();
        fs::create_dir_all(&cogs_path).unwrap();

        let mind_manifest = create_test_mind_manifest("test-mind");
        let mind_dir = minds_path.join("test-mind");
        fs::create_dir(&mind_dir).unwrap();
        let mind_manifest_path = mind_dir.join("test-mind.mind.json");
        let mind_file = File::create(mind_manifest_path).unwrap();
        serde_json::to_writer_pretty(mind_file, &mind_manifest).unwrap();

        let cog_manifest = create_test_cog_manifest("test-cog");
        let cog_dir = cogs_path.join("test-cog");
        fs::create_dir(&cog_dir).unwrap();
        let dummy_entrypoint_path = cog_dir.join("main");
        std::fs::File::create(dummy_entrypoint_path).unwrap();
        let cog_manifest_path = cog_dir.join("test-cog.cog.json");
        let cog_file = File::create(cog_manifest_path).unwrap();
        serde_json::to_writer_pretty(cog_file, &cog_manifest).unwrap();

        let config = RuntimeConfig {
            minds_path,
            cogs_path,
            ..Default::default()
        };

        let mut runtime = CruxRuntime::with_config(config);
        runtime.initialize().await.unwrap();

        assert!(runtime.mind_registry.get("test-mind").is_some());
        assert!(runtime.cog_registry.get("test-cog").is_some());
    }

    #[tokio::test]
    async fn test_runtime_validate() {
        let runtime = CruxRuntime::new();
        let warnings = runtime.validate().unwrap();
        assert!(warnings.is_empty());
    }
}
