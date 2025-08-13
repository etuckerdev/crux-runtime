//! CRUX Runtime Library
//!
//! Provides runtime orchestration, memory management, and execution environment
//! for the CRUX cognitive AI framework with optional manifold awareness.

pub mod error;
pub mod memory;
pub mod runtime;
pub mod pipeline;
pub mod executor;
pub mod model_manager;
pub mod persistence;
pub mod task_queue;
pub mod tracer;
pub mod analytics;
pub mod dashboard;
pub mod load_balancer;
pub mod scaler;
pub mod alerter;
pub mod auth;
pub mod topology;
pub mod ws;
pub mod api;
pub mod cog;
pub mod cogs;
pub mod mind;
pub mod kubernetes;


// Re-export commonly used types
pub use error::{CruxError, Result};
pub use memory::{ExecutionContext, MemoryBackend, MemoryManager, SledMemoryBackend};
pub use runtime::CruxRuntime;

#[cfg(feature = "manifold-engine")]
pub use memory::QuantumMemoryInsights;
