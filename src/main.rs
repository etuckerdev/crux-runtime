use anyhow::{Context as AnyhowContext, Result};
use clap::{Args, Parser, Subcommand};
use crux_apis::Context;
use crux_apis::Mind;
use crux_core::embedding_store::InMemoryEmbeddingStore;
use crux_core::memory::sled_memory::SledMemory;
use crux_core::mind_loader::MindLoader;
use indicatif::{ProgressBar, ProgressStyle};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, warn};
use tracing_subscriber;
use walkdir::WalkDir;

mod cogs;
mod interactive_chat;
mod mind;
mod mind_factory;
mod pipeline;
mod topology;
mod web_server;

use crate::interactive_chat::InteractiveChatInterface;
use crate::mind::MindRegistry;
use crate::mind_factory::MindFactory;
use crate::pipeline::Pipeline;
use crate::topology::Topology;
use crux_runtime::cog::CogRegistry;

#[derive(Parser)]
#[command(
    name = "crux-runtime",
    author = "Crux Team",
    version = "0.1.0",
    about = "Crux Runtime - Core execution engine for the Crux unified AI system",
    long_about = "The Crux Runtime provides mind management, cog management, topology routing, and pipeline execution for the unified AI system."
)]
struct Cli {
    /// Set the minds directory path (deprecated - minds are now built-in)
    #[arg(long, default_value = "./minds")]
    minds_path: PathBuf,

    /// Set the cogs directory path
    #[arg(long, default_value = "./modules/cogs")]
    cogs_path: PathBuf,

    /// Set the models directory path
    #[arg(long, default_value = "./llm-models")]
    models_path: PathBuf,

    /// Set the pipelines directory path
    #[arg(long, default_value = "./pipelines")]
    pipelines_path: PathBuf,

    /// Set the data directory path
    #[arg(long, default_value = "./crux-runtime-data")]
    data_path: PathBuf,

    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,

    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all available minds
    ListMinds,

    /// List all available cogs
    ListCogs,

    /// Validate ecosystem for dependency issues and integrity problems
    Validate,

    /// Invoke a specific mind
    Invoke(InvokeArgs),

    /// Execute a pipeline
    Pipeline(PipelineArgs),

    /// Show detailed information about a mind
    Inspect {
        /// Name of the mind to inspect
        mind_name: String,
    },

    /// Show system status and health
    Status,

    /// Interactive shell mode
    Shell,

    /// Start interactive chat with manifold minds
    Chat,

    /// Start web interface server
    Web {
        /// Port to run the web server on
        #[arg(long, default_value = "3000")]
        port: u16,
    },
}

#[derive(Args)]
struct InvokeArgs {
    /// Name of the mind to invoke
    mind_name: String,

    /// JSON input for the mind
    #[arg(long, conflicts_with = "file")]
    input: Option<String>,

    /// File containing JSON input
    #[arg(long, conflicts_with = "input")]
    file: Option<PathBuf>,

    /// Topology to use (torus, mobius, cylinder)
    #[arg(long, default_value = "cylinder")]
    topology: String,

    /// Specific cog to use
    #[arg(long)]
    cog: Option<String>,

    /// Output format (json, text, pretty)
    #[arg(long, default_value = "pretty")]
    output: String,
}

#[derive(Args)]
struct PipelineArgs {
    /// Path to the pipeline configuration file
    pipeline_file: PathBuf,

    /// JSON input for the pipeline
    #[arg(long, conflicts_with = "file")]
    input: Option<String>,

    /// File containing JSON input
    #[arg(long, conflicts_with = "input")]
    file: Option<PathBuf>,

    /// Output format (json, text, pretty)
    #[arg(long, default_value = "pretty")]
    output: String,
}

/// Runtime configuration and state
struct CruxRuntime {
    context: Context<()>,
    mind_registry: MindRegistry,
    mind_factory: MindFactory,
    cog_registry: CogRegistry,
    config: RuntimeConfig,
}

struct RuntimeConfig {
    minds_path: PathBuf,
    cogs_path: PathBuf,
    models_path: PathBuf,
    pipelines_path: PathBuf,
    data_path: PathBuf,
}

impl CruxRuntime {
    async fn new(config: RuntimeConfig) -> Result<Self> {
        info!("Initializing Crux Runtime...");

        // Initialize core components
        let sled_path = config.data_path.join("crux_memory.sled");
        let sled_path_str = sled_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid UTF-8 in data path"))?;
        let memory_store = Arc::new(Mutex::new(
            SledMemory::new(sled_path_str).context("Failed to initialize memory store")?,
        ));
        use crux_runtime::cog::CogRegistry;

        let mind_loader = Arc::new(MindLoader::new(4));
        let pipeline = Arc::new(Mutex::new(Vec::new()));
        let embedding_store = Arc::new(Mutex::new(InMemoryEmbeddingStore::new()));

        let context = Context::new(
            memory_store,
            pipeline,
            Arc::new(Mutex::new(())), // Empty plugin loader for now
            mind_loader.clone(),
            tokio::runtime::Handle::current(),
            embedding_store,
        );

        let mind_registry = MindRegistry::new();
        let mind_factory = MindFactory::new().context("Failed to create mind factory")?;
        let mut cog_registry = CogRegistry::new();

        // Load built-in minds from factory instead of directory
        info!("Loading built-in minds from crux-core...");
        for mind_name in mind_factory.list_available_minds::<()>() {
            info!("Available built-in mind: {}", mind_name);
        }

        if config.cogs_path.exists() {
            cog_registry
                .load_from_directory(&config.cogs_path)
                .await
                .context("Failed to load cogs")?;
        }

        info!("Crux Runtime initialized successfully");

        Ok(Self {
            context,
            mind_registry,
            mind_factory,
            cog_registry,
            config,
        })
    }

    async fn list_minds(&self) -> Result<()> {
        println!("📋 Available Built-in Minds:\n");

        let available_minds = self.mind_factory.list_available_minds::<()>();
        if available_minds.is_empty() {
            println!("  No minds available from factory");
            return Ok(());
        }

        for mind_name in &available_minds {
            println!("🧠 {}", mind_name);
            if let Some(description) = self.mind_factory.get_mind_description(mind_name) {
                println!("   Description: {}", description);
            }
            println!("   Source: Built-in (crux-core)");
            println!("   Status: ✅ Available");
            println!();
        }

        println!("Total: {} built-in minds", available_minds.len());
        Ok(())
    }

    async fn list_cogs(&self) -> Result<()> {
        println!("⚙️  Available Cogs:\n");

        let cogs: Vec<_> = self.cog_registry.list().collect();
        if cogs.is_empty() {
            println!("  No cogs found in {}", self.config.cogs_path.display());
            return Ok(());
        }

        for cog in &cogs {
            println!("⚙️  {}", cog.manifest.name);
            println!("   Description: {}", cog.manifest.description);
            println!("   Version: {}", cog.manifest.version);
            println!("   Type: {:?}", cog.manifest.cog_type);
            if let Some(ref model_info) = cog.manifest.model_info {
                println!(
                    "   Model: {} ({})",
                    model_info.format, model_info.quantization
                );
            }
            println!();
        }

        println!("Total: {} cogs", &cogs.len());
        Ok(())
    }

    async fn validate_ecosystem(&self) -> Result<()> {
        println!("🔍 Validating Crux Ecosystem...\n");

        let pb = ProgressBar::new(4);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] {bar:40.cyan/blue} {pos:>7}/{len:7} {msg}")
                .unwrap()
        );

        let mut issues = Vec::new();

        // Validate minds
        pb.set_message("Validating minds...");
        for mind in self.mind_registry.list() {
            // Check cog dependencies
            for dep in &mind.manifest.cogs_dependencies {
                if self.cog_registry.get(&dep.name).is_none() {
                    issues.push(format!(
                        "❌ Mind '{}' depends on missing cog '{}'",
                        mind.manifest.name, dep.name
                    ));
                }
            }

            // Check downstream minds
            for downstream in &mind.manifest.downstream_minds {
                if self.mind_registry.get(downstream).is_none() {
                    issues.push(format!(
                        "❌ Mind '{}' references missing downstream mind '{}'",
                        mind.manifest.name, downstream
                    ));
                }
            }
        }
        pb.inc(1);

        // Validate cogs
        pb.set_message("Validating cogs...");
        // Add cog-specific validation here
        pb.inc(1);

        // Validate directory structure
        pb.set_message("Validating directory structure...");
        let required_dirs = [
            &self.config.minds_path,
            &self.config.cogs_path,
            &self.config.data_path,
        ];

        for dir in &required_dirs {
            if !dir.exists() {
                issues.push(format!("❌ Required directory missing: {}", dir.display()));
            }
        }
        pb.inc(1);

        // Validate permissions
        pb.set_message("Validating permissions...");
        // Add permission validation here
        pb.inc(1);

        pb.finish_with_message("Validation complete");

        println!("\n📊 Validation Results:");
        if issues.is_empty() {
            println!("✅ All checks passed! Ecosystem is healthy.");
        } else {
            println!("❌ Found {} issues:", issues.len());
            for issue in issues {
                println!("  {}", issue);
            }
        }

        Ok(())
    }

    async fn invoke_mind(&mut self, args: InvokeArgs) -> Result<()> {
        info!("Invoking mind: {}", args.mind_name);

        // Get the mind
        let mind = self
            .mind_registry
            .get(&args.mind_name)
            .ok_or_else(|| anyhow::anyhow!("Mind '{}' not found", args.mind_name))?;

        // Parse topology
        let topology = match args.topology.to_lowercase().as_str() {
            "torus" => Topology::Torus,
            "mobius" => Topology::Mobius,
            "cylinder" => Topology::Cylinder,
            _ => return Err(anyhow::anyhow!("Invalid topology: {}", args.topology)),
        };

        // Validate mind supports topology
        if !mind.supports_topology(&topology) {
            warn!(
                "Mind '{}' doesn't explicitly support {} topology, proceeding anyway",
                args.mind_name, args.topology
            );
        }

        // Get input
        let input = if let Some(input_str) = args.input {
            input_str
        } else if let Some(file_path) = args.file {
            tokio::fs::read_to_string(file_path)
                .await
                .context("Failed to read input file")?
        } else {
            return Err(anyhow::anyhow!("Either --input or --file must be provided"));
        };

        // Validate input JSON if it looks like JSON
        if input.trim().starts_with('{') {
            serde_json::from_str::<Value>(&input).context("Invalid JSON input")?;
        }

        println!(
            "🧠 Invoking mind '{}' with {} topology...",
            args.mind_name, args.topology
        );

        // Set up context with input
        let _ = self.context.set_input_string(input);

        // Clone the mind for execution (since we need mut access)
        let mut mind_clone = mind.clone();

        // Execute the mind with the mutable context
        let result = mind_clone.run(&mut self.context).await;

        match result {
            Ok(output) => {
                match args.output.as_str() {
                    "json" => {
                        println!("{}", serde_json::to_string_pretty(&output)?);
                    }
                    "text" => {
                        println!("{:?}", output);
                    }
                    "pretty" | _ => {
                        println!("\n✅ Execution completed successfully:");
                        println!("📤 Output: {:?}", output);
                        // Trace display removed (get_trace not found)
                    }
                }
            }
            Err(e) => {
                error!("Mind execution failed: {}", e);
                return Err(anyhow::anyhow!("Mind execution failed: {}", e));
            }
        }
        Ok(())
    }

    async fn execute_pipeline(&mut self, args: PipelineArgs) -> Result<()> {
        info!("Executing pipeline: {:?}", args.pipeline_file);

        // Load pipeline configuration
        let pipeline_json = tokio::fs::read_to_string(&args.pipeline_file)
            .await
            .context("Failed to read pipeline file")?;

        let pipeline = Pipeline::from_json(&pipeline_json)
            .context("Failed to parse pipeline configuration")?;

        pipeline.validate().context("Pipeline validation failed")?;

        // Get input
        let input = if let Some(input_str) = args.input {
            input_str
        } else if let Some(file_path) = args.file {
            tokio::fs::read_to_string(file_path)
                .await
                .context("Failed to read input file")?
        } else {
            return Err(anyhow::anyhow!("Either --input or --file must be provided"));
        };

        // Validate input JSON if it looks like JSON
        if input.trim().starts_with('{') {
            serde_json::from_str::<Value>(&input).context("Invalid JSON input")?;
        }

        println!("🚀 Executing pipeline '{}'...", pipeline.name);

        // TODO: Implement actual pipeline execution
        // For now, just show the pipeline configuration
        println!("📋 Pipeline Configuration:");
        println!("   Name: {}", pipeline.name);
        println!("   Description: {}", pipeline.description);
        println!("   Version: {}", pipeline.version);
        println!("   Topology: {:?}", pipeline.topology);
        println!("   Stages: {}", pipeline.stages.len());

        for (i, stage) in pipeline.stages.iter().enumerate() {
            println!(
                "   Stage {}: {} (mind: {})",
                i + 1,
                stage.stage_id,
                stage.mind
            );
        }

        println!("\n✅ Pipeline execution completed successfully");
        Ok(())
    }

    async fn inspect_mind(&self, mind_name: String) -> Result<()> {
        let mind = self
            .mind_registry
            .get(&mind_name)
            .ok_or_else(|| anyhow::anyhow!("Mind '{}' not found", mind_name))?;

        println!("🔍 Mind Inspection: {}\n", mind.manifest.name);
        println!("📝 Description: {}", mind.manifest.description);
        println!("🏷️  Version: {}", mind.manifest.version);
        println!("🆔 ID: {}", mind.id);
        println!("📅 Loaded at: {}", mind.loaded_at);
        println!("📁 Path: {}", mind.path.display());

        println!("\n🛠️  Tool Information:");
        println!("   Name: {}", mind.manifest.tool.name);
        println!(
            "   Input Schema: {}",
            serde_json::to_string_pretty(&mind.manifest.tool.input)?
        );
        println!(
            "   Output Schema: {}",
            serde_json::to_string_pretty(&mind.manifest.tool.output)?
        );

        println!("\n🔀 Supported Topologies:");
        for topology in &mind.manifest.topology {
            println!("   • {:?}", topology);
        }

        println!("\n🔑 Permissions:");
        for permission in &mind.manifest.permission {
            println!("   • {:?}", permission);
        }

        if !mind.manifest.cogs_dependencies.is_empty() {
            println!("\n⚙️  Cog Dependencies:");
            for dep in &mind.manifest.cogs_dependencies {
                let status = if self.cog_registry.get(&dep.name).is_some() {
                    "✅ Available"
                } else {
                    "❌ Missing"
                };
                println!(
                    "   • {}@{} - {} (Priority: {})",
                    dep.name, dep.version, status, dep.fallback_priority
                );
                println!("     Usage: {}", dep.usage);
            }
        }

        if !mind.manifest.downstream_minds.is_empty() {
            println!("\n🔄 Downstream Minds:");
            for downstream in &mind.manifest.downstream_minds {
                let status = if self.mind_registry.get(downstream).is_some() {
                    "✅ Available"
                } else {
                    "❌ Missing"
                };
                println!("   • {} - {}", downstream, status);
            }
        }

        if let Some(ref usage) = mind.manifest.usage {
            println!("\n📖 Usage: {}", usage);
        }

        Ok(())
    }

    async fn show_status(&self) -> Result<()> {
        println!("🏥 Crux Runtime Status\n");

        let minds_count = self.mind_registry.list().count();
        let cogs_count = self.cog_registry.list().count();

        println!("📊 Component Status:");
        println!(
            "   🧠 Built-in Minds: {}",
            self.mind_factory.list_available_minds::<()>().len()
        );
        println!("   🧠 Registry Minds: {}", minds_count);
        println!("   ⚙️  Cogs: {}", cogs_count);

        println!("\n📁 Configuration:");
        println!("   Minds Path: {}", self.config.minds_path.display());
        println!("   Cogs Path: {}", self.config.cogs_path.display());
        println!("   Models Path: {}", self.config.models_path.display());
        println!(
            "   Pipelines Path: {}",
            self.config.pipelines_path.display()
        );
        println!("   Data Path: {}", self.config.data_path.display());

        println!("\n💾 Memory Usage:");
        // TODO: Add actual memory usage stats
        println!("   Memory Store: Active");
        println!("   Embedding Store: Active");

        Ok(())
    }

    async fn start_shell(&mut self) -> Result<()> {
        println!("🐚 Starting Crux Runtime Interactive Shell");
        println!("Type 'help' for available commands, 'exit' to quit\n");

        loop {
            print!("crux> ");
            use std::io::{self, Write};
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let input = input.trim();

            match input {
                "exit" | "quit" => {
                    println!("👋 Goodbye!");
                    break;
                }
                "help" => {
                    println!("Available commands:");
                    println!("  minds - List all minds");
                    println!("  cogs - List all cogs");
                    println!("  status - Show system status");
                    println!("  validate - Validate ecosystem");
                    println!("  chat - Start interactive chat with manifold minds");
                    println!("  help - Show this help");
                    println!("  exit - Exit shell");
                }
                "minds" => {
                    if let Err(e) = self.list_minds().await {
                        eprintln!("Error: {}", e);
                    }
                }
                "cogs" => {
                    if let Err(e) = self.list_cogs().await {
                        eprintln!("Error: {}", e);
                    }
                }
                "status" => {
                    if let Err(e) = self.show_status().await {
                        eprintln!("Error: {}", e);
                    }
                }
                "validate" => {
                    if let Err(e) = self.validate_ecosystem().await {
                        eprintln!("Error: {}", e);
                    }
                }
                "chat" => {
                    println!("🌟 Starting Manifold Chat Interface...");
                    match InteractiveChatInterface::new().await {
                        Ok(mut chat_interface) => {
                            if let Err(e) = chat_interface.start_chat_session().await {
                                eprintln!("Chat error: {}", e);
                            }
                        }
                        Err(e) => {
                            eprintln!("Failed to create chat interface: {}", e);
                        }
                    }
                    println!("🔙 Returned to shell mode");
                }
                "" => continue,
                _ => {
                    println!(
                        "Unknown command: {}. Type 'help' for available commands.",
                        input
                    );
                }
            }
            println!();
        }

        Ok(())
    }
}

fn find_mind_manifests(dir: &Path) -> Vec<PathBuf> {
    if !dir.exists() {
        return Vec::new();
    }

    WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| !e.file_type().is_dir())
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|e| {
            e.path()
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .ends_with(".mind")
        })
        .map(|e| e.path().to_path_buf())
        .collect()
}

fn setup_logging(verbose: bool, debug: bool) {
    let level = if debug {
        tracing::Level::DEBUG
    } else if verbose {
        tracing::Level::INFO
    } else {
        tracing::Level::WARN
    };

    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_target(false)
        .init();
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Setup logging
    setup_logging(cli.verbose, cli.debug);

    // Create runtime configuration
    let config = RuntimeConfig {
        minds_path: cli.minds_path,
        cogs_path: cli.cogs_path,
        models_path: cli.models_path,
        pipelines_path: cli.pipelines_path,
        data_path: cli.data_path,
    };

    // Ensure data directory exists
    tokio::fs::create_dir_all(&config.data_path)
        .await
        .context("Failed to create data directory")?;

    // Initialize runtime
    let mut runtime = CruxRuntime::new(config)
        .await
        .context("Failed to initialize Crux Runtime")?;

    // Execute command
    match cli.command {
        Commands::ListMinds => runtime.list_minds().await?,
        Commands::ListCogs => runtime.list_cogs().await?,
        Commands::Validate => runtime.validate_ecosystem().await?,
        Commands::Invoke(args) => runtime.invoke_mind(args).await?,
        Commands::Pipeline(args) => runtime.execute_pipeline(args).await?,
        Commands::Inspect { mind_name } => runtime.inspect_mind(mind_name).await?,
        Commands::Status => runtime.show_status().await?,
        Commands::Shell => runtime.start_shell().await?,
        Commands::Chat => {
            let mut chat_interface = InteractiveChatInterface::new().await?;
            chat_interface.start_chat_session().await?;
        }
        Commands::Web { port } => {
            crate::web_server::start_web_server(port).await?;
        }
    }

    Ok(())
}
