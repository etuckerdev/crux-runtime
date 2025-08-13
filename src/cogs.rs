use serde_json::Value;
use std::fs;
use std::process::Command;

pub mod llm_shell;

#[allow(dead_code)]
pub fn run_cog_command(module: &str, input: &str) -> anyhow::Result<()> {
    // Don't add .json if the path already ends with .json
    let metadata_file = if module.ends_with(".json") {
        module.to_string()
    } else {
        format!("{module}.json")
    };

    let metadata = fs::read_to_string(&metadata_file)?;
    let metadata: Value = serde_json::from_str(&metadata)?;

    let executable = metadata["executable_path"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("'executable_path' field not found in cog metadata"))?;

    let output = Command::new(executable)
        .arg("--input")
        .arg(input)
        .output()?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        println!("{stdout}");
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        eprintln!("Error executing cog: {stderr}");
    }

    Ok(())
}
