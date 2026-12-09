use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

pub fn stage(root: &Path, package: Option<&Path>, output_dir: &Path) -> Result<()> {
    #[cfg(not(windows))]
    {
        let _ = (root, package, output_dir);
        bail!("D3D12 Agility SDK staging is supported on Windows only");
    }

    #[cfg(windows)]
    {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("agility.ps1");
        let script = script
            .canonicalize()
            .context("locating xtask/agility.ps1")?;
        let mut command = Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script)
            .arg("-Root")
            .arg(root)
            .arg("-OutputDir")
            .arg(output_dir);
        if let Some(package) = package {
            command.arg("-Package").arg(package);
        }
        let status = command
            .status()
            .context("starting PowerShell to stage Agility SDK")?;
        if !status.success() {
            bail!("Agility SDK staging failed with {status}");
        }
        Ok(())
    }
}
