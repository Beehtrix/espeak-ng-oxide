use std::path::Path;
use std::process::Command;

/// Succeeds when `file` has the `expected` SHA-256 digest, and removes a file that does not.
pub fn verify_sha256(file: &Path, expected: &str) -> Result<(), String> {
    let actual = sha256(file)?;
    if actual == expected {
        return Ok(());
    }
    std::fs::remove_file(file)
        .map_err(|e| format!("cannot remove rejected {}: {e}", file.display()))?;
    Err(format!(
        "SHA-256 mismatch for {}: expected {expected}, got {actual}",
        file.display()
    ))
}

/// Whether `stamp` records a build made from the source with the `expected` digest.
pub fn is_verified_build(stamp: &Path, expected: &str) -> bool {
    std::fs::read_to_string(stamp).is_ok_and(|recorded| recorded == expected)
}

fn sha256(file: &Path) -> Result<String, String> {
    let output = Command::new("cmake")
        .args(["-E", "sha256sum"])
        .arg(file)
        .output()
        .map_err(|e| format!("cannot run cmake: {e}"))?;
    if !output.status.success() {
        return Err(format!("cannot hash {}", file.display()));
    }
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_owned)
        .ok_or_else(|| format!("cmake printed no digest for {}", file.display()))
}
