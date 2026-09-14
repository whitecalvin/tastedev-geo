#![forbid(unsafe_code)]

#[cfg(unix)]
use std::fs::File;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use same_file::Handle;
use sha2::{Digest, Sha256};

/// Reads one immutable-evidence candidate through a bounded open handle.
///
/// # Errors
///
/// Returns an error when the size ceiling is invalid, the path is missing, is a symlink or another
/// non-regular object, the file is empty or oversized, an I/O operation fails, or its observable
/// type or length changes during the read.
pub fn read_stable_bounded_regular_file(
    path: &Path,
    maximum_bytes: u64,
    label: &'static str,
) -> Result<Vec<u8>> {
    read_stable_bounded_regular_file_with_hook(path, maximum_bytes, label, || {})
}

/// Hashes one immutable-evidence candidate through a bounded open handle.
///
/// # Errors
///
/// Returns an error when the size ceiling is invalid, the path is missing, linked or non-regular,
/// the file is empty or oversized, an I/O operation fails, or its observable bytes, type, or length
/// change during hashing.
pub fn digest_stable_bounded_regular_file(
    path: &Path,
    maximum_bytes: u64,
    label: &'static str,
) -> Result<String> {
    digest_stable_bounded_regular_file_with_hook(path, maximum_bytes, label, || {})
}

/// Creates, syncs, and verifies one immutable evidence result without overwriting an existing path.
///
/// # Errors
///
/// Returns an error when the body is empty, the destination exists, creation or persistence fails,
/// or the materialized bytes do not exactly match the requested body.
pub fn write_new_synced_verified_file(path: &Path, body: &[u8], label: &'static str) -> Result<()> {
    write_new_synced_verified_file_with_hook(path, body, label, || {})
}

/// Syncs the directory entry containing one newly materialized evidence path.
///
/// # Errors
///
/// Returns an error when the parent chain is invalid, the parent is linked or non-directory, or
/// the operating system cannot durably flush the directory handle.
pub fn sync_parent_directory(path: &Path, label: &'static str) -> Result<()> {
    validate_link_free_parent_chain(path, label)?;
    let absolute = std::path::absolute(path)
        .with_context(|| format!("{label} parent directory cannot be resolved"))?;
    let parent = absolute
        .parent()
        .ok_or_else(|| anyhow::anyhow!("{label} parent directory is invalid"))?;
    sync_directory(parent, label)
}

/// Durably flushes one direct, non-linked directory.
///
/// # Errors
///
/// Returns an error when the directory is missing, linked or non-directory, cannot be opened, or
/// cannot be flushed by the operating system.
pub fn sync_directory(path: &Path, label: &'static str) -> Result<()> {
    let metadata =
        fs::symlink_metadata(path).with_context(|| format!("{label} directory is unavailable"))?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
        bail!("{label} directory is invalid");
    }
    sync_directory_handle(path).with_context(|| format!("{label} directory cannot be synced"))
}

#[cfg(unix)]
fn sync_directory_handle(path: &Path) -> std::io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(windows)]
fn sync_directory_handle(path: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?
        .sync_all()
}

fn write_new_synced_verified_file_with_hook<F>(
    path: &Path,
    body: &[u8],
    label: &'static str,
    after_sync: F,
) -> Result<()>
where
    F: FnOnce(),
{
    if body.is_empty() {
        bail!("{label} body is empty");
    }
    validate_link_free_parent_chain(path, label)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("{label} cannot be created"))?;
    let created_identity = Handle::from_file(file.try_clone()?)?;
    let result = (|| {
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        after_sync();
        let persisted = read_stable_bounded_regular_file(path, u64::try_from(body.len())?, label)?;
        let persisted_identity = Handle::from_path(path)
            .with_context(|| format!("{label} changed after persistence"))?;
        if persisted != body || persisted_identity != created_identity {
            bail!("{label} differs after persistence");
        }
        sync_parent_directory(path, label)?;
        let final_identity = Handle::from_path(path)
            .with_context(|| format!("{label} changed after directory sync"))?;
        if final_identity != created_identity {
            bail!("{label} changed after directory sync");
        }
        Ok(())
    })();
    if result.is_err() {
        remove_file_if_identity_matches(path, &created_identity, label);
    }
    result
}

fn remove_file_if_identity_matches(path: &Path, expected: &Handle, label: &'static str) {
    let Ok(current) = Handle::from_path(path) else {
        return;
    };
    if &current == expected && fs::remove_file(path).is_ok() {
        let _ = sync_parent_directory(path, label);
    }
}

fn validate_link_free_parent_chain(path: &Path, label: &str) -> Result<()> {
    let absolute = std::path::absolute(path)
        .with_context(|| format!("{label} parent chain cannot be resolved"))?;
    let parent = absolute
        .parent()
        .ok_or_else(|| anyhow::anyhow!("{label} parent chain is invalid"))?;
    for ancestor in parent.ancestors() {
        let metadata = fs::symlink_metadata(ancestor)
            .with_context(|| format!("{label} parent chain is invalid"))?;
        if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
            bail!("{label} parent chain is invalid");
        }
    }
    Ok(())
}

fn digest_stable_bounded_regular_file_with_hook<F>(
    path: &Path,
    maximum_bytes: u64,
    label: &'static str,
    after_first_digest: F,
) -> Result<String>
where
    F: FnOnce(),
{
    if maximum_bytes == 0 {
        bail!("{label} maximum size is invalid");
    }
    validate_link_free_parent_chain(path, label)?;
    let path_metadata =
        fs::symlink_metadata(path).with_context(|| format!("{label} is missing"))?;
    if !path_metadata.file_type().is_file() || path_metadata.file_type().is_symlink() {
        bail!("{label} is not a regular file");
    }
    let mut file = OpenOptions::new()
        .read(true)
        .open(path)
        .with_context(|| format!("{label} cannot be opened"))?;
    let initial_identity = Handle::from_file(file.try_clone()?)?;
    let initial_path_identity =
        Handle::from_path(path).with_context(|| format!("{label} changed before hashing"))?;
    if initial_path_identity != initial_identity {
        bail!("{label} changed before hashing");
    }
    let initial = file.metadata()?;
    if !initial.is_file() || initial.len() == 0 || initial.len() > maximum_bytes {
        bail!("{label} size is invalid");
    }
    let (first_digest, first_length) = digest_open_file(&mut file, maximum_bytes, label)?;
    after_first_digest();
    file.seek(SeekFrom::Start(0))?;
    let (second_digest, second_length) = digest_open_file(&mut file, maximum_bytes, label)?;
    let final_handle_metadata = file.metadata()?;
    validate_link_free_parent_chain(path, label)?;
    let final_path_metadata = fs::symlink_metadata(path)
        .with_context(|| format!("{label} changed while being hashed"))?;
    let final_path_identity =
        Handle::from_path(path).with_context(|| format!("{label} changed while being hashed"))?;
    if first_length != initial.len()
        || second_length != initial.len()
        || first_digest != second_digest
        || final_handle_metadata.len() != initial.len()
        || !final_path_metadata.file_type().is_file()
        || final_path_metadata.file_type().is_symlink()
        || final_path_metadata.len() != initial.len()
        || final_path_identity != initial_identity
    {
        bail!("{label} changed while being hashed");
    }
    Ok(format!("sha256:{first_digest:x}"))
}

fn digest_open_file(
    file: &mut std::fs::File,
    maximum_bytes: u64,
    label: &str,
) -> Result<(sha2::digest::Output<Sha256>, u64)> {
    let mut digest = Sha256::new();
    let mut length = 0_u64;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        length = length
            .checked_add(count as u64)
            .ok_or_else(|| anyhow::anyhow!("{label} is too large"))?;
        if length > maximum_bytes {
            bail!("{label} is too large");
        }
        digest.update(&buffer[..count]);
    }
    Ok((digest.finalize(), length))
}

fn read_stable_bounded_regular_file_with_hook<F>(
    path: &Path,
    maximum_bytes: u64,
    label: &'static str,
    after_first_read: F,
) -> Result<Vec<u8>>
where
    F: FnOnce(),
{
    if maximum_bytes == 0 {
        bail!("{label} maximum size is invalid");
    }
    validate_link_free_parent_chain(path, label)?;
    let path_metadata =
        fs::symlink_metadata(path).with_context(|| format!("{label} is missing"))?;
    if !path_metadata.file_type().is_file() || path_metadata.file_type().is_symlink() {
        bail!("{label} is not a regular file");
    }
    let mut file = OpenOptions::new()
        .read(true)
        .open(path)
        .with_context(|| format!("{label} cannot be opened"))?;
    let initial_identity = Handle::from_file(file.try_clone()?)?;
    let initial_path_identity =
        Handle::from_path(path).with_context(|| format!("{label} changed before reading"))?;
    if initial_path_identity != initial_identity {
        bail!("{label} changed before reading");
    }
    let initial = file.metadata()?;
    if !initial.is_file() || initial.len() == 0 || initial.len() > maximum_bytes {
        bail!("{label} size is invalid");
    }
    let mut body = Vec::with_capacity(usize::try_from(initial.len())?);
    Read::by_ref(&mut file)
        .take(maximum_bytes.saturating_add(1))
        .read_to_end(&mut body)?;
    after_first_read();
    file.seek(SeekFrom::Start(0))?;
    let mut second_digest = Sha256::new();
    let mut second_length = 0_u64;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        second_length = second_length
            .checked_add(count as u64)
            .ok_or_else(|| anyhow::anyhow!("{label} is too large"))?;
        if second_length > maximum_bytes {
            bail!("{label} is too large");
        }
        second_digest.update(&buffer[..count]);
    }
    let final_handle_metadata = file.metadata()?;
    validate_link_free_parent_chain(path, label)?;
    let final_path_metadata =
        fs::symlink_metadata(path).with_context(|| format!("{label} changed while being read"))?;
    let final_path_identity =
        Handle::from_path(path).with_context(|| format!("{label} changed while being read"))?;
    if body.len() as u64 != initial.len()
        || body.len() as u64 > maximum_bytes
        || second_length != initial.len()
        || second_digest.finalize().as_slice() != Sha256::digest(&body).as_slice()
        || final_handle_metadata.len() != initial.len()
        || !final_path_metadata.file_type().is_file()
        || final_path_metadata.file_type().is_symlink()
        || final_path_metadata.len() != initial.len()
        || final_path_identity != initial_identity
    {
        bail!("{label} changed while being read");
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::digest_stable_bounded_regular_file;
    use super::digest_stable_bounded_regular_file_with_hook;
    use super::read_stable_bounded_regular_file;
    use super::read_stable_bounded_regular_file_with_hook;
    use super::write_new_synced_verified_file;
    use super::write_new_synced_verified_file_with_hook;

    fn temporary_path(label: &str) -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "tastegeo-bounded-evidence-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn rejects_empty_oversized_and_non_regular_evidence_inputs() {
        let empty = temporary_path("empty");
        fs::write(&empty, []).unwrap();
        assert!(read_stable_bounded_regular_file(&empty, 8, "test input").is_err());
        fs::remove_file(empty).unwrap();

        let oversized = temporary_path("oversized");
        fs::write(&oversized, [0_u8; 9]).unwrap();
        assert!(read_stable_bounded_regular_file(&oversized, 8, "test input").is_err());
        fs::remove_file(oversized).unwrap();

        let directory = temporary_path("directory");
        fs::create_dir(&directory).unwrap();
        assert!(read_stable_bounded_regular_file(&directory, 8, "test input").is_err());
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn reads_one_bounded_regular_file_without_exposing_its_path() {
        let input = temporary_path("valid");
        fs::write(&input, b"evidence").unwrap();
        assert_eq!(
            read_stable_bounded_regular_file(&input, 8, "test input").unwrap(),
            b"evidence"
        );
        fs::remove_file(input).unwrap();
    }

    #[test]
    fn rejects_same_length_content_mutation_during_intake() {
        let input = temporary_path("same-length-mutation");
        fs::write(&input, b"evidence").unwrap();
        let mutation_path = input.clone();
        assert!(
            read_stable_bounded_regular_file_with_hook(&input, 8, "test input", move || {
                fs::write(mutation_path, b"tampered").unwrap();
            })
            .is_err()
        );
        fs::remove_file(input).unwrap();
    }

    #[test]
    fn rejects_same_length_content_mutation_during_digest() {
        let input = temporary_path("same-length-digest-mutation");
        fs::write(&input, b"evidence").unwrap();
        let mutation_path = input.clone();
        assert!(
            digest_stable_bounded_regular_file_with_hook(&input, 8, "test input", move || {
                fs::write(mutation_path, b"tampered").unwrap();
            })
            .is_err()
        );
        fs::remove_file(input).unwrap();
    }

    #[test]
    fn rejects_same_byte_path_replacement_during_intake() {
        let input = temporary_path("same-byte-path-replacement");
        let displaced = temporary_path("same-byte-path-replacement-displaced");
        fs::write(&input, b"evidence").unwrap();
        let replacement_path = input.clone();
        let displaced_path = displaced.clone();
        assert!(
            read_stable_bounded_regular_file_with_hook(&input, 8, "test input", move || {
                fs::rename(&replacement_path, &displaced_path).unwrap();
                fs::write(&replacement_path, b"evidence").unwrap();
            })
            .is_err()
        );
        fs::remove_file(input).unwrap();
        fs::remove_file(displaced).unwrap();
    }

    #[test]
    fn rejects_same_byte_path_replacement_during_digest() {
        let input = temporary_path("same-byte-digest-path-replacement");
        let displaced = temporary_path("same-byte-digest-path-replacement-displaced");
        fs::write(&input, b"evidence").unwrap();
        let replacement_path = input.clone();
        let displaced_path = displaced.clone();
        assert!(
            digest_stable_bounded_regular_file_with_hook(&input, 8, "test input", move || {
                fs::rename(&replacement_path, &displaced_path).unwrap();
                fs::write(&replacement_path, b"evidence").unwrap();
            })
            .is_err()
        );
        fs::remove_file(input).unwrap();
        fs::remove_file(displaced).unwrap();
    }

    #[test]
    fn verified_writer_rejects_post_sync_mutation_and_removes_partial_output() {
        let output = temporary_path("verified-write-mutation");
        let mutation_path = output.clone();
        assert!(
            write_new_synced_verified_file_with_hook(
                &output,
                b"evidence",
                "test output",
                move || {
                    fs::write(mutation_path, b"tampered").unwrap();
                }
            )
            .is_err()
        );
        assert!(!output.exists());
    }

    #[test]
    fn verified_writer_is_create_new_and_preserves_existing_output() {
        let output = temporary_path("verified-write-create-new");
        write_new_synced_verified_file(&output, b"evidence", "test output").unwrap();
        assert_eq!(fs::read(&output).unwrap(), b"evidence");
        assert!(write_new_synced_verified_file(&output, b"tampered", "test output").is_err());
        assert_eq!(fs::read(&output).unwrap(), b"evidence");
        fs::remove_file(output).unwrap();
    }

    #[test]
    fn verified_writer_rejects_path_replacement_without_deleting_replacement() {
        let output = temporary_path("verified-write-path-replacement");
        let displaced = temporary_path("verified-write-path-replacement-displaced");
        let replacement_path = output.clone();
        let displaced_path = displaced.clone();
        assert!(
            write_new_synced_verified_file_with_hook(
                &output,
                b"evidence",
                "test output",
                move || {
                    fs::rename(&replacement_path, &displaced_path).unwrap();
                    fs::write(&replacement_path, b"evidence").unwrap();
                }
            )
            .is_err()
        );
        assert_eq!(fs::read(&output).unwrap(), b"evidence");
        assert_eq!(fs::read(&displaced).unwrap(), b"evidence");
        fs::remove_file(output).unwrap();
        fs::remove_file(displaced).unwrap();
    }

    #[test]
    fn rejects_a_symlink_even_when_its_target_is_a_valid_regular_file() {
        let target = temporary_path("symlink-target");
        let link = temporary_path("symlink");
        fs::write(&target, b"evidence").unwrap();
        if let Err(error) = create_file_symlink(&target, &link) {
            #[cfg(windows)]
            if error.raw_os_error() == Some(1314) {
                fs::remove_file(&target).unwrap();
                fs::create_dir(&target).unwrap();
                let status = std::process::Command::new("cmd")
                    .args(["/d", "/s", "/c", "mklink", "/J"])
                    .arg(&link)
                    .arg(&target)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .unwrap();
                assert!(status.success());
                assert!(
                    fs::symlink_metadata(&link)
                        .unwrap()
                        .file_type()
                        .is_symlink()
                );
                assert!(read_stable_bounded_regular_file(&link, 8, "test input").is_err());
                fs::remove_dir(link).unwrap();
                fs::remove_dir(target).unwrap();
                return;
            }
            fs::remove_file(target).unwrap();
            panic!("test symlink creation failed: {error}");
        }
        assert!(read_stable_bounded_regular_file(&link, 8, "test input").is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(target).unwrap();
    }

    #[test]
    fn rejects_evidence_below_a_symlinked_directory() {
        let target = temporary_path("ancestor-target");
        let link = temporary_path("ancestor-link");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("evidence.json"), b"evidence").unwrap();
        create_directory_link(&target, &link).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );

        let linked_file = link.join("evidence.json");
        assert!(read_stable_bounded_regular_file(&linked_file, 8, "test input").is_err());
        assert!(digest_stable_bounded_regular_file(&linked_file, 8, "test input").is_err());

        remove_directory_link(&link).unwrap();
        fs::remove_file(target.join("evidence.json")).unwrap();
        fs::remove_dir(target).unwrap();
    }

    #[test]
    fn verified_writer_rejects_a_symlinked_output_directory() {
        let target = temporary_path("writer-ancestor-target");
        let link = temporary_path("writer-ancestor-link");
        fs::create_dir(&target).unwrap();
        create_directory_link(&target, &link).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );

        let linked_file = link.join("evidence.json");
        assert!(write_new_synced_verified_file(&linked_file, b"evidence", "test output").is_err());
        assert!(!target.join("evidence.json").exists());

        remove_directory_link(&link).unwrap();
        fs::remove_dir(target).unwrap();
    }

    #[test]
    fn all_production_release_gate_sources_use_the_shared_intake() {
        let sources = [
            include_str!("bin/migration-recovery-gate.rs"),
            include_str!("bin/native-ffi-audit-gate.rs"),
            include_str!("bin/oci-runtime-gate.rs"),
            include_str!("bin/production-distributed-gate.rs"),
            include_str!("bin/production-rollout-gate.rs"),
        ];
        for source in sources {
            let production = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            assert_eq!(
                production
                    .matches("read_stable_bounded_regular_file(")
                    .count(),
                1
            );
            assert!(!production.contains("let metadata = fs::metadata("));
            assert!(!production.contains("serde_json::from_slice(&fs::read("));
        }
    }

    #[test]
    fn aggregate_acceptance_and_local_rollout_use_the_shared_intake() {
        let sources = [
            include_str!("bin/acceptance-binding-gate.rs"),
            include_str!("bin/release-evidence-gate.rs"),
            include_str!("bin/rollout-gate.rs"),
        ];
        for source in sources {
            let production = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            assert_eq!(
                production
                    .matches("read_stable_bounded_regular_file(")
                    .count(),
                1
            );
            assert!(!production.contains("read_to_end(&mut body)"));
        }
    }

    #[test]
    fn final_bundle_assembly_uses_the_shared_intake() {
        let source = include_str!("bin/assemble-final-acceptance-bundle.rs");
        let production = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
        assert_eq!(
            production
                .matches("read_stable_bounded_regular_file(")
                .count(),
            2
        );
        assert!(!production.contains("fn read_direct_regular_file("));
    }

    #[test]
    fn final_and_component_verifiers_use_shared_intake_and_digest() {
        let final_gate = include_str!("bin/final-acceptance-gate.rs");
        let component_gate = include_str!("bin/component-evidence-gate.rs");
        for source in [final_gate, component_gate] {
            let production = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            assert!(production.contains("read_stable_bounded_regular_file("));
            assert!(production.contains("digest_stable_bounded_regular_file("));
            assert!(!production.contains("fn read_bounded_regular_file("));
        }
    }

    #[test]
    fn final_release_gates_revalidate_all_sources_before_output() {
        let final_gate = include_str!("bin/final-acceptance-gate.rs");
        let final_main = final_gate
            .split_once("fn main() -> Result<()> {")
            .unwrap()
            .1
            .split_once("\nfn write_passing_output(")
            .unwrap()
            .0;
        assert_eq!(
            final_main
                .matches("read_stable_bounded_regular_file(")
                .count(),
            2
        );
        assert_eq!(final_main.matches("verify_artifacts(").count(), 2);

        let component_gate = include_str!("bin/component-evidence-gate.rs");
        let component_main = component_gate
            .split_once("fn main() -> Result<()> {")
            .unwrap()
            .1
            .split_once("\nfn validate_check_bindings(")
            .unwrap()
            .0;
        assert_eq!(
            component_main
                .matches("read_stable_bounded_regular_file(")
                .count(),
            4
        );
        assert_eq!(component_main.matches("inventory_artifacts(").count(), 2);
    }

    #[test]
    fn final_bundle_assembly_revalidates_every_materialized_write() {
        let source = include_str!("bin/assemble-final-acceptance-bundle.rs");
        let copy = source
            .split_once("fn copy_stable_source(")
            .unwrap()
            .1
            .split_once("\nfn stream_digest_and_copy(")
            .unwrap()
            .0;
        assert_eq!(
            copy.matches("digest_stable_bounded_regular_file(").count(),
            1
        );

        let final_json = source
            .split_once("fn write_canonical_json_new<T: Serialize>(")
            .unwrap()
            .1
            .split_once("\n#[cfg(test)]")
            .unwrap()
            .0;
        assert_eq!(
            final_json
                .matches("read_stable_bounded_regular_file(")
                .count(),
            1
        );
    }

    #[test]
    fn every_release_gate_uses_the_verified_create_new_writer() {
        let sources = [
            include_str!("bin/acceptance-binding-gate.rs"),
            include_str!("bin/component-evidence-gate.rs"),
            include_str!("bin/final-acceptance-gate.rs"),
            include_str!("bin/migration-recovery-gate.rs"),
            include_str!("bin/native-ffi-audit-gate.rs"),
            include_str!("bin/oci-runtime-gate.rs"),
            include_str!("bin/production-distributed-gate.rs"),
            include_str!("bin/production-rollout-gate.rs"),
            include_str!("bin/release-evidence-gate.rs"),
            include_str!("bin/rollout-gate.rs"),
        ];
        for source in sources {
            let production = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            assert_eq!(
                production
                    .matches("write_new_synced_verified_file(")
                    .count(),
                1
            );
            assert!(!production.contains(".create_new(true)"));
        }
    }

    #[test]
    fn verified_writer_syncs_parent_directory_on_success() {
        let source = include_str!("bounded_evidence_file.rs");
        let writer = source
            .split_once("fn write_new_synced_verified_file_with_hook<F>(")
            .unwrap()
            .1
            .split_once("\nfn remove_file_if_identity_matches(")
            .unwrap()
            .0;
        assert!(writer.contains("sync_parent_directory(path, label)?"));
    }

    #[test]
    fn verified_writer_syncs_parent_directory_after_cleanup() {
        let source = include_str!("bounded_evidence_file.rs");
        let cleanup = source
            .split_once("fn remove_file_if_identity_matches(")
            .unwrap()
            .1
            .split_once("\nfn validate_link_free_parent_chain(")
            .unwrap()
            .0;
        assert!(cleanup.contains("sync_parent_directory(path, label)"));
    }

    #[test]
    fn final_bundle_syncs_complete_directory_tree_before_ready() {
        let source = include_str!("bin/assemble-final-acceptance-bundle.rs");
        let main = source
            .split_once("fn main() -> Result<()> {")
            .unwrap()
            .1
            .split_once("\nfn prepare_assembly(")
            .unwrap()
            .0;
        let sync = main.find("sync_directory_tree(&output)?").unwrap();
        let ready = main
            .find("IMMUTABLE_BUNDLE_ASSEMBLY_GATE=READY_FOR_FINAL_VERIFICATION")
            .unwrap();
        assert!(sync < ready);
    }

    #[test]
    fn final_bundle_sync_failure_uses_identity_safe_cleanup() {
        let source = include_str!("bin/assemble-final-acceptance-bundle.rs");
        let main = source
            .split_once("fn main() -> Result<()> {")
            .unwrap()
            .1
            .split_once("\nfn sync_directory_tree(")
            .unwrap()
            .0;
        assert!(main.contains("let assembly_result = materialize_assembly(prepared).and_then("));
        assert!(main.contains("cleanup_output_if_identity_matches("));
        assert!(!main.contains("fs::remove_dir_all(&output)"));
    }

    #[cfg(unix)]
    fn create_file_symlink(
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    #[cfg(windows)]
    fn create_file_symlink(
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(target, link)
    }

    #[cfg(unix)]
    fn create_directory_link(
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    #[cfg(windows)]
    fn create_directory_link(
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        match std::os::windows::fs::symlink_dir(target, link) {
            Ok(()) => Ok(()),
            Err(error) if error.raw_os_error() == Some(1314) => {
                let status = std::process::Command::new("cmd")
                    .args(["/d", "/s", "/c", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()?;
                if status.success() { Ok(()) } else { Err(error) }
            }
            Err(error) => Err(error),
        }
    }

    #[cfg(unix)]
    fn remove_directory_link(link: &std::path::Path) -> std::io::Result<()> {
        fs::remove_file(link)
    }

    #[cfg(windows)]
    fn remove_directory_link(link: &std::path::Path) -> std::io::Result<()> {
        fs::remove_dir(link)
    }
}
