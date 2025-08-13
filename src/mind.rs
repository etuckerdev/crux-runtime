//! Mind module - Handles .mind manifest loading, validation, and execution

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

use crate::topology::Topology;
use crux_apis::{Context, Mind, MindError, MindOutput, MindResult, Voice};

// Re-export TraceStep from crux_apis for use in this module
pub use crux_apis::models::TraceStep;

// Plugin type placeholder - this will be properly configured by the runtime
pub type PluginType = ();

/// Result type using MindError for consistency with crux-core
pub type Result<T> = std::result::Result<T, MindError>;

/// A loaded Mind with its manifest and metadata
#[derive(Debug, Clone)]
pub struct MindStruct {
    pub manifest: MindManifest,
    pub path: PathBuf,
    pub loaded_at: DateTime<Utc>,
    pub id: Uuid,
}

/// Mind manifest structure (.mind.json)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MindManifest {
    pub name: String,
    pub description: String,
    pub permission: Vec<Permission>,
    pub tool: MindTool,
    pub topology: Vec<Topology>,
    #[serde(default)]
    pub cogs_dependencies: Vec<CogDependency>,
    #[serde(default)]
    pub downstream_minds: Vec<String>,
    pub version: String,
    #[serde(default)]
    pub dynamic_library: Option<String>, // Optional dynamic library field for FFI/plugin support
    #[serde(default)]
    pub usage: Option<String>, // Usage description field - optional for backwards compatibility
}

/// Tool definition within a mind
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MindTool {
    pub name: String,
    pub input: serde_json::Value,  // JSON Schema
    pub output: serde_json::Value, // JSON Schema
}

/// Permission types for mind execution
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ReadFs,
    WriteFs,
    Net,
    Exec,
}

/// Cog dependency specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CogDependency {
    pub name: String,
    pub version: String,
    pub usage: String,
    pub fallback_priority: u32,
}

impl MindStruct {
    /// Load a mind from a manifest file
    pub async fn load_from_file<P: AsRef<Path>>(manifest_path: P) -> Result<Self> {
        let path = manifest_path.as_ref().to_path_buf();
        let content = tokio::fs::read_to_string(&path).await.map_err(|e| {
            MindError::MindLoad(format!(
                "Failed to read manifest file {}: {}",
                path.display(),
                e
            ))
        })?;

        let manifest: MindManifest = serde_json::from_str(&content)
            .map_err(|e| MindError::MindLoad(format!("Failed to parse manifest JSON: {}", e)))?;

        // Validate the manifest
        Self::validate_manifest(&manifest)?;

        Ok(MindStruct {
            manifest,
            path,
            loaded_at: Utc::now(),
            id: Uuid::new_v4(),
        })
    }

    /// Load a mind from a directory (looks for {name}.mind.json)
    pub async fn load_from_directory<P: AsRef<Path>>(dir_path: P) -> Result<Self> {
        let dir = dir_path.as_ref();
        let mut mind_files = Vec::new();
        let mut read_dir = tokio::fs::read_dir(dir).await.map_err(|e| {
            MindError::MindLoad(format!("Failed to read directory {}: {}", dir.display(), e))
        })?;

        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|e| MindError::MindLoad(format!("Failed to enumerate directory: {}", e)))?
        {
            mind_files.push(entry);
        }

        let manifest_file = mind_files
            .into_iter()
            .find(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext == "json")
                    .unwrap_or(false)
                    && entry
                        .path()
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .map(|stem| stem.ends_with(".mind"))
                        .unwrap_or(false)
            })
            .ok_or_else(|| {
                MindError::MindLoad(format!("No .mind.json file found in {}", dir.display()))
            })?;

        Self::load_from_file(manifest_file.path()).await
    }

    /// Validate a mind manifest
    fn validate_manifest(manifest: &MindManifest) -> Result<()> {
        // Basic validation
        if manifest.name.is_empty() {
            return Err(MindError::SchemaValidation(
                "Mind name cannot be empty".to_string(),
            ));
        }

        if manifest.tool.name.is_empty() {
            return Err(MindError::SchemaValidation(
                "Tool name cannot be empty".to_string(),
            ));
        }

        if manifest.topology.is_empty() {
            return Err(MindError::SchemaValidation(
                "Mind must declare at least one topology".to_string(),
            ));
        }

        // Validate JSON schemas are valid JSON
        if !manifest.tool.input.is_object() {
            return Err(MindError::SchemaValidation(
                "Tool input schema must be a JSON object".to_string(),
            ));
        }

        if !manifest.tool.output.is_object() {
            return Err(MindError::SchemaValidation(
                "Tool output schema must be a JSON object".to_string(),
            ));
        }

        // Validate cog dependencies
        for dep in &manifest.cogs_dependencies {
            if dep.name.is_empty() {
                return Err(MindError::SchemaValidation(
                    "Cog dependency name cannot be empty".to_string(),
                ));
            }
            if dep.version.is_empty() {
                return Err(MindError::SchemaValidation(
                    "Cog dependency version cannot be empty".to_string(),
                ));
            }
        }

        Ok(())
    }

    /// Check if the mind has a specific permission
    pub fn has_permission(&self, permission: &Permission) -> bool {
        self.manifest.permission.contains(permission)
    }

    /// Get cog dependencies sorted by fallback priority
    pub fn get_cog_dependencies(&self) -> Vec<&CogDependency> {
        let mut deps: Vec<_> = self.manifest.cogs_dependencies.iter().collect();
        deps.sort_by_key(|dep| dep.fallback_priority);
        deps
    }

    /// Check if the mind supports a specific topology
    pub fn supports_topology(&self, topology: &Topology) -> bool {
        self.manifest.topology.contains(topology)
    }

    /// Get the primary topology (first in the list)
    pub fn primary_topology(&self) -> Option<&Topology> {
        self.manifest.topology.first()
    }
}

#[async_trait::async_trait]
impl Mind<PluginType> for MindStruct {
    fn name(&self) -> &str {
        &self.manifest.name
    }

    fn voice(&self) -> Voice {
        Voice::Coder
    }

    async fn run(&mut self, context: &mut Context<PluginType>) -> MindResult<MindOutput> {
        tracing::info!("Executing mind: {}", self.manifest.name);

        // Get input from context using core patterns
        let input = context
            .get_query()
            .ok_or_else(|| MindError::InputParsing("Missing query in context".to_string()))?;

        tracing::debug!("Mind {} received input: {}", self.manifest.name, input);

        // Basic mind execution - this can be enhanced based on mind type
        let result = match self.manifest.tool.name.as_str() {
            "echo" => Ok(MindOutput::Text(format!("Echo: {}", input))),
            "analyze" => Ok(MindOutput::Text(format!(
                "Analysis of '{}': Processing complete",
                input
            ))),
            _ => {
                // Default behavior for unknown tools
                Ok(MindOutput::Text(format!(
                    "Mind '{}' executed with tool '{}': {}",
                    self.manifest.name, self.manifest.tool.name, input
                )))
            }
        };

        // Add trace step for execution
        let trace_step = TraceStep::new(
            format!("{}_execution", self.manifest.name),
            self.manifest.name.clone(),
        )
        .complete_success(0); // Duration will be set by executor

        context.add_trace_step(trace_step);

        result
    }

    fn box_clone(&self) -> Box<dyn Mind<PluginType>> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Mind registry for managing loaded minds
#[derive(Debug, Default, Clone)]
pub struct MindRegistry {
    minds: HashMap<String, MindStruct>,
}

impl MindRegistry {
    pub fn new() -> Self {
        Self {
            minds: HashMap::new(),
        }
    }

    /// Register a mind
    pub fn register(&mut self, mind: MindStruct) {
        self.minds.insert(mind.manifest.name.clone(), mind);
    }

    /// Get a mind by name
    pub fn get(&self, name: &str) -> Option<&MindStruct> {
        self.minds.get(name)
    }

    /// List all registered minds
    pub fn list(&self) -> impl Iterator<Item = &MindStruct> {
        self.minds.values()
    }

    /// Load all minds from a directory
    pub async fn load_from_directory<P: AsRef<Path>>(&mut self, minds_dir: P) -> Result<usize> {
        let dir = minds_dir.as_ref();
        let mut entries = tokio::fs::read_dir(dir).await.map_err(|e| {
            MindError::MindLoad(format!(
                "Failed to read minds directory {}: {}",
                dir.display(),
                e
            ))
        })?;
        let mut loaded_count = 0;

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| MindError::MindLoad(format!("Failed to read directory entry: {}", e)))?
        {
            let file_type = entry
                .file_type()
                .await
                .map_err(|e| MindError::MindLoad(format!("Failed to get file type: {}", e)))?;

            if file_type.is_dir() {
                // Try to load from subdirectory
                match MindStruct::load_from_directory(entry.path()).await {
                    Ok(mind) => {
                        tracing::info!("Loaded mind: {}", mind.manifest.name);
                        self.register(mind);
                        loaded_count += 1;
                    }
                    Err(e) => {
                        tracing::warn!(
                            "Failed to load mind from {}: {}",
                            entry.path().display(),
                            e
                        );
                    }
                }
            }
        }

        tracing::info!("Loaded {} minds from {}", loaded_count, dir.display());
        Ok(loaded_count)
    }

    /// Discover minds in a directory without loading manifests
    pub async fn discover_minds_in_directory<P: AsRef<Path>>(
        &self,
        minds_dir: P,
    ) -> Result<HashMap<String, PathBuf>> {
        let dir = minds_dir.as_ref();
        let mut entries = tokio::fs::read_dir(dir).await.map_err(|e| {
            MindError::MindLoad(format!(
                "Failed to read minds directory {}: {}",
                dir.display(),
                e
            ))
        })?;

        let mut mind_map = HashMap::new();

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| MindError::MindLoad(format!("Failed to read directory entry: {}", e)))?
        {
            let file_type = entry
                .file_type()
                .await
                .map_err(|e| MindError::MindLoad(format!("Failed to get file type: {}", e)))?;

            if file_type.is_dir() {
                let mind_dir = entry.path();
                // Look for a .mind.json file in the directory
                let mut mind_manifest_path = None;
                let mut dir_entries = tokio::fs::read_dir(&mind_dir).await.map_err(|e| {
                    MindError::MindLoad(format!(
                        "Failed to read mind directory {}: {}",
                        mind_dir.display(),
                        e
                    ))
                })?;

                while let Some(dir_entry) = dir_entries.next_entry().await.map_err(|e| {
                    MindError::MindLoad(format!("Failed to read mind directory entry: {}", e))
                })? {
                    let path = dir_entry.path();
                    if path.extension().and_then(|ext| ext.to_str()) == Some("json")
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .map_or(false, |name| name.ends_with(".mind.json"))
                    {
                        mind_manifest_path = Some(path);
                        break;
                    }
                }

                if let Some(manifest_path) = mind_manifest_path {
                    if let Some(stem) = manifest_path.file_stem().and_then(|s| s.to_str()) {
                        // Remove the ".mind" suffix from stem to get mind name
                        let mind_name = stem.strip_suffix(".mind").unwrap_or(stem).to_string();
                        mind_map.insert(mind_name, manifest_path);
                    }
                }
            }
        }

        Ok(mind_map)
    }
}

/// LazyMindLoader struct for lazy loading minds on demand
pub struct LazyMindLoader {
    minds_dir: PathBuf,
    loaded_minds: HashMap<String, Arc<MindStruct>>,
}

impl LazyMindLoader {
    /// Create a new LazyMindLoader with the given directory path
    pub fn new<P: Into<PathBuf>>(minds_dir: P) -> Self {
        Self {
            minds_dir: minds_dir.into(),
            loaded_minds: HashMap::new(),
        }
    }

    /// Load a mind on demand by name.
    /// Returns the mind if already loaded, otherwise loads it from the minds directory.
    pub async fn load_mind_on_demand(&mut self, mind_name: &str) -> Result<Arc<MindStruct>> {
        if let Some(mind) = self.loaded_minds.get(mind_name) {
            return Ok(mind.clone());
        }

        // Construct the expected manifest file path: {minds_dir}/{mind_name}.mind.json
        let manifest_path = self.minds_dir.join(format!("{}.mind.json", mind_name));

        let mind = MindStruct::load_from_file(&manifest_path).await?;
        let arc_mind = Arc::new(mind);
        self.loaded_minds
            .insert(mind_name.to_string(), arc_mind.clone());
        Ok(arc_mind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;
    use tempfile::tempdir;
    use tokio::task;

    fn create_valid_mind_manifest_json(name: &str) -> String {
        format!(
            r#"{{
                "name": "{}",
                "description": "Test mind for {}",
                "permission": ["read_fs"],
                "tool": {{
                    "name": "test_tool",
                    "input": {{"type": "object", "properties": {{}}}},
                    "output": {{"type": "object", "properties": {{}}}}
                }},
                "topology": ["torus"],
                "cogs_dependencies": [],
                "downstream_minds": [],
                "version": "1.0.0",
                "dynamic_library": null,
                "usage": "Test usage"
            }}"#,
            name, name
        )
    }

    #[tokio::test]
    async fn test_mind_validation() {
        let manifest = MindManifest {
            name: "test_mind".to_string(),
            description: "Test mind".to_string(),
            permission: vec![Permission::ReadFs],
            tool: MindTool {
                name: "test_tool".to_string(),
                input: serde_json::json!({"type": "object", "properties": {}}),
                output: serde_json::json!({"type": "object", "properties": {}}),
            },
            topology: vec![Topology::Torus],
            cogs_dependencies: vec![],
            downstream_minds: vec![],
            version: "1.0.0".to_string(),
            dynamic_library: None,
            usage: Some("Use this mind for testing purposes".to_string()),
        };

        assert!(MindStruct::validate_manifest(&manifest).is_ok());
    }

    #[tokio::test]
    async fn test_invalid_mind_validation() {
        let manifest = MindManifest {
            name: "".to_string(), // Invalid: empty name
            description: "Test mind".to_string(),
            permission: vec![],
            tool: MindTool {
                name: "test_tool".to_string(),
                input: serde_json::json!({"type": "object"}),
                output: serde_json::json!({"type": "object"}),
            },
            topology: vec![],
            cogs_dependencies: vec![],
            downstream_minds: vec![],
            version: "1.0.0".to_string(),
            dynamic_library: None,
            usage: None,
        };

        assert!(MindStruct::validate_manifest(&manifest).is_err());
    }

    #[tokio::test]
    async fn test_lazy_mind_loader_loads_mind_on_demand() {
        let temp_dir = tempdir().unwrap();
        let mind_name = "lazy_test_mind";
        let manifest_path = temp_dir.path().join(format!("{}.mind.json", mind_name));
        let manifest_content = create_valid_mind_manifest_json(mind_name);
        fs::write(&manifest_path, manifest_content).unwrap();

        let mut loader = LazyMindLoader::new(temp_dir.path());

        let loaded_mind = loader.load_mind_on_demand(mind_name).await.unwrap();
        assert_eq!(loaded_mind.manifest.name, mind_name);
    }

    #[tokio::test]
    async fn test_lazy_mind_loader_returns_cached_instance() {
        let temp_dir = tempdir().unwrap();
        let mind_name = "cached_test_mind";
        let manifest_path = temp_dir.path().join(format!("{}.mind.json", mind_name));
        let manifest_content = create_valid_mind_manifest_json(mind_name);
        fs::write(&manifest_path, manifest_content).unwrap();

        let mut loader = LazyMindLoader::new(temp_dir.path());

        let first_load = loader.load_mind_on_demand(mind_name).await.unwrap();
        let second_load = loader.load_mind_on_demand(mind_name).await.unwrap();

        // Arc pointers should be equal (point to same allocation)
        assert!(Arc::ptr_eq(&first_load, &second_load));
    }

    #[tokio::test]
    async fn test_lazy_mind_loader_error_on_missing_mind() {
        let temp_dir = tempdir().unwrap();
        let mind_name = "non_existent_mind";

        let mut loader = LazyMindLoader::new(temp_dir.path());

        let result = loader.load_mind_on_demand(mind_name).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_lazy_mind_loader_thread_safety() {
        let temp_dir = tempdir().unwrap();
        let mind_name = "thread_safe_mind";
        let manifest_path = temp_dir.path().join(format!("{}.mind.json", mind_name));
        let manifest_content = create_valid_mind_manifest_json(mind_name);
        fs::write(&manifest_path, manifest_content).unwrap();

        let loader = Arc::new(tokio::sync::Mutex::new(LazyMindLoader::new(
            temp_dir.path(),
        )));

        let mut handles = Vec::new();

        for _ in 0..10 {
            let loader_clone = Arc::clone(&loader);
            let mind_name = mind_name.to_string();
            let handle = task::spawn(async move {
                let mut loader = loader_clone.lock().await;
                loader.load_mind_on_demand(&mind_name).await.unwrap()
            });
            handles.push(handle);
        }

        let results = futures::future::join_all(handles).await;

        // All loaded minds should point to the same Arc instance
        let first = results[0].as_ref().unwrap();
        for mind in &results[1..] {
            assert!(Arc::ptr_eq(first, mind.as_ref().unwrap()));
        }
    }
}
