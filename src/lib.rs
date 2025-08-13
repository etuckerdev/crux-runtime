//! CRUX Runtime Library
//!
//! Provides runtime orchestration, memory management, and execution environment
//! for the CRUX cognitive AI framework with optional manifold awareness.

pub mod alerter;
pub mod analytics;
pub mod api;
pub mod auth;
pub mod cog;
pub mod cogs;
pub mod dashboard;
pub mod error;
pub mod executor;
pub mod kubernetes;
pub mod load_balancer;
pub mod memory;
pub mod mind;
pub mod model_manager;
pub mod persistence;
pub mod pipeline;
pub mod runtime;
pub mod scaler;
pub mod task_queue;
pub mod topology;
pub mod tracer;
pub mod ws;

// Re-export commonly used types
pub use error::{CruxError, Result};
pub use memory::{ExecutionContext, MemoryBackend, MemoryManager, SledMemoryBackend};
pub use runtime::CruxRuntime;

#[cfg(feature = "manifold-engine")]
pub use memory::QuantumMemoryInsights;
