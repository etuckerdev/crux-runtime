use crux_apis::MindError;

use crate::topology::Topology;
/// Pipeline module - Handles pipeline configuration and execution
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Pipeline configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pipeline {
    pub name: String,
    pub description: String,
    pub version: String,
    pub topology: Topology,
    pub stages: Vec<PipelineStage>,
    pub pipeline_input_schema: serde_json::Value,
    pub pipeline_output_schema: serde_json::Value,
    pub default_config: HashMap<String, serde_json::Value>,
    pub error_handling: ErrorHandling,
}

/// Individual stage in a pipeline
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStage {
    pub stage_id: String,
    pub mind: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    pub input_binding: serde_json::Value,
    pub output_binding: serde_json::Value,
    #[serde(default)]
    pub cogs_preference: Vec<String>,
    pub resource_limits: ResourceLimits,
}

/// Error handling configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorHandling {
    pub retry_policy: RetryPolicy,
    pub fallback_strategy: String,
}

/// Retry policy configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub backoff_ms: u64,
}

/// Resource limits for stage execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    pub max_execution_time_ms: u64,
    pub max_memory_mb: u64,
}

/// Pipeline execution context
#[derive(Debug)]
pub struct PipelineExecution {
    pub id: Uuid,
    pub pipeline: Pipeline,
    pub input: serde_json::Value,
    pub stage_results: HashMap<String, serde_json::Value>,
    pub current_stage: Option<String>,
    pub status: ExecutionStatus,
}

/// Execution status
#[derive(Debug, Clone)]
pub enum ExecutionStatus {
    Pending,
    Running,
    Completed,
    Failed(String),
}

impl Pipeline {
    /// Load pipeline from JSON string
    pub fn from_json(json: &str) -> Result<Self, MindError> {
        serde_json::from_str(json).map_err(|e| {
            crux_apis::MindError::PipelineError(format!("Failed to parse pipeline JSON: {}", e))
        })
    }

    /// Validate pipeline configuration
    pub fn validate(&self) -> Result<(), MindError> {
        if self.name.is_empty() {
            return Err(crux_apis::MindError::PipelineError(
                "Pipeline name cannot be empty".to_string(),
            ));
        }

        if self.stages.is_empty() {
            return Err(crux_apis::MindError::PipelineError(
                "Pipeline must have at least one stage".to_string(),
            ));
        }

        // Check for stage dependency cycles
        // TODO: Implement cycle detection

        Ok(())
    }

    /// Get stage by ID
    pub fn get_stage(&self, stage_id: &str) -> Option<&PipelineStage> {
        self.stages.iter().find(|stage| stage.stage_id == stage_id)
    }
}

impl PipelineExecution {
    /// Create new pipeline execution
    pub fn new(pipeline: Pipeline, input: serde_json::Value) -> Self {
        Self {
            id: Uuid::new_v4(),
            pipeline,
            input,
            stage_results: HashMap::new(),
            current_stage: None,
            status: ExecutionStatus::Pending,
        }
    }

    /// Set result for a stage
    pub fn set_stage_result(&mut self, stage_id: String, result: serde_json::Value) {
        self.stage_results.insert(stage_id, result);
    }

    /// Get result from a stage
    pub fn get_stage_result(&self, stage_id: &str) -> Option<&serde_json::Value> {
        self.stage_results.get(stage_id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::Topology;

    fn create_test_pipeline() -> Pipeline {
        Pipeline {
            name: "test-pipeline".to_string(),
            description: "A test pipeline".to_string(),
            version: "1.0.0".to_string(),
            topology: Topology::Cylinder,
            stages: vec![PipelineStage {
                stage_id: "stage_1".to_string(),
                mind: "test-mind".to_string(),
                depends_on: vec![],
                input_binding: serde_json::json!({}),
                output_binding: serde_json::json!({}),
                cogs_preference: vec![],
                resource_limits: ResourceLimits {
                    max_execution_time_ms: 1000,
                    max_memory_mb: 1024,
                },
            }],
            pipeline_input_schema: serde_json::json!({}),
            pipeline_output_schema: serde_json::json!({}),
            default_config: HashMap::new(),
            error_handling: ErrorHandling {
                retry_policy: RetryPolicy {
                    max_retries: 3,
                    backoff_ms: 100,
                },
                fallback_strategy: "fail".to_string(),
            },
        }
    }

    #[test]
    fn test_pipeline_from_json() {
        let pipeline = create_test_pipeline();
        let json = serde_json::to_string(&pipeline).unwrap();
        let loaded_pipeline = Pipeline::from_json(&json).unwrap();
        assert_eq!(loaded_pipeline.name, "test-pipeline");
        assert_eq!(loaded_pipeline.stages.len(), 1);
    }

    #[test]
    fn test_pipeline_validation() {
        let mut pipeline = create_test_pipeline();
        assert!(pipeline.validate().is_ok());

        pipeline.name = "".to_string();
        assert!(pipeline.validate().is_err());

        let mut pipeline = create_test_pipeline();
        pipeline.stages = vec![];
        assert!(pipeline.validate().is_err());
    }

    #[test]
    fn test_get_stage() {
        let pipeline = create_test_pipeline();
        assert!(pipeline.get_stage("stage_1").is_some());
        assert!(pipeline.get_stage("nonexistent_stage").is_none());
    }

    #[test]
    fn test_pipeline_execution_new() {
        let pipeline = create_test_pipeline();
        let execution = PipelineExecution::new(pipeline, serde_json::json!({}));
        assert_eq!(execution.stage_results.len(), 0);
        assert!(matches!(execution.status, ExecutionStatus::Pending));
    }
}
