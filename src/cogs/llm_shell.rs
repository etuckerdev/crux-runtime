use anyhow::Result;
use async_trait::async_trait;
use crux_apis::{Context, Mind, Voice};
use crux_apis::{MindError, MindResult};
use crux_core::plugin_loader::PluginLoader;
use crux_core::schema_validator::SchemaValidator;
use serde_json::Value;
use std::fmt;
use std::io::{self, Write}; // Corrected import path

#[derive(Default, Clone)]
pub struct LlmShell;

impl fmt::Debug for LlmShell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LlmShell").finish()
    }
}

#[async_trait]
impl Mind<PluginLoader<SchemaValidator>> for LlmShell {
    fn name(&self) -> &str {
        "llm_shell"
    }

    fn voice(&self) -> Voice {
        Voice::default()
    }

    fn box_clone(&self) -> Box<dyn Mind<PluginLoader<SchemaValidator>>> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    async fn run(
        &mut self,
        context: &mut Context<PluginLoader<SchemaValidator>>,
    ) -> MindResult<crux_apis::MindOutput> {
        println!("Welcome to the Crux Chat! Type 'exit' to quit.");
        loop {
            print!("> ");
            io::stdout()
                .flush()
                .map_err(|e| MindError::Unexpected(e.to_string()))?;

            let mut user_input = String::new();
            io::stdin()
                .read_line(&mut user_input)
                .map_err(|e| MindError::Unexpected(e.to_string()))?;
            let user_input = user_input.trim();

            if user_input == "exit" {
                break;
            }

            let response = self
                .orchestrate_pipeline(user_input, context)
                .await
                .map_err(|e| MindError::Unexpected(e.to_string()))?;
            match response {
                crux_apis::MindOutput::Text(ref s) => println!("{}", s),
                _ => println!("{:?}", response),
            }
        }

        Ok(crux_apis::MindOutput::Text(
            "Chat session ended.".to_string(),
        ))
    }
}

impl LlmShell {
    async fn orchestrate_pipeline(
        &self,
        input: &str,
        context: &mut Context<PluginLoader<SchemaValidator>>,
    ) -> Result<crux_apis::MindOutput> {
        // 1. Analyze Query
        let query_analyzer_arc = context
            .load_mind_on_demand("query_analyzer")
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let mut query_analyzer = (*query_analyzer_arc).box_clone();
        let analysis_input = serde_json::json!({ "query": input });
        context.set_input_json(analysis_input)?;
        let analysis_output = query_analyzer.run(context).await?;
        let analysis_str = match analysis_output {
            crux_apis::MindOutput::Text(ref s) => s,
            _ => return Err(anyhow::anyhow!("Non-text output from query_analyzer")),
        };
        let analysis_json: Value = serde_json::from_str(analysis_str)?;
        let intent = analysis_json
            .get("intent")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");

        // 2. Reason
        let logical_reasoner_arc = context
            .load_mind_on_demand("logical_reasoner")
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let mut logical_reasoner = (*logical_reasoner_arc).box_clone();
        let reasoner_input = serde_json::json!({ "intent": intent, "query": input });
        context.set_input_json(reasoner_input)?;
        let reasoner_output = logical_reasoner.run(context).await?;
        let reasoner_str = match reasoner_output {
            crux_apis::MindOutput::Text(ref s) => s,
            _ => return Err(anyhow::anyhow!("Non-text output from logical_reasoner")),
        };
        let reasoner_json: Value = serde_json::from_str(reasoner_str)?;
        let reasoning_steps = reasoner_json
            .get("steps")
            .unwrap_or(&Value::Null)
            .to_string();

        // 3. Compose Response
        let response_composer_arc = context
            .load_mind_on_demand("response_composer")
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let mut response_composer = (*response_composer_arc).box_clone();
        let composer_input = serde_json::json!({ "reasoning": reasoning_steps, "query": input });
        context.set_input_json(composer_input)?;
        let composer_output = response_composer.run(context).await?;
        Ok(composer_output)
    }
}
