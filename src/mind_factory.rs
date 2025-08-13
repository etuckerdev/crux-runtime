//! Mind Factory - Creates built-in minds from crux-core
//!
//! This module provides a factory for instantiating minds directly from crux-core
//! instead of loading them from compiled binaries.

use anyhow::Result;
use crux_apis::Mind;
use crux_core::llm_client::AiClient;
use crux_core::minds::registry::registry::MIND_REGISTRY;
use crux_core::openai_client::OpenAiClient;
use std::sync::Arc;

pub struct MindFactory {
    llm_client: Arc<dyn AiClient + Send + Sync>,
}

impl MindFactory {
    pub fn new() -> Result<Self> {
        // Create a default LLM client - in a real implementation this would be configurable
        let llm_client: Arc<dyn AiClient + Send + Sync> =
            Arc::new(OpenAiClient::new("".to_string()));

        Ok(Self { llm_client })
    }

    pub fn create_mind<PL: Send + Sync + std::fmt::Debug + Clone + Default + 'static>(
        &self,
        name: &str,
    ) -> Option<Box<dyn Mind<PL>>> {
        // For now, return None since the new registry uses a different trait
        // TODO: Integrate with new registry system that uses inventory
        None
    }

    pub fn list_available_minds<PL: Send + Sync + std::fmt::Debug + Clone + Default + 'static>(
        &self,
    ) -> Vec<String> {
        // Use the new registry to list minds
        if let Ok(registry) = MIND_REGISTRY.lock() {
            registry
                .list_minds()
                .iter()
                .map(|&s| s.to_string())
                .collect()
        } else {
            vec![]
        }
    }

    pub fn get_mind_description(&self, name: &str) -> Option<&'static str> {
        // Optionally, you can add a match for descriptions, or return a placeholder
        match name {
            "ArchitectureMind" => Some("Expert software architect specializing in system design patterns and code structure"),
            "CodeAssistant" => Some("AI assistant for code generation, review, and programming tasks"),
            "ResearchMind" => Some("Research and analyze cognitive architectures and experiments"),
            "MassiveResearchMind" => Some("Massive-scale research and reasoning mind"),
            _ => Some("No description available."),
        }
    }
}

impl Default for MindFactory {
    fn default() -> Self {
        Self::new().expect("Failed to create default MindFactory")
    }
}
