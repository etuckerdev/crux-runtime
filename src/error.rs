//! Error types for the Crux Runtime

use crux_apis::MindError;

pub type Result<T> = std::result::Result<T, MindError>;

// Re-export MindError as CruxError for backward compatibility
pub type CruxError = MindError;

// Helper functions for creating MindError instances with runtime-specific context
pub fn mind_load(msg: impl Into<String>) -> MindError {
MindError::MindLoad(msg.into())
}

pub fn cog_resolution(msg: impl Into<String>) -> MindError {
MindError::CogResolution(msg.into())
}

pub fn model_load(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(format!("Model loading error: {}", msg.into()))
}

pub fn execution(msg: impl Into<String>) -> MindError {
    MindError::ExecutionError(msg.into())
}

pub fn pipeline(msg: impl Into<String>) -> MindError {
    MindError::PipelineError(msg.into())
}

pub fn topology(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(format!("Topology error: {}", msg.into()))
}

pub fn memory(msg: impl Into<String>) -> MindError {
    MindError::MemoryError(msg.into())
}

pub fn schema_validation(msg: impl Into<String>) -> MindError {
MindError::SchemaValidation(msg.into())
}

pub fn permission(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(format!("Permission denied: {}", msg.into()))
}

pub fn resource_limit(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(format!("Resource limit exceeded: {}", msg.into()))
}

pub fn timeout(timeout_ms: u64) -> MindError {
    MindError::Unexpected(format!("Timeout error: operation took longer than {}ms", timeout_ms))
}

pub fn config(msg: impl Into<String>) -> MindError {
    MindError::Configuration(msg.into())
}

pub fn internal(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(msg.into())
}

pub fn invalid_mind(msg: impl Into<String>) -> MindError {
    MindError::Unexpected(format!("Invalid mind: {}", msg.into()))
}

// Additional error constructors for backward compatibility
pub fn mind_load_error(msg: impl Into<String>) -> MindError {
    mind_load(msg)
}

pub fn cog_resolution_error(msg: impl Into<String>) -> MindError {
    cog_resolution(msg)
}

pub fn memory_error(msg: impl Into<String>) -> MindError {
    memory(msg)
}

pub fn schema_validation_error(msg: impl Into<String>) -> MindError {
    schema_validation(msg)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_messages() {
        assert_eq!(
            mind_load("test").to_string(),
            "Mind loading error: test"
        );
        assert_eq!(
            cog_resolution("test").to_string(),
            "Cog resolution error: test"
        );
        assert_eq!(
            model_load("test").to_string(),
            "Model loading error: test"
        );
        assert_eq!(
            execution("test").to_string(),
            "Execution error: test"
        );
        assert_eq!(
            pipeline("test").to_string(),
            "Pipeline error: test"
        );
        assert_eq!(
            topology("test").to_string(),
            "Topology error: test"
        );
        assert_eq!(
            memory("test").to_string(),
            "Memory backend error: test"
        );
        assert_eq!(
            schema_validation("test").to_string(),
            "Schema validation error: test"
        );
        assert_eq!(
            permission("test").to_string(),
            "Permission denied: test"
        );
        assert_eq!(
            resource_limit("test").to_string(),
            "Resource limit exceeded: test"
        );
        assert_eq!(
            timeout(100).to_string(),
            "Timeout error: operation took longer than 100ms"
        );
        assert_eq!(
            config("test").to_string(),
            "Configuration error: test"
        );
        assert_eq!(
            internal("test").to_string(),
            "Internal error: test"
        );
    }
}
