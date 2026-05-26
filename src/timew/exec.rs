use std::fmt;
use std::io;

#[derive(Debug)]
pub enum TimewError {
    NotFound,
    Spawn(io::Error),
    NonZeroExit { code: Option<i32>, stderr: String },
    Parse(serde_json::Error),
}

impl fmt::Display for TimewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimewError::NotFound => write!(f, "timew binary not found on PATH"),
            TimewError::Spawn(e) => write!(f, "failed to spawn timew: {e}"),
            TimewError::NonZeroExit { code, stderr } => {
                let first = stderr.lines().next().unwrap_or("").trim();
                let code = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
                write!(f, "timew exited {code}: {first}")
            }
            TimewError::Parse(e) => write!(f, "failed to parse timew output: {e}"),
        }
    }
}

impl std::error::Error for TimewError {}

impl From<serde_json::Error> for TimewError {
    fn from(e: serde_json::Error) -> Self {
        TimewError::Parse(e)
    }
}

use std::process::Command;

pub fn run_timew(args: &[&str]) -> Result<String, TimewError> {
    let output = Command::new("timew")
        .args(args)
        .output()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                TimewError::NotFound
            } else {
                TimewError::Spawn(e)
            }
        })?;
    if !output.status.success() {
        return Err(TimewError::NonZeroExit {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_not_found() {
        assert_eq!(TimewError::NotFound.to_string(), "timew binary not found on PATH");
    }

    #[test]
    fn display_non_zero_takes_first_stderr_line() {
        let e = TimewError::NonZeroExit {
            code: Some(2),
            stderr: "There is no active time tracking.\nsecond line\n".into(),
        };
        assert_eq!(e.to_string(), "timew exited 2: There is no active time tracking.");
    }

    #[test]
    fn run_timew_returns_version_string() {
        match run_timew(&["--version"]) {
            Ok(out) => assert!(out.trim().split('.').count() >= 2, "version: {out:?}"),
            Err(TimewError::NotFound) => {
                eprintln!("skipping: timew not installed");
            }
            Err(e) => panic!("unexpected error: {e}"),
        }
    }
}
