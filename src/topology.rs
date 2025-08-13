use crux_apis::MindError;

/// Topology module - Handles different execution patterns and routing strategies
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Topology types for mind execution patterns
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Topology {
    /// Circular processing for iterative refinement
    Torus,
    /// Non-orientable processing for creative/unconventional approaches
    #[serde(rename = "möbius")]
    Mobius,
    /// Linear processing pipelines
    Cylinder,
}

impl std::fmt::Display for Topology {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Topology::Torus => write!(f, "torus"),
            Topology::Mobius => write!(f, "möbius"),
            Topology::Cylinder => write!(f, "cylinder"),
        }
    }
}

impl std::str::FromStr for Topology {
    type Err = MindError;

    fn from_str(s: &str) -> Result<Self, MindError> {
        match s.to_lowercase().as_str() {
            "torus" => Ok(Topology::Torus),
            "möbius" | "mobius" => Ok(Topology::Mobius),
            "cylinder" => Ok(Topology::Cylinder),
            _ => Err(MindError::Unexpected(format!("Unknown topology: {}", s))),
        }
    }
}

/// Execution context for a specific topology
#[derive(Debug, Clone)]
pub struct TopologyContext {
    pub topology: Topology,
    pub execution_id: Uuid,
    pub iteration_count: usize,
    pub max_iterations: usize,
    pub convergence_threshold: Option<f64>,
    pub metadata: HashMap<String, serde_json::Value>,
}

impl TopologyContext {
    pub fn new(topology: Topology) -> Self {
        Self {
            topology: topology.clone(),
            execution_id: Uuid::new_v4(),
            iteration_count: 0,
            max_iterations: match topology {
                Topology::Torus => 10,   // Allow iterative refinement
                Topology::Mobius => 5,   // Creative exploration
                Topology::Cylinder => 1, // Linear execution
            },
            convergence_threshold: None,
            metadata: HashMap::new(),
        }
    }

    pub fn with_max_iterations(mut self, max_iterations: usize) -> Self {
        self.max_iterations = max_iterations;
        self
    }

    pub fn with_convergence_threshold(mut self, threshold: f64) -> Self {
        self.convergence_threshold = Some(threshold);
        self
    }

    pub fn increment_iteration(&mut self) {
        self.iteration_count += 1;
    }

    pub fn should_continue(&self) -> bool {
        self.iteration_count < self.max_iterations
    }

    pub fn set_metadata(&mut self, key: String, value: serde_json::Value) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&serde_json::Value> {
        self.metadata.get(key)
    }
}

/// Router for directing execution based on topology
#[derive(Debug)]
pub struct TopologyRouter {
    strategies: HashMap<Topology, Box<dyn TopologyStrategy + Send + Sync>>,
}

impl TopologyRouter {
    pub fn new() -> Self {
        let mut router = Self {
            strategies: HashMap::new(),
        };

        // Register default strategies
        router.register_strategy(Topology::Torus, Box::new(TorusStrategy));
        router.register_strategy(Topology::Mobius, Box::new(MobiusStrategy));
        router.register_strategy(Topology::Cylinder, Box::new(CylinderStrategy));

        router
    }

    pub fn register_strategy(
        &mut self,
        topology: Topology,
        strategy: Box<dyn TopologyStrategy + Send + Sync>,
    ) {
        self.strategies.insert(topology, strategy);
    }

    pub fn get_strategy(
        &self,
        topology: &Topology,
    ) -> Result<&(dyn TopologyStrategy + Send + Sync), MindError> {
        self.strategies
            .get(topology)
            .map(|s| s.as_ref())
            .ok_or_else(|| {
                MindError::Unexpected(format!("No strategy registered for topology: {}", topology))
            })
    }

    /// Suggest optimal topology for a given task type
    pub fn suggest_topology(&self, task_type: &str, complexity: TaskComplexity) -> Topology {
        match (task_type, complexity) {
            ("narrative_generation", TaskComplexity::High) => Topology::Mobius, // Creative
            ("code_analysis", _) => Topology::Cylinder,                         // Linear analysis
            ("iterative_refinement", _) => Topology::Torus,                     // Iterative
            ("creative_writing", _) => Topology::Mobius,                        // Non-linear
            ("data_processing", TaskComplexity::Low) => Topology::Cylinder,     // Straightforward
            (_, TaskComplexity::High) => Topology::Torus, // Complex tasks benefit from iteration
            _ => Topology::Cylinder,                      // Default to linear
        }
    }
}

impl Default for TopologyRouter {
    fn default() -> Self {
        Self::new()
    }
}

/// Task complexity levels for topology selection
#[derive(Debug, Clone, Copy)]
pub enum TaskComplexity {
    Low,
    Medium,
    High,
}

/// Strategy trait for topology-specific execution patterns
pub trait TopologyStrategy: std::fmt::Debug {
    /// Execute a task using this topology's pattern
    fn execute(
        &self,
        context: &mut TopologyContext,
        task: &dyn TopologyTask,
    ) -> Result<serde_json::Value, MindError>;

    /// Check if execution should continue (for iterative topologies)
    fn should_continue(
        &self,
        context: &TopologyContext,
        previous_results: &[serde_json::Value],
    ) -> bool;

    /// Post-process results based on topology characteristics
    fn post_process(
        &self,
        context: &TopologyContext,
        results: Vec<serde_json::Value>,
    ) -> Result<serde_json::Value, MindError>;
}

/// Task that can be executed within a topology
pub trait TopologyTask: std::fmt::Debug {
    fn execute(&self, input: &serde_json::Value) -> Result<serde_json::Value, MindError>;
    fn name(&self) -> &str;
}

/// Torus strategy - Iterative refinement with feedback loops
#[derive(Debug)]
pub struct TorusStrategy;

impl TopologyStrategy for TorusStrategy {
    fn execute(
        &self,
        context: &mut TopologyContext,
        task: &dyn TopologyTask,
    ) -> Result<serde_json::Value, MindError> {
        let mut results = Vec::new();
        let mut current_input = context
            .get_metadata("input")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        while context.should_continue() {
            let result = task.execute(&current_input)?;

            // In torus topology, output feeds back as input for refinement
            current_input = result.clone();
            results.push(result);

            context.increment_iteration();

            if !self.should_continue(context, &results) {
                break;
            }
        }

        self.post_process(context, results)
    }

    fn should_continue(
        &self,
        context: &TopologyContext,
        previous_results: &[serde_json::Value],
    ) -> bool {
        if !context.should_continue() {
            return false;
        }
        // Check for convergence if threshold is set
        if let Some(_threshold) = context.convergence_threshold {
            if previous_results.len() >= 2 {
                // Simple convergence check - could be more sophisticated
                let current = &previous_results[previous_results.len() - 1];
                let previous = &previous_results[previous_results.len() - 2];

                // For now, just check if they're identical (perfect convergence)
                return current != previous;
            }
        }

        true
    }

    fn post_process(
        &self,
        _context: &TopologyContext,
        results: Vec<serde_json::Value>,
    ) -> Result<serde_json::Value, MindError> {
        // Return the final refined result
        Ok(results
            .into_iter()
            .next_back()
            .unwrap_or(serde_json::Value::Null))
    }
}

/// Möbius strategy - Non-orientable, creative exploration
#[derive(Debug)]
pub struct MobiusStrategy;

impl TopologyStrategy for MobiusStrategy {
    fn execute(
        &self,
        context: &mut TopologyContext,
        task: &dyn TopologyTask,
    ) -> Result<serde_json::Value, MindError> {
        let mut results = Vec::new();
        let base_input = context
            .get_metadata("input")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        while context.should_continue() {
            // In Möbius topology, we explore different "perspectives" of the same input
            let perspective_input =
                self.apply_perspective_transform(context.iteration_count, &base_input);
            let result = task.execute(&perspective_input)?;
            results.push(result);

            context.increment_iteration();
        }

        self.post_process(context, results)
    }

    fn should_continue(
        &self,
        context: &TopologyContext,
        _previous_results: &[serde_json::Value],
    ) -> bool {
        context.should_continue()
    }

    fn post_process(
        &self,
        _context: &TopologyContext,
        results: Vec<serde_json::Value>,
    ) -> Result<serde_json::Value, MindError> {
        // Combine multiple perspectives into a unified result
        Ok(serde_json::json!({
            "perspectives": results,
            "synthesis": "Combined insights from multiple creative angles"
        }))
    }
}

impl MobiusStrategy {
    fn apply_perspective_transform(
        &self,
        iteration: usize,
        input: &serde_json::Value,
    ) -> serde_json::Value {
        // Apply different creative "twists" to the input based on iteration
        let mut transformed = input.clone();

        if let serde_json::Value::Object(ref mut obj) = transformed {
            obj.insert(
                "perspective_hint".to_string(),
                serde_json::Value::String(match iteration % 3 {
                    0 => "approach_creatively".to_string(),
                    1 => "challenge_assumptions".to_string(),
                    _ => "explore_unconventional".to_string(),
                }),
            );
        }

        transformed
    }
}

/// Cylinder strategy - Linear, straightforward execution
#[derive(Debug)]
pub struct CylinderStrategy;

impl TopologyStrategy for CylinderStrategy {
    fn execute(
        &self,
        context: &mut TopologyContext,
        task: &dyn TopologyTask,
    ) -> Result<serde_json::Value, MindError> {
        let input = context
            .get_metadata("input")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let result = task.execute(&input)?;
        context.increment_iteration();

        Ok(result)
    }

    fn should_continue(
        &self,
        _context: &TopologyContext,
        _previous_results: &[serde_json::Value],
    ) -> bool {
        false // Cylinder is always single-pass
    }

    fn post_process(
        &self,
        _context: &TopologyContext,
        mut results: Vec<serde_json::Value>,
    ) -> Result<serde_json::Value, MindError> {
        Ok(results.pop().unwrap_or(serde_json::Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestTask {
        name: String,
        counter: std::cell::RefCell<usize>,
    }

    impl TestTask {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                counter: std::cell::RefCell::new(0),
            }
        }
    }

    impl TopologyTask for TestTask {
        fn execute(&self, input: &serde_json::Value) -> Result<serde_json::Value, MindError> {
            let mut count = self.counter.borrow_mut();
            *count += 1;

            Ok(serde_json::json!({
                "task": self.name,
                "execution_count": *count,
                "input": input
            }))
        }

        fn name(&self) -> &str {
            &self.name
        }
    }

    #[test]
    fn test_topology_parsing() {
        assert_eq!("torus".parse::<Topology>().unwrap(), Topology::Torus);
        assert_eq!("möbius".parse::<Topology>().unwrap(), Topology::Mobius);
        assert_eq!("mobius".parse::<Topology>().unwrap(), Topology::Mobius);
        assert_eq!("cylinder".parse::<Topology>().unwrap(), Topology::Cylinder);
        assert!("invalid".parse::<Topology>().is_err());
    }

    #[test]
    fn test_topology_suggestions() {
        let router = TopologyRouter::new();

        assert_eq!(
            router.suggest_topology("narrative_generation", TaskComplexity::High),
            Topology::Mobius
        );

        assert_eq!(
            router.suggest_topology("code_analysis", TaskComplexity::Low),
            Topology::Cylinder
        );

        assert_eq!(
            router.suggest_topology("iterative_refinement", TaskComplexity::Medium),
            Topology::Torus
        );
    }

    #[test]
    fn test_cylinder_strategy() {
        let strategy = CylinderStrategy;
        let task = TestTask::new("test");
        let mut context = TopologyContext::new(Topology::Cylinder);
        context.set_metadata("input".to_string(), serde_json::json!({"test": "data"}));

        let result = strategy.execute(&mut context, &task).unwrap();

        assert_eq!(context.iteration_count, 1);
        assert_eq!(result["task"], "test");
        assert_eq!(result["execution_count"], 1);
    }
}
