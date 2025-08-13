//! Memory module - Handles persistent storage and context management with manifold awareness

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use crate::error::memory;

use crate::error::{Result};

// Conditional manifold imports
#[cfg(feature = "manifold-engine")]
use crux_manifold_engine::{manifold_trainer::ManifoldTrainer, torus::TorusCoordinates};

/// Memory backend trait for different storage implementations
#[async_trait]
pub trait MemoryBackend: Send + Sync {
    /// Store a key-value pair
    async fn set(&self, key: &str, value: &[u8]) -> Result<()>;

    /// Retrieve a value by key
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;

    /// Delete a key
    async fn delete(&self, key: &str) -> Result<()>;

    /// List all keys with optional prefix
    async fn list_keys(&self, prefix: Option<&str>) -> Result<Vec<String>>;

    /// Check if key exists
    async fn exists(&self, key: &str) -> Result<bool>;
}

/// Sled-based memory backend for persistent storage
pub struct SledMemoryBackend {
    db: sled::Db,
}

impl SledMemoryBackend {
    /// Create new Sled memory backend
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let db = sled::open(path)
            .map_err(|e| memory(format!("Failed to open Sled database: {e}")))?;

        Ok(Self { db })
    }

    /// Create temporary in-memory backend for testing
    pub fn temporary() -> Result<Self> {
        let db = sled::Config::new()
            .temporary(true)
            .open()
            .map_err(|e| memory(format!("Failed to create temporary database: {e}")))?;

        Ok(Self { db })
    }
}

#[async_trait]
impl MemoryBackend for SledMemoryBackend {
    async fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        self.db
            .insert(key, value)
            .map_err(|e| memory(format!("Failed to set key '{key}': {e}")))?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let result = self
            .db
            .get(key)
            .map_err(|e| memory(format!("Failed to get key '{key}': {e}")))?;

        Ok(result.map(|ivec| ivec.to_vec()))
    }

    async fn delete(&self, key: &str) -> Result<()> {
        self.db
            .remove(key)
            .map_err(|e| memory(format!("Failed to delete key '{key}': {e}")))?;
        Ok(())
    }

    async fn list_keys(&self, prefix: Option<&str>) -> Result<Vec<String>> {
        let mut keys = Vec::new();

        let iter = if let Some(prefix) = prefix {
            self.db.scan_prefix(prefix)
        } else {
            self.db.iter()
        };

        for result in iter {
            let (key, _) =
                result.map_err(|e| memory(format!("Failed to scan database: {e}")))?;

            let key_str = String::from_utf8(key.to_vec())
                .map_err(|e| memory(format!("Invalid UTF-8 key: {e}")))?;

            keys.push(key_str);
        }

        Ok(keys)
    }

    async fn exists(&self, key: &str) -> Result<bool> {
        Ok(self.db.contains_key(key).map_err(|e| {
            memory(format!("Failed to check key existence '{key}': {e}"))
        })?)
    }
}

/// Context storage for maintaining state across executions with optional manifold coordinates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionContext {
    pub execution_id: String,
    pub mind_name: String,
    pub input_hash: String,
    pub metadata: HashMap<String, serde_json::Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[cfg(feature = "manifold-engine")]
    pub manifold_coordinates: Option<TorusCoordinates>,
    #[cfg(feature = "manifold-engine")]
    pub quantum_coherence: Option<f64>,
}

/// Memory manager for high-level operations with manifold awareness
pub struct MemoryManager {
    backend: Box<dyn MemoryBackend>,
    #[cfg(feature = "manifold-engine")]
    manifold_trainer: Option<ManifoldTrainer>,
    #[cfg(feature = "manifold-engine")]
    memory_embeddings: HashMap<String, Vec<f32>>,
    #[cfg(feature = "manifold-engine")]
    quantum_memory_clusters: HashMap<String, Vec<String>>, // cluster_id -> context_ids
}

impl MemoryManager {
    pub fn new(backend: Box<dyn MemoryBackend>) -> Self {
        Self {
            backend,
            #[cfg(feature = "manifold-engine")]
            manifold_trainer: None,
            #[cfg(feature = "manifold-engine")]
            memory_embeddings: HashMap::new(),
            #[cfg(feature = "manifold-engine")]
            quantum_memory_clusters: HashMap::new(),
        }
    }

    /// Store JSON value
    pub async fn set_json<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let json = serde_json::to_vec(value)
            .map_err(|e| memory(format!("Failed to serialize JSON: {e}")))?;
        self.backend.set(key, &json).await
    }

    /// Retrieve JSON value
    pub async fn get_json<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Result<Option<T>> {
        if let Some(data) = self.backend.get(key).await? {
            let value = serde_json::from_slice(&data)
                .map_err(|e| memory(format!("Failed to deserialize JSON: {e}")))?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    /// Store execution context
    pub async fn store_context(&self, context: &ExecutionContext) -> Result<()> {
        let key = format!("context:{}", context.execution_id);
        self.set_json(&key, context).await
    }

    /// Retrieve execution context
    pub async fn get_context(&self, execution_id: &str) -> Result<Option<ExecutionContext>> {
        let key = format!("context:{execution_id}");
        self.get_json(&key).await
    }

    /// List all contexts for a mind
    pub async fn list_contexts_for_mind(&self, mind_name: &str) -> Result<Vec<ExecutionContext>> {
        let prefix = "context:";
        let keys = self.backend.list_keys(Some(prefix)).await?;

        let mut contexts = Vec::new();
        for key in keys {
            if let Some(context) = self.get_json::<ExecutionContext>(&key).await? {
                if context.mind_name == mind_name {
                    contexts.push(context);
                }
            }
        }

        // Sort by creation time, newest first
        contexts.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        Ok(contexts)
    }

    #[cfg(feature = "manifold-engine")]
    /// Initialize manifold trainer for quantum memory operations
    pub async fn enable_manifold_memory(&mut self, embedding_dim: usize) -> Result<()> {
        use crux_manifold_engine::TrainerConfig;
        // Manually construct TrainerConfig (ManifoldTrainerConfig)
        let config = TrainerConfig {
            embedding_dim,
            major_radius: 1.0,
            minor_radius: 0.5,
            initial_lambda: 0.1,
            evolution_dt: 0.01,
            num_training_steps: 100,
            batch_size: 16,
        };

        self.manifold_trainer = Some(ManifoldTrainer::new(config));

        Ok(())
    }

    #[cfg(feature = "manifold-engine")]
    /// Store context with manifold projection for quantum clustering
    pub async fn store_manifold_context(
        &mut self,
        context: &ExecutionContext,
        input_embedding: Vec<f32>,
    ) -> Result<()> {
        // Store the regular context first
        self.store_context(context).await?;

        // Project to manifold if trainer is available
        if let Some(ref _trainer) = self.manifold_trainer {
            // TODO: Use the correct projection struct from embedding_utils.rs
            // For now, stub torus coordinates
            let torus_coords = crux_manifold_engine::torus::TorusCoordinates::new(0.0, 0.0);
            // Calculate quantum coherence based on embedding magnitude and torus position
            let embedding_magnitude: f32 =
                input_embedding.iter().map(|x| x * x).sum::<f32>().sqrt();

            // Store embedding for similarity searches
            self.memory_embeddings
                .insert(context.execution_id.clone(), input_embedding);
            let torus_distance = (torus_coords.theta.powi(2) + torus_coords.phi.powi(2)).sqrt();
            let quantum_coherence = (embedding_magnitude * torus_distance as f32) as f64;

            // Update context with manifold data
            let mut updated_context = context.clone();
            updated_context.manifold_coordinates = Some(torus_coords);
            updated_context.quantum_coherence = Some(quantum_coherence);

            // Re-store with manifold data
            self.store_context(&updated_context).await?;

            // Add to quantum cluster based on torus coordinates
            self.add_to_quantum_cluster(&updated_context).await?;
        }

        Ok(())
    }

    #[cfg(feature = "manifold-engine")]
    /// Add context to quantum memory cluster based on manifold proximity
    async fn add_to_quantum_cluster(&mut self, context: &ExecutionContext) -> Result<()> {
        if let Some(ref coords) = context.manifold_coordinates {
            // Find nearest cluster or create new one
            let cluster_id = self
                .find_or_create_cluster(coords, &context.execution_id)
                .await?;

            // Add context to cluster
            self.quantum_memory_clusters
                .entry(cluster_id)
                .or_default()
                .push(context.execution_id.clone());
        }

        Ok(())
    }

    #[cfg(feature = "manifold-engine")]
    /// Find quantum memory cluster or create new one based on torus proximity
    async fn find_or_create_cluster(
        &self,
        coords: &TorusCoordinates,
        _context_id: &str,
    ) -> Result<String> {
        const CLUSTER_THRESHOLD: f64 = 0.3; // Maximum distance for same cluster

        // Check existing clusters for proximity
        for (cluster_id, context_ids) in &self.quantum_memory_clusters {
            if let Some(first_context_id) = context_ids.first() {
                if let Some(first_context) = self.get_context(first_context_id).await? {
                    if let Some(ref cluster_coords) = first_context.manifold_coordinates {
                        let distance = self.calculate_torus_distance(coords, cluster_coords);
                        if distance < CLUSTER_THRESHOLD {
                            return Ok(cluster_id.clone());
                        }
                    }
                }
            }
        }

        // Create new cluster
        let new_cluster_id = format!(
            "quantum_cluster_{}_{}",
            (coords.theta * 1000.0) as u32,
            (coords.phi * 1000.0) as u32
        );

        Ok(new_cluster_id)
    }

    #[cfg(feature = "manifold-engine")]
    /// Calculate geodesic distance on torus surface
    fn calculate_torus_distance(&self, a: &TorusCoordinates, b: &TorusCoordinates) -> f64 {
        let theta_diff = (a.theta - b.theta).abs();
        let phi_diff = (a.phi - b.phi).abs();

        // Handle torus wrapping
        let theta_dist = theta_diff.min(1.0 - theta_diff);
        let phi_dist = phi_diff.min(1.0 - phi_diff);

        (theta_dist.powi(2) + phi_dist.powi(2)).sqrt()
    }

    #[cfg(feature = "manifold-engine")]
    /// Find semantically similar contexts using manifold distance
    pub async fn find_similar_manifold_contexts(
        &self,
        query_embedding: Vec<f32>,
        top_k: usize,
    ) -> Result<Vec<(ExecutionContext, f64)>> {
        if let Some(ref _trainer) = self.manifold_trainer {
            // TODO: Use the correct projection struct from embedding_utils.rs
            // For now, stub torus coordinates for the query
            let query_coords = crux_manifold_engine::torus::TorusCoordinates::new(0.0, 0.0);
            let mut similarities: Vec<(ExecutionContext, f64)> = Vec::new();

            // Check all stored contexts with manifold coordinates
            let all_keys = self.backend.list_keys(Some("context:")).await?;
            for key in all_keys {
                if let Some(context) = self.get_json::<ExecutionContext>(&key).await? {
                    if let Some(ref stored_coords) = context.manifold_coordinates {
                        let distance = self.calculate_torus_distance(&query_coords, stored_coords);
                        let similarity = (-distance).exp(); // Convert distance to similarity
                        similarities.push((context, similarity));
                    }
                }
            }

            // Sort by similarity and return top_k
            similarities.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            return Ok(similarities.into_iter().take(top_k).collect());
        }

        Ok(Vec::new())
    }

    #[cfg(feature = "manifold-engine")]
    /// Get quantum memory insights
    pub async fn get_quantum_memory_insights(&self) -> Result<QuantumMemoryInsights> {
        let total_contexts = self.backend.list_keys(Some("context:")).await?.len();
        let manifold_contexts = self.memory_embeddings.len();
        let active_clusters = self.quantum_memory_clusters.len();

        let avg_coherence = if manifold_contexts > 0 {
            let mut total_coherence = 0.0;
            let mut count = 0;

            let all_keys = self.backend.list_keys(Some("context:")).await?;
            for key in all_keys {
                if let Some(context) = self.get_json::<ExecutionContext>(&key).await? {
                    if let Some(coherence) = context.quantum_coherence {
                        total_coherence += coherence;
                        count += 1;
                    }
                }
            }

            if count > 0 {
                total_coherence / count as f64
            } else {
                0.0
            }
        } else {
            0.0
        };

        Ok(QuantumMemoryInsights {
            total_contexts,
            manifold_contexts,
            active_clusters,
            avg_quantum_coherence: avg_coherence,
        })
    }
}

#[cfg(feature = "manifold-engine")]
#[derive(Debug, Serialize, Deserialize)]
pub struct QuantumMemoryInsights {
    pub total_contexts: usize,
    pub manifold_contexts: usize,
    pub active_clusters: usize,
    pub avg_quantum_coherence: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_sled_backend() {
        let backend = SledMemoryBackend::temporary().unwrap();

        // Test set/get
        backend.set("test_key", b"test_value").await.unwrap();
        let value = backend.get("test_key").await.unwrap();
        assert_eq!(value, Some(b"test_value".to_vec()));

        // Test exists
        assert!(backend.exists("test_key").await.unwrap());
        assert!(!backend.exists("nonexistent").await.unwrap());

        // Test delete
        backend.delete("test_key").await.unwrap();
        assert!(!backend.exists("test_key").await.unwrap());
    }

    #[tokio::test]
    async fn test_memory_manager() {
        let backend = Box::new(SledMemoryBackend::temporary().unwrap());
        let manager = MemoryManager::new(backend);

        let context = ExecutionContext {
            execution_id: "test-123".to_string(),
            mind_name: "test_mind".to_string(),
            input_hash: "abc123".to_string(),
            metadata: HashMap::new(),
            created_at: chrono::Utc::now(),
            #[cfg(feature = "manifold-engine")]
            manifold_coordinates: None,
            #[cfg(feature = "manifold-engine")]
            quantum_coherence: None,
        };

        // Store and retrieve context
        manager.store_context(&context).await.unwrap();
        let retrieved = manager.get_context("test-123").await.unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().mind_name, "test_mind");
    }

    #[cfg(feature = "manifold-engine")]
    #[tokio::test]
    async fn test_manifold_memory_operations() {
        let backend = Box::new(SledMemoryBackend::temporary().unwrap());
        let mut manager = MemoryManager::new(backend);

        // Enable manifold memory
        manager.enable_manifold_memory(768).await.unwrap();

        let context = ExecutionContext {
            execution_id: "manifold-test-123".to_string(),
            mind_name: "manifold_mind".to_string(),
            input_hash: "def456".to_string(),
            metadata: HashMap::new(),
            created_at: chrono::Utc::now(),
            manifold_coordinates: None,
            quantum_coherence: None,
        };

        // Create a test embedding (768-dimensional for BERT-like)
        let test_embedding: Vec<f32> = (0..768).map(|i| (i as f32) / 768.0).collect();

        // Store with manifold awareness
        manager
            .store_manifold_context(&context, test_embedding.clone())
            .await
            .unwrap();

        // Retrieve and verify manifold data was added
        let retrieved = manager.get_context("manifold-test-123").await.unwrap();
        assert!(retrieved.is_some());
        let retrieved_context = retrieved.unwrap();
        assert!(retrieved_context.manifold_coordinates.is_some());
        assert!(retrieved_context.quantum_coherence.is_some());

        // Test similarity search
        let similar_contexts = manager
            .find_similar_manifold_contexts(test_embedding, 5)
            .await
            .unwrap();
        assert!(!similar_contexts.is_empty());

        // Test insights
        let insights = manager.get_quantum_memory_insights().await.unwrap();
        assert_eq!(insights.manifold_contexts, 1);
        assert!(insights.avg_quantum_coherence > 0.0);
    }
}
