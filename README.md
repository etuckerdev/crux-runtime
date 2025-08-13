# Crux Runtime

The Crux Runtime is the core execution engine for the Crux unified AI system. It provides:

- **Mind Management**: Loading and validation of `.mind` capability contracts
- **Cog Management**: Hot-loading of `.cogs` artifacts (models, binaries, datasets)
- **Topology Routing**: Intelligent execution patterns (torus, möbius, cylinder)
- **Pipeline Execution**: Multi-stage workflows with dependency management
- **Model Management**: Automatic model loading and resource optimization

## Quick Start

### Build the Runtime

```bash
cd crux-runtime
cargo build --release
```

### List Available Minds and Cogs

```bash
# List all available minds
./target/release/crux-runtime list-minds

# List all available cogs
./target/release/crux-runtime list-cogs
```

### Validate Ecosystem

```bash
# Check for dependency issues and integrity problems
./target/release/crux-runtime validate
```

### Invoke a Mind

```bash
# Invoke the narrator mind with JSON input
./target/release/crux-runtime invoke llm_narrator_passive \
  --input '{"analysis_input": {...}, "config": {...}}'

# Invoke with input from file
./target/release/crux-runtime invoke llm_narrator_passive \
  --file example_input.json \
  --topology torus \
  --cog mistral-7b-instruct
```

### Run a Pipeline

```bash
# Execute the project analysis pipeline
./target/release/crux-runtime pipeline ../pipelines/project_analysis_pipeline.json \
  --input '{"project_path": "./example_project", "narrative_style": "technical"}'
```

## Architecture

### Mind Modules (`.mind`)
- **Purpose**: Capability contracts defining what a component can do
- **Contents**: Input/output schemas, permissions, topology preferences
- **Location**: `minds/compiled/*/`

### Cog Artifacts (`.cogs`)
- **Purpose**: Executable payloads and model weights
- **Contents**: Resource requirements, entrypoints, capabilities
- **Location**: `modules/cogs/*/`

### Topology Patterns

#### Torus
- **Use Case**: Iterative refinement with feedback loops
- **Example**: Code optimization, narrative polishing
- **Characteristics**: Output feeds back as input for improvement

#### Möbius
- **Use Case**: Creative exploration and non-linear thinking
- **Example**: Creative writing, unconventional problem solving
- **Characteristics**: Multiple perspectives of the same problem

#### Cylinder
- **Use Case**: Linear processing pipelines
- **Example**: Data transformation, straightforward analysis
- **Characteristics**: Single-pass execution

## Configuration

The runtime looks for components in these default locations:

- **Minds**: `./minds/compiled/`
- **Cogs**: `./modules/cogs/`
- **Models**: `./llm-models/`
- **Pipelines**: `./pipelines/`
- **Data**: `./crux-runtime-data/`

Override with command-line flags:

```bash
./target/release/crux-runtime --minds-path ./custom/minds --cogs-path ./custom/cogs list-minds
```

## Development Status

This is the **bootstrap runtime** with core infrastructure in place:

### ✅ Implemented
- Mind manifest loading and validation
- Cog registry and dependency resolution
- Topology framework with strategy patterns
- Pipeline configuration parsing
- Model management interfaces
- Persistent memory backend (Sled)
- CLI interface for exploration

### 🚧 In Progress
- Actual mind execution logic
- LLM integration via loaded cogs
- Pipeline stage execution
- Resource limit enforcement
- Error handling and retry logic

### 📋 Planned
- Distributed execution across nodes
- Real-time topology optimization
- Plugin ecosystem for extensions
- Web interface for pipeline management
- Self-improving minds via reflection

## Examples

See the `examples/` directory for complete usage examples and tutorials.

## Contributing

The Crux Runtime is designed to be extensible:

1. **Add new topologies** by implementing `TopologyStrategy`
2. **Create custom memory backends** by implementing `MemoryBackend`  
3. **Extend cog types** by adding new `CogType` variants
4. **Build specialized minds** using the established patterns

## Troubleshooting
- If a mind or cog fails to load, check for schema mismatches or missing dependencies in the manifest.
- For pipeline errors, validate JSON input and ensure all required stages are present.
- Use the `validate` command to check for integrity and dependency issues before running complex workflows.
- For memory backend issues, ensure Sled is properly configured and has write permissions.

## Performance Optimization
- Always build with `--release` for maximum speed.
- For large-scale deployments, use persistent memory and enable multi-threading.
- Profile pipeline execution with the built-in benchmarking tools in `examples/`.
- Optimize model loading by pre-warming cogs and using efficient data formats.

## Security Considerations
- Run the runtime in a sandboxed environment for untrusted minds or cogs.
- Validate all input data to prevent injection or corruption.
- Restrict file system access for cogs and models to only necessary directories.
- Regularly update dependencies to patch security vulnerabilities.

## License
MIT License