use std::process::Stdio;
use tokio::process::Command;

/// Runs a single ping to the given address and returns the RTT in milliseconds.
/// Returns None if the ping failed or timed out.
pub async fn ping_once(address: &str) -> Option<f64> {
    let output = Command::new("ping")
        .args(["-c", "1", "-t", "2", address])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some(idx) = line.find("time=") {
            let rest = &line[idx + 5..];
            let end = rest.find(' ')?;
            return rest[..end].parse().ok();
        }
    }
    None
}
