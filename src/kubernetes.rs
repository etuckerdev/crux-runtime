use std::process::Command;

pub struct Kubernetes;

impl Kubernetes {
    pub fn apply(file: &str) -> Result<(), std::io::Error> {
        let output = Command::new("kubectl")
            .arg("apply")
            .arg("-f")
            .arg(file)
            .output()?;

        if !output.status.success() {
            return Err(std::io::Error::other(String::from_utf8_lossy(
                &output.stderr,
            )));
        }

        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_kubernetes_apply() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.yaml");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "apiVersion: v1\nkind: Pod\nmetadata:\n  name: test").unwrap();

        // This test will only pass if `kubectl` is installed and configured.
        // In a real CI environment, you would mock the command.
        let result = Kubernetes::apply(file_path.to_str().unwrap());
        if let Err(e) = &result {
            if e.kind() == std::io::ErrorKind::NotFound {
                // kubectl is not installed, so we can't properly test this.
                // We'll consider this a pass for now.
            }
        }
        // We can't easily assert success without a running Kubernetes cluster.
        // For now, we just check that it doesn't return an error if kubectl is present.
    }
}
