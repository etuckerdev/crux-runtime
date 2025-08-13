//! Model Manager - Handles loading and management of LLM models

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::cog::{Cog, CogType};
use crate::error::{CruxError, Result};

/// Handle to a loaded model
#[derive(Debug, Clone)]
pub struct ModelHandle {
    pub id: Uuid,
    pub cog_name: String,
    pub model_path: String,
    pub loaded_at: chrono::DateTime<chrono::Utc>,
}

/// Model Manager for loading and caching models
#[derive(Debug)]
pub struct ModelManager {
    loaded_models: Arc<RwLock<HashMap<String, ModelHandle>>>,
}

impl ModelManager {
    pub fn new() -> Self {
        Self {
            loaded_models: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Load a model from a cog
    pub async fn load_model(&self, cog: &Cog) -> Result<ModelHandle> {
        if cog.manifest.cog_type != CogType::LlmModel {
            return Err(CruxError::Unexpected("Cog is not an LLM model".to_string()));
        }

        let model_path = cog
            .get_model_path()
            .ok_or_else(|| CruxError::Unexpected("No model path found in cog".to_string()))?;

        if !model_path.exists() {
            return Err(CruxError::Unexpected(format!(
                "Model file not found: {}",
                model_path.display()
            )));
        }

        let handle = ModelHandle {
            id: Uuid::new_v4(),
            cog_name: cog.manifest.name.clone(),
            model_path: model_path.to_string_lossy().to_string(),
            loaded_at: chrono::Utc::now(),
        };

        // Cache the loaded model
        let mut loaded = self.loaded_models.write().await;
        loaded.insert(cog.manifest.name.clone(), handle.clone());

        tracing::info!(
            "Loaded model {} from {}",
            cog.manifest.name,
            model_path.display()
        );
        Ok(handle)
    }

    /// Get a loaded model handle
    pub async fn get_model(&self, cog_name: &str) -> Option<ModelHandle> {
        let loaded = self.loaded_models.read().await;
        loaded.get(cog_name).cloned()
    }

    /// Unload a model
    pub async fn unload_model(&self, cog_name: &str) -> Result<()> {
        let mut loaded = self.loaded_models.write().await;
        if loaded.remove(cog_name).is_some() {
            tracing::info!("Unloaded model {}", cog_name);
            Ok(())
        } else {
            Err(CruxError::Unexpected(format!(
                "Model {} not loaded",
                cog_name
            )))
        }
    }

    /// List all loaded models
    pub async fn list_loaded(&self) -> Vec<ModelHandle> {
        let loaded = self.loaded_models.read().await;
        loaded.values().cloned().collect()
    }
}

impl Default for ModelManager {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cog::{Cog, CogManifest, CogType, ModelInfo, ResourceRequirements};
    use std::collections::HashMap;
    use std::fs::File;
    use tempfile::tempdir;
    use uuid::Uuid;

    fn create_test_llm_cog_manifest(name: &str, model_filename: &str) -> CogManifest {
        CogManifest {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            description: "Test LLM Cog".to_string(),
            cog_type: CogType::LlmModel,
            model_info: Some(ModelInfo {
                format: "gguf".to_string(),
                quantization: "Q8_0".to_string(),
                context_length: 2048,
                parameter_count: "7B".to_string(),
                model_family: "test".to_string(),
                instruction_format: "chatml".to_string(),
                specialization: vec![],
            }),
            resource_requirements: ResourceRequirements {
                min_ram_gb: 1,
                recommended_ram_gb: 2,
                min_vram_gb: 0,
                recommended_vram_gb: 0,
                cpu_cores: 1,
            },
            entrypoints: [("model_path".to_string(), model_filename.to_string())].into(),
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            capabilities: vec!["text_generation".to_string()],
            topology_affinity: vec![],
            hash: None,
        }
    }

    #[tokio::test]
    async fn test_model_manager_new() {
        let manager = ModelManager::new();
        assert!(manager.list_loaded().await.is_empty());
    }

    #[tokio::test]
    async fn test_load_and_get_model() {
        let manager = ModelManager::new();
        let dir = tempdir().unwrap();
        let model_path = dir.path().join("model.gguf");
        File::create(&model_path).unwrap();

        let manifest = create_test_llm_cog_manifest("test-llm", "model.gguf");
        let manifest_path = dir.path().join("test-llm.cog.json");
        let manifest_file = File::create(&manifest_path).unwrap();
        serde_json::to_writer_pretty(manifest_file, &manifest).unwrap();

        let cog = Cog {
            manifest,
            path: manifest_path,
            loaded_at: chrono::Utc::now(),
            id: Uuid::new_v4(),
            computed_hash: "".to_string(),
        };

        let handle = manager.load_model(&cog).await.unwrap();
        assert_eq!(handle.cog_name, "test-llm");
        assert_eq!(handle.model_path, model_path.to_str().unwrap());

        let retrieved_handle = manager.get_model("test-llm").await.unwrap();
        assert_eq!(handle.id, retrieved_handle.id);

        assert_eq!(manager.list_loaded().await.len(), 1);
    }

    #[tokio::test]
    async fn test_load_model_not_llm_cog() {
        let manager = ModelManager::new();
        let dir = tempdir().unwrap();
        let mut manifest = create_test_llm_cog_manifest("test-binary", "binary");
        manifest.cog_type = CogType::Binary;

        let cog = Cog {
            manifest,
            path: dir.path().join("test-binary.cog.json"),
            loaded_at: chrono::Utc::now(),
            id: Uuid::new_v4(),
            computed_hash: "".to_string(),
        };

        let result = manager.load_model(&cog).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_unload_model() {
        let manager = ModelManager::new();
        let dir = tempdir().unwrap();
        let model_path = dir.path().join("model.gguf");
        File::create(&model_path).unwrap();

        let manifest = create_test_llm_cog_manifest("test-llm", "model.gguf");
        let manifest_path = dir.path().join("test-llm.cog.json");
        let manifest_file = File::create(&manifest_path).unwrap();
        serde_json::to_writer_pretty(manifest_file, &manifest).unwrap();

        let cog = Cog {
            manifest,
            path: manifest_path,
            loaded_at: chrono::Utc::now(),
            id: Uuid::new_v4(),
            computed_hash: "".to_string(),
        };

        manager.load_model(&cog).await.unwrap();
        assert!(manager.get_model("test-llm").await.is_some());

        manager.unload_model("test-llm").await.unwrap();
        assert!(manager.get_model("test-llm").await.is_none());
        assert!(manager.list_loaded().await.is_empty());
    }
}
