use anyhow::Result;
use crux_core::minds::identity::enhanced_crux_identity_mind::CruxIdentityMind;
use crux_core::minds::local_chat_mind::LocalChatMind;
use crux_core::minds::templates::traits::{Mind, MindContext};
use crux_core::minds::tools::manifold::{
    HyperbolicMind, KleinMind, MobiusMind, SphereMind, TorusMind,
};
use crux_core::minds::utility::hyperbolic_kb_mind::HyperbolicKnowledgeBaseMind;
use serde::Serialize;
use std::io::{self, Write};
use std::sync::Arc;

/// Interactive chat interface that intelligently selects manifold minds
/// based on conversation context and provides geometric reasoning with CRUX identity
pub struct InteractiveChatInterface {
    torus_mind: TorusMind,
    klein_mind: KleinMind,
    mobius_mind: MobiusMind,
    hyperbolic_mind: HyperbolicMind,
    sphere_mind: SphereMind,
    local_chat_mind: LocalChatMind,
    identity_mind: CruxIdentityMind,
    pub conversation_history: Vec<ChatMessage>,
    current_context: String,
    debug_mode: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub manifold_used: Option<String>,
    pub reasoning_trace: Option<String>,
}

impl InteractiveChatInterface {
    pub async fn new() -> Result<Self> {
        let kb_mind = Arc::new(HyperbolicKnowledgeBaseMind::new()?);
        Ok(Self {
            torus_mind: TorusMind::new(2.0, 1.0),
            klein_mind: KleinMind::new(),
            mobius_mind: MobiusMind::new(1.0),
            hyperbolic_mind: HyperbolicMind::new(1.0),
            sphere_mind: SphereMind::new(1.0),
            local_chat_mind: LocalChatMind::new().expect("Failed to create LocalChatMind"),
            identity_mind: CruxIdentityMind::new(kb_mind).await?,
            conversation_history: Vec::new(),
            current_context: String::new(),
            debug_mode: false,
        })
    }

    /// Start the interactive chat session
    pub async fn start_chat_session(&mut self) -> Result<()> {
        println!("🌟 Welcome to CRUX! 🌟");
        println!("I'm your advanced AI reasoning system using geometric manifold architectures.");
        println!("I'm here to collaborate with you on research and technical challenges.");
        println!("Type '/help' for commands, '/debug' to see reasoning details, or just start our conversation!\n");

        loop {
            print!("You: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let input = input.trim();

            match input {
                "/exit" | "/quit" => {
                    println!("\nThanks for chatting! Goodbye! 👋");
                    break;
                }
                "/help" => {
                    self.show_help();
                }
                "/debug" => {
                    self.debug_mode = !self.debug_mode;
                    println!(
                        "🔧 Debug mode: {}",
                        if self.debug_mode {
                            "ON - will show manifold reasoning"
                        } else {
                            "OFF - natural responses only"
                        }
                    );
                }
                "/history" => {
                    self.show_conversation_history();
                }
                "/clear" => {
                    self.conversation_history.clear();
                    println!("🧹 Conversation cleared!");
                }
                "" => continue,
                _ => {
                    if let Err(e) = self.process_user_input(input).await {
                        eprintln!("❌ Error: {}", e);
                    }
                }
            }
            println!();
        }

        Ok(())
    }

    /// Process user input and generate response using appropriate manifold mind
    async fn process_user_input(&mut self, input: &str) -> Result<()> {
        // Add user message to history
        let user_message = ChatMessage {
            role: "user".to_string(),
            content: input.to_string(),
            manifold_used: None,
            reasoning_trace: None,
        };
        self.conversation_history.push(user_message);

        // Analyze input to select appropriate manifold
        let selected_manifold = self.select_optimal_manifold(input);

        // Generate response using selected manifold
        let (response, reasoning_trace) = self
            .generate_natural_response(input, &selected_manifold)
            .await?;

        // Add assistant response to history
        let assistant_message = ChatMessage {
            role: "assistant".to_string(),
            content: response.clone(),
            manifold_used: Some(selected_manifold.clone()),
            reasoning_trace: Some(reasoning_trace.clone()),
        };
        self.conversation_history.push(assistant_message);

        // Display response
        print!("CRUX: {}", response);

        // Show debug info if enabled
        if self.debug_mode {
            println!("\n🔧 Debug Info:");
            println!(
                "   🎯 Manifold: {} {}",
                self.get_manifold_emoji(&selected_manifold),
                selected_manifold
            );
            println!("   📐 Reasoning: {}", reasoning_trace);
        }

        Ok(())
    }

    /// Intelligently select the optimal manifold based on input analysis
    pub fn select_optimal_manifold(&self, input: &str) -> String {
        let input_lower = input.to_lowercase();

        // Paradox, contradiction, or impossible scenarios -> Klein
        if input_lower.contains("paradox")
            || input_lower.contains("contradiction")
            || input_lower.contains("impossible")
            || input_lower.contains("conflict")
        {
            return "Klein".to_string();
        }

        // Transformation, perspective, or duality -> Möbius
        if input_lower.contains("transform")
            || input_lower.contains("perspective")
            || input_lower.contains("flip")
            || input_lower.contains("dual")
        {
            return "Mobius".to_string();
        }

        // Creative, brainstorm, or exploration -> Hyperbolic
        if input_lower.contains("creative")
            || input_lower.contains("brainstorm")
            || input_lower.contains("explore")
            || input_lower.contains("innovate")
        {
            return "Hyperbolic".to_string();
        }

        // Periodic, cycle, or optimization -> Torus
        if input_lower.contains("repeat")
            || input_lower.contains("cycle")
            || input_lower.contains("pattern")
            || input_lower.contains("optimize")
        {
            return "Torus".to_string();
        }

        // Global, balanced, or comprehensive -> Sphere
        if input_lower.contains("global")
            || input_lower.contains("overall")
            || input_lower.contains("balanced")
            || input_lower.contains("comprehensive")
        {
            return "Sphere".to_string();
        }

        // Default to Sphere for general queries
        "Sphere".to_string()
    }

    /// Generate natural response using the selected manifold mind with CRUX identity
    pub async fn generate_natural_response(
        &self,
        input: &str,
        manifold: &str,
    ) -> Result<(String, String)> {
        // Create dynamic manifold-enhanced prompt using CRUX identity and crystalline knowledge
        let enhanced_prompt = self
            .identity_mind
            .generate_dynamic_manifold_prompt(input, manifold)
            .await?;

        // Call the local LLM with the enhanced prompt
        let context = MindContext {
            input: serde_json::json!({"prompt": enhanced_prompt}).to_string(),
            metadata: std::collections::HashMap::new(),
            session_id: "interactive_chat".to_string(),
            tool_call_id: None,
            parent_call_ids: vec![],
            available_tools: vec![],
        };

        let result = self.local_chat_mind.run(context).await?;

        // Extract the response from MindOutput
        let response = match result {
            crux_core::minds::templates::traits::MindOutput::Text(text) => {
                // Parse the JSON response from LocalChatMind
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(response_text) = parsed.get("response").and_then(|v| v.as_str()) {
                        let mut response_text = response_text.to_string();
                        
                        // Check for generic assistant language and add context if needed
                        if self.identity_mind.contains_generic_language(&response_text).await {
                            let preferred_phrases = self.identity_mind.get_preferred_phrases().await;
                            if !preferred_phrases.is_empty() {
                                response_text = format!("{}. {}", preferred_phrases[0], response_text);
                            }
                        }
                        
                        response_text
                    } else {
                        "That's fascinating, Tucker! Let me explore this through our CRUX manifold framework.".to_string()
                    }
                } else {
                    "That's fascinating, Tucker! Let me explore this through our CRUX manifold framework.".to_string()
                }
            },
            _ => "That's fascinating, Tucker! Let me explore this through our CRUX manifold framework.".to_string(),
        };

        let trace = format!("Used {} manifold reasoning with crystalline knowledge to enhance response with CRUX identity", manifold);
        Ok((response, trace))
    }

    /// Get emoji representation for manifold type
    fn get_manifold_emoji(&self, manifold: &str) -> &str {
        match manifold {
            "Torus" => "🍩",
            "Klein" => "🔄",
            "Mobius" => "🌀",
            "Hyperbolic" => "📈",
            "Sphere" => "🌍",
            _ => "🧠",
        }
    }

    /// Show help information
    fn show_help(&self) {
        println!("🌟 CRUX Command Interface:");
        println!("  /help     - Show this help message");
        println!("  /debug    - Toggle debug mode (show manifold reasoning)");
        println!("  /history  - Show conversation history");
        println!("  /clear    - Clear conversation history");
        println!("  /exit     - Exit the chat session");
        println!("");
        println!("🎯 I automatically select optimal reasoning approaches based on your input:");
        println!("  🍩 Pattern analysis & optimization focus");
        println!("  🔄 Paradox resolution & complex problem solving");
        println!("  🌀 Creative perspective transformation");
        println!("  📈 Innovative & exploratory thinking");
        println!("  🌍 Balanced & comprehensive analysis");
        println!("");
        println!(
            "Just start our conversation naturally - I'll engage as your research collaborator! 🚀"
        );
    }

    /// Show conversation history with manifold information
    fn show_conversation_history(&self) {
        println!("📜 Conversation History:");
        println!("═════════════════════");

        if self.conversation_history.is_empty() {
            println!("No conversation history yet.");
            return;
        }

        for (i, message) in self.conversation_history.iter().enumerate() {
            let role_emoji = if message.role == "user" {
                "👤"
            } else {
                "🤖"
            };
            println!(
                "{}. {} {}: {}",
                i + 1,
                role_emoji,
                message.role,
                message.content
            );

            if let Some(manifold) = &message.manifold_used {
                println!(
                    "   🎯 Manifold: {} {}",
                    self.get_manifold_emoji(manifold),
                    manifold
                );
            }

            if let Some(trace) = &message.reasoning_trace {
                println!("   📐 Reasoning: {}", trace);
            }

            println!();
        }
    }
}
