//! Isolated qualification only. Not compiled into default product builds.
use super::DurableRestStateError;
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Fault {
    target: PathBuf,
    phase: String,
    action: String,
    nonce: String,
}

pub(super) fn checkpoint(path: &Path, phase: &str) -> Result<(), DurableRestStateError> {
    let Some(control) = std::env::var_os("TASTEGEO_PERSISTENCE_FAULT_CONTROL").map(PathBuf::from)
    else {
        return Ok(());
    };
    if !control.is_absolute() {
        return Err(DurableRestStateError::Io);
    }
    let bytes = match std::fs::read(&control) {
        Ok(bytes) if bytes.len() <= 8192 => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        _ => return Err(DurableRestStateError::Io),
    };
    let fault: Fault = serde_json::from_slice(&bytes).map_err(|_| DurableRestStateError::Io)?;
    if fault.target != path || fault.phase != phase {
        return Ok(());
    }
    if uuid::Uuid::parse_str(&fault.nonce).is_err() {
        return Err(DurableRestStateError::Io);
    }
    let marker = control.with_extension("reached");
    std::fs::write(marker, &bytes).map_err(|_| DurableRestStateError::Io)?;
    match fault.action.as_str() {
        "pause" => {
            // Bounded pause; the harness normally kills this owned process.
            let started = std::time::Instant::now();
            while started.elapsed() < std::time::Duration::from_secs(60) {
                if std::fs::read(&control).ok().as_deref() != Some(bytes.as_slice()) {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(DurableRestStateError::Io)
        }
        _ => Err(DurableRestStateError::Io),
    }
}
