//! Cog module - Handles .cog artifact loading, validation, and resource management

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::error::cog_resolution;
use crate::error::schema_validation;
use crate::error::{CruxError, Result};
use crate::topology::Topology;

/// A loaded Cog with its manifest and metadata
#[derive(Debug, Clone)]
pub struct Cog {
    pub manifest: CogManifest,
    pub path: PathBuf,
    pub loaded_at: DateTime<Utc>,
    pub id: Uuid,
    pub computed_hash: String,
}

/// Cog manifest structure (.cog.json)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CogManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(rename = "type")]
    pub cog_type: CogType,
    #[serde(default)]
    pub model_info: Option<ModelInfo>,
    pub resource_requirements: ResourceRequirements,
    pub entrypoints: HashMap<String, String>,
    pub inputs: HashMap<String, InputSpec>,
    pub outputs: HashMap<String, String>,
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub topology_affinity: Vec<Topology>,
    #[serde(default)]
    pub hash: Option<String>,
}

/// Type of cog artifact
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CogType {
    LlmModel,
    Binary,
    Library,
    Dataset,
    Config,
}

/// Model-specific information (for LLM cogs)
#[derive(Debug, Clone, Serialize, Deserialize, Hash, Eq, PartialEq)]
pub struct ModelInfo {
    pub format: String, // e.g., "gguf", "safetensors"
    pub quantization: String,
    pub context_length: u32,
    pub parameter_count: String,
    pub model_family: String,
    pub instruction_format: String,
    #[serde(default)]
    pub specialization: Vec<String>,
}

/// Resource requirements for running the cog
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceRequirements {
    pub min_ram_gb: u32,
    pub recommended_ram_gb: u32,
    pub min_vram_gb: u32,
    pub recommended_vram_gb: u32,
    pub cpu_cores: u32,
}

/// Input specification
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InputSpec {
    Simple(String),
    Complex {
        #[serde(rename = "type")]
        input_type: String,
        #[serde(default)]
        default: Option<serde_json::Value>,
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        description: Option<String>,
    },
}

impl Cog {
    /// Load a cog from a manifest file
    pub async fn load_from_file<P: AsRef<Path>>(manifest_path: P) -> Result<Self> {
        let path = manifest_path.as_ref().to_path_buf();
        let content = tokio::fs::read_to_string(&path).await.map_err(|e| {
            cog_resolution(format!(
                "Failed to read cog manifest {}: {}",
                path.display(),
                e
            ))
        })?;

        let manifest: CogManifest = serde_json::from_str(&content)
            .map_err(|e| cog_resolution(format!("Failed to parse cog manifest JSON: {}", e)))?;

        // Validate the manifest
        Self::validate_manifest(&manifest)?;

        // Compute actual hash of referenced artifacts
        let computed_hash = Self::compute_artifact_hash(&manifest, &path).await?;

        Ok(Cog {
            manifest,
            path,
            loaded_at: Utc::now(),
            id: Uuid::new_v4(),
            computed_hash,
        })
    }

    /// Load a cog from a directory (looks for {name}.cog.json)
    pub async fn load_from_directory<P: AsRef<Path>>(dir_path: P) -> Result<Self> {
        let dir = dir_path.as_ref();
        let mut entries = tokio::fs::read_dir(dir).await.map_err(|e| {
            cog_resolution(format!(
                "Failed to read cog directory {}: {}",
                dir.display(),
                e
            ))
        })?;

        let mut manifest_file = None;
        while let Some(entry) = entries.next_entry().await.map_err(|e| {
            CruxError::CogResolution(format!("Failed to read directory entry: {}", e))
        })? {
            if entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext == "json")
                .unwrap_or(false)
                && entry
                    .path()
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(|stem| stem.ends_with(".cog"))
                    .unwrap_or(false)
            {
                manifest_file = Some(entry.path());
                break;
            }
        }

        let manifest_path = manifest_file.ok_or_else(|| {
            CruxError::CogResolution(format!("No .cog.json file found in {}", dir.display()))
        })?;

        Self::load_from_file(manifest_path).await
    }

    /// Validate a cog manifest
    fn validate_manifest(manifest: &CogManifest) -> Result<()> {
        if manifest.name.is_empty() {
            return Err(CruxError::SchemaValidation(
                "Cog name cannot be empty".to_string(),
            ));
        }

        if manifest.version.is_empty() {
            return Err(CruxError::SchemaValidation(
                "Cog version cannot be empty".to_string(),
            ));
        }

        if manifest.entrypoints.is_empty() {
            return Err(CruxError::SchemaValidation(
                "Cog must have at least one entrypoint".to_string(),
            ));
        }

        // Validate resource requirements are reasonable
        if manifest.resource_requirements.min_ram_gb
            > manifest.resource_requirements.recommended_ram_gb
        {
            return Err(CruxError::SchemaValidation(
                "Minimum RAM cannot exceed recommended RAM".to_string(),
            ));
        }

        if manifest.resource_requirements.min_vram_gb
            > manifest.resource_requirements.recommended_vram_gb
        {
            return Err(CruxError::SchemaValidation(
                "Minimum VRAM cannot exceed recommended VRAM".to_string(),
            ));
        }

        // Type-specific validation
        if manifest.cog_type == CogType::LlmModel && manifest.model_info.is_none() {
            return Err(schema_validation("LLM model cogs must include model_info"));
        }

        Ok(())
    }

    /// Compute hash of referenced artifacts
    async fn compute_artifact_hash(manifest: &CogManifest, manifest_path: &Path) -> Result<String> {
        let mut hasher = Sha256::new();

        // Hash the manifest itself
        let manifest_content = serde_json::to_string(manifest).map_err(|e| {
            CruxError::CogResolution(format!("Failed to serialize manifest for hashing: {}", e))
        })?;
        hasher.update(manifest_content.as_bytes());

        // Hash referenced files
        let base_dir = manifest_path.parent().unwrap_or(Path::new("."));

        for (key, path_str) in &manifest.entrypoints {
            let file_path = if Path::new(path_str).is_absolute() {
                PathBuf::from(path_str)
            } else {
                base_dir.join(path_str)
            };

            if file_path.exists() {
                match tokio::fs::read(&file_path).await {
                    Ok(content) => {
                        hasher.update(format!("{}:", key).as_bytes());
                        hasher.update(&content);
                    }
                    Err(e) => {
                        tracing::warn!(
                            "Failed to read entrypoint file {} for hashing: {}",
                            file_path.display(),
                            e
                        );
                        // For model files that might be large, just hash metadata
                        if let Ok(metadata) = tokio::fs::metadata(&file_path).await {
                            hasher.update(
                                format!(
                                    "{}:{}:{}",
                                    key,
                                    metadata.len(),
                                    metadata
                                        .modified()
                                        .unwrap_or(std::time::UNIX_EPOCH)
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_secs()
                                )
                                .as_bytes(),
                            );
                        }
                    }
                }
            }
        }

        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Check if the computed hash matches the declared hash
    pub fn verify_hash(&self) -> bool {
        match &self.manifest.hash {
            Some(hash) => self.computed_hash.starts_with(&hash.replace("sha256:", "")),
            None => true, // If no hash is specified, consider it valid
        }
    }

    /// Check if this cog is compatible with a specific topology
    pub fn supports_topology(&self, topology: &Topology) -> bool {
        self.manifest.topology_affinity.is_empty()
            || self.manifest.topology_affinity.contains(topology)
    }

    /// Get the primary entrypoint path (resolved relative to cog directory)
    pub fn get_entrypoint(&self, name: &str) -> Option<PathBuf> {
        self.manifest.entrypoints.get(name).map(|path_str| {
            let path = Path::new(path_str);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                self.path.parent().unwrap_or(Path::new(".")).join(path)
            }
        })
    }

    /// Get the model path for LLM cogs
    pub fn get_model_path(&self) -> Option<PathBuf> {
        if self.manifest.cog_type == CogType::LlmModel {
            self.get_entrypoint("model_path")
        } else {
            None
        }
    }

    /// Check if current system meets resource requirements
    pub fn check_resource_compatibility(
        &self,
        available_ram_gb: u32,
        available_vram_gb: u32,
        cpu_cores: u32,
    ) -> bool {
        available_ram_gb >= self.manifest.resource_requirements.min_ram_gb
            && available_vram_gb >= self.manifest.resource_requirements.min_vram_gb
            && cpu_cores >= self.manifest.resource_requirements.cpu_cores
    }

    /// Get specialization capabilities
    pub fn get_capabilities(&self) -> &[String] {
        &self.manifest.capabilities
    }

    /// Check if cog has a specific capability
    pub fn has_capability(&self, capability: &str) -> bool {
        self.manifest.capabilities.contains(&capability.to_string())
    }
}

/// Registry for managing loaded cogs
#[derive(Debug, Default)]
pub struct CogRegistry {
    cogs: HashMap<String, Cog>,
    by_type: HashMap<CogType, Vec<String>>,
    by_capability: HashMap<String, Vec<String>>,
}

impl CogRegistry {
    pub fn new() -> Self {
        Self {
            cogs: HashMap::new(),
            by_type: HashMap::new(),
            by_capability: HashMap::new(),
        }
    }

    /// Register a cog
    pub fn register(&mut self, cog: Cog) {
        let name = cog.manifest.name.clone();
        let cog_type = cog.manifest.cog_type.clone();
        let capabilities = cog.manifest.capabilities.clone();

        // Register by name
        self.cogs.insert(name.clone(), cog);

        // Register by type
        self.by_type.entry(cog_type).or_default().push(name.clone());

        // Register by capabilities
        for capability in capabilities {
            self.by_capability
                .entry(capability)
                .or_default()
                .push(name.clone());
        }
    }

    /// Get a cog by name
    pub fn get(&self, name: &str) -> Option<&Cog> {
        self.cogs.get(name)
    }

    /// Get cogs by type
    pub fn get_by_type(&self, cog_type: &CogType) -> Vec<&Cog> {
        self.by_type
            .get(cog_type)
            .map(|names| {
                names
                    .iter()
                    .filter_map(|name| self.cogs.get(name))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Get cogs by capability
    pub fn get_by_capability(&self, capability: &str) -> Vec<&Cog> {
        self.by_capability
            .get(capability)
            .map(|names| {
                names
                    .iter()
                    .filter_map(|name| self.cogs.get(name))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Find best cog for requirements
    pub fn find_best_cog(
        &self,
        cog_type: &CogType,
        required_capabilities: &[String],
        topology: Option<&Topology>,
        max_ram_gb: u32,
        max_vram_gb: u32,
        cpu_cores: u32,
    ) -> Option<&Cog> {
        let candidates: Vec<_> = self
            .get_by_type(cog_type)
            .into_iter()
            .filter(|cog| {
                // Check resource constraints
                cog.check_resource_compatibility(max_ram_gb, max_vram_gb, cpu_cores)
            })
            .filter(|cog| {
                // Check topology compatibility
                topology.is_none_or(|t| cog.supports_topology(t))
            })
            .filter(|cog| {
                // Check required capabilities
                required_capabilities
                    .iter()
                    .all(|cap| cog.has_capability(cap))
            })
            .collect();

        // Score and select best candidate
        candidates.into_iter().max_by_key(|cog| {
            let mut score = 0u32;

            // Prefer cogs with fewer resource requirements (more efficient)
            score += 1000 - cog.manifest.resource_requirements.recommended_ram_gb;

            // Prefer cogs with more matching capabilities
            score += required_capabilities
                .iter()
                .map(|cap| if cog.has_capability(cap) { 10 } else { 0 })
                .sum::<u32>();

            // Prefer cogs with topology affinity
            if let Some(t) = topology {
                if cog.manifest.topology_affinity.contains(t) {
                    score += 50;
                }
            }

            score
        })
    }

    /// Load all cogs from a directory
    pub async fn load_from_directory<P: AsRef<Path>>(&mut self, cogs_dir: P) -> Result<usize> {
        let dir = cogs_dir.as_ref();
        let mut entries = tokio::fs::read_dir(dir).await.map_err(|e| {
            CruxError::CogResolution(format!(
                "Failed to read cogs directory {}: {}",
                dir.display(),
                e
            ))
        })?;

        let mut loaded_count = 0;

        while let Some(entry) = entries.next_entry().await.map_err(|e| {
            CruxError::CogResolution(format!("Failed to read directory entry: {}", e))
        })? {
            if entry
                .file_type()
                .await
                .map_err(|e| CruxError::CogResolution(format!("Failed to get file type: {}", e)))?
                .is_dir()
            {
                match Cog::load_from_directory(entry.path()).await {
                    Ok(cog) => {
                        tracing::info!(
                            "Loaded cog: {} v{} ({:?})",
                            cog.manifest.name,
                            cog.manifest.version,
                            cog.manifest.cog_type
                        );

                        if !cog.verify_hash() {
                            if let Some(expected_hash) = &cog.manifest.hash {
                                tracing::warn!(
                                    "Hash mismatch for cog {}: expected {}, computed {}",
                                    cog.manifest.name,
                                    expected_hash,
                                    cog.computed_hash
                                );
                            }
                        }

                        self.register(cog);
                        loaded_count += 1;
                    }
                    Err(e) => {
                        tracing::warn!("Failed to load cog from {}: {}", entry.path().display(), e);
                    }
                }
            }
        }

        tracing::info!("Loaded {} cogs from {}", loaded_count, dir.display());
        Ok(loaded_count)
    }

    /// List all registered cogs
    pub fn list(&self) -> impl Iterator<Item = &Cog> {
        self.cogs.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_manifest() -> CogManifest {
        CogManifest {
            name: "test-cog".to_string(),
            version: "1.0.0".to_string(),
            description: "Test cog".to_string(),
            cog_type: CogType::LlmModel,
            model_info: Some(ModelInfo {
                format: "gguf".to_string(),
                quantization: "Q8_0".to_string(),
                context_length: 2048,
                parameter_count: "7B".to_string(),
                model_family: "test".to_string(),
                instruction_format: "chatml".to_string(),
                specialization: vec!["testing".to_string()],
            }),
            resource_requirements: ResourceRequirements {
                min_ram_gb: 4,
                recommended_ram_gb: 8,
                min_vram_gb: 0,
                recommended_vram_gb: 4,
                cpu_cores: 2,
            },
            entrypoints: [("model_path".to_string(), "test.gguf".to_string())].into(),
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            capabilities: vec!["text_generation".to_string()],
            topology_affinity: vec![Topology::Torus],
            hash: Some("sha256:test_hash".to_string()),
        }
    }

    #[test]
    fn test_cog_validation() {
        let manifest = create_test_manifest();
        assert!(Cog::validate_manifest(&manifest).is_ok());
    }

    #[test]
    fn test_invalid_cog_validation() {
        let mut manifest = create_test_manifest();
        manifest.name = "".to_string(); // Invalid: empty name
        assert!(Cog::validate_manifest(&manifest).is_err());
    }

    #[test]
    fn test_resource_compatibility() {
        let manifest = create_test_manifest();
        let cog = Cog {
            manifest,
            path: PathBuf::new(),
            loaded_at: Utc::now(),
            id: Uuid::new_v4(),
            computed_hash: "test".to_string(),
        };

        assert!(cog.check_resource_compatibility(8, 4, 4)); // Meets requirements
        assert!(!cog.check_resource_compatibility(2, 4, 4)); // Insufficient RAM
        assert!(!cog.check_resource_compatibility(8, 0, 1)); // Insufficient cores
    }

    #[test]
    fn test_cog_registry() {
        let mut registry = CogRegistry::new();
        let manifest = create_test_manifest();
        let cog = Cog {
            manifest,
            path: PathBuf::new(),
            loaded_at: Utc::now(),
            id: Uuid::new_v4(),
            computed_hash: "test".to_string(),
        };

        registry.register(cog);

        assert!(registry.get("test-cog").is_some());
        assert_eq!(registry.get_by_type(&CogType::LlmModel).len(), 1);
        assert_eq!(registry.get_by_capability("text_generation").len(), 1);
    }
}
