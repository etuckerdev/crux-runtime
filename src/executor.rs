//! Executor module - Handles mind execution with topology awareness
use chrono::{DateTime, Utc};
use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use uuid::Uuid;
/* Removed unused import */
use crate::error::Result;
use crate::mind::MindStruct;
use crate::topology::{Topology, TopologyContext};

/// Execution context for a mind
#[derive(Debug)]
pub struct ExecutionContext {
    pub execution_id: Uuid,
    pub mind: MindStruct,
    pub input: serde_json::Value,
    pub topology_context: TopologyContext,
    pub metadata: HashMap<String, serde_json::Value>,
    pub started_at: DateTime<Utc>,
}

/// Result of mind execution
#[derive(Debug)]
pub struct ExecutionResult {
    pub execution_id: Uuid,
    pub output: serde_json::Value,
    pub topology_context: TopologyContext,
    pub metadata: HashMap<String, serde_json::Value>,
    pub completed_at: DateTime<Utc>,
    pub execution_time_ms: u64,
}

/// Executor for running minds
#[derive(Debug)]
pub struct Executor;

impl Executor {
    pub fn new() -> Self {
        Self
    }

    /// Execute a mind with given input
    pub async fn execute(
        &self,
        mind: MindStruct,
        input: serde_json::Value,
        topology: Option<Topology>,
    ) -> Result<ExecutionResult> {
        let execution_id = Uuid::new_v4();
        let started_at = Utc::now();

        // Determine topology
        let selected_topology = topology
            .or_else(|| mind.manifest.topology.first().cloned())
            .unwrap_or(Topology::Cylinder);

        // Create topology context
        let mut topology_context = TopologyContext::new(selected_topology);
        topology_context.set_metadata("input".to_string(), input.clone());

        // Create execution context
        let context = ExecutionContext {
            execution_id,
            mind,
            input,
            topology_context,
            metadata: HashMap::new(),
            started_at,
        };

        // Get the dynamic library path from the manifest or use a default
        let lib_filename = context
            .mind
            .manifest
            .dynamic_library
            .as_deref()
            .unwrap_or("libsimple_narrative.so");

        let lib_path = context
            .mind
            .path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join(lib_filename);

        println!("[FFI] Loading dynamic library: {}", lib_path.display());

        // Try to load the library and execute the function
        let result = unsafe {
            match Library::new(&lib_path) {
                Ok(lib) => {
                    // Load the function using the tool name from the manifest
                    let symbol_name = context.mind.manifest.tool.name.as_bytes();
                    match lib.get::<Symbol<unsafe extern "C" fn(*const c_char) -> *mut c_char>>(
                        symbol_name,
                    ) {
                        Ok(generate_fn) => {
                            // Convert input to JSON string
                            let input_json = serde_json::to_string(&context.input)
                                .unwrap_or_else(|_| "{}".to_string());
                            let input_c_string = CString::new(input_json).unwrap();
                            // Call the function
                            let result_ptr = generate_fn(input_c_string.as_ptr());
                            let result_str = if !result_ptr.is_null() {
                                let result_cstr = CStr::from_ptr(result_ptr);
                                result_cstr.to_str().unwrap_or("{}")
                            } else {
                                "{}"
                            };
                            // Parse the JSON result
                            match serde_json::from_str::<serde_json::Value>(result_str) {
                                Ok(json_value) => json_value,
                                Err(e) => serde_json::json!({
                                    "error": format!("Failed to parse FFI result as JSON: {}", e),
                                    "raw_result": result_str
                                }),
                            }
                        }
                        Err(e) => serde_json::json!({
                            "error": format!("Failed to find symbol: {}", e)
                        }),
                    }
                }
                Err(e) => serde_json::json!({
                    "error": format!("Failed to load library: {}", e)
                }),
            }
        };

        let output = result;
        let completed_at = Utc::now();
        let execution_time_ms = (completed_at - started_at).num_milliseconds() as u64;

        Ok(ExecutionResult {
            execution_id,
            output,
            topology_context: context.topology_context,
            metadata: context.metadata,
            completed_at,
            execution_time_ms,
        })
    }
}

impl Default for Executor {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::{MindManifest, MindTool};

    use crate::topology::Topology;
    use tempfile::tempdir;
    fn create_test_mind(dir: &std::path::Path) -> crate::mind::MindStruct {
        let manifest = MindManifest {
            name: "test-mind".to_string(),
            description: "A test mind".to_string(),
            permission: vec![],
            tool: MindTool {
                name: "test_tool".to_string(),
                input: serde_json::json!({}),
                output: serde_json::json!({}),
            },
            topology: vec![Topology::Cylinder],
            cogs_dependencies: vec![],
            downstream_minds: vec![],
            version: "1.0.0".to_string(),
            dynamic_library: Some("libmock_lib.so".to_string()),
            usage: None,
        };

        crate::mind::MindStruct {
            manifest,
            path: dir.join("test-mind.mind.json"),
            loaded_at: Utc::now(),
            id: Uuid::new_v4(),
        }
    }

    #[tokio::test]
    async fn test_executor_execute() {
        let dir = tempdir().unwrap();
        let mind = create_test_mind(dir.path());
        let executor = Executor::new();
        let input = serde_json::json!({"input": "test"});

        let result = executor.execute(mind, input, None).await.unwrap();

        assert!(result.output.is_object());
        let output_obj = result.output.as_object().unwrap();
        assert!(output_obj.contains_key("output"));
        let inner_output = output_obj.get("output").unwrap().as_object().unwrap();
        assert_eq!(inner_output.get("input").unwrap().as_str().unwrap(), "test");
    }
}
