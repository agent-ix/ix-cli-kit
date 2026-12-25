// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Writing the `ix` module artifact of a released binary.
//!
//! The manifest type is `ix-module`'s own, so a packaged manifest and the one
//! `ix` admits cannot drift apart.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use ix_module::manifest::ModuleManifest;
use ix_module::manifest::{MANIFEST_FILE, ManifestError};
use ix_trace_rs::implements;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// One released file placed in the artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveFile {
    /// Slash-separated path inside the artifact.
    pub path: String,
    /// The released file to copy.
    pub source: PathBuf,
    /// Whether `ix` may run it.
    pub executable: bool,
}

/// One platform's published archive, as the catalog names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformArtifact {
    /// Rust-style `os/arch` pair.
    pub platform: String,
    /// `sha256:` digest of the archive bytes.
    pub digest: String,
    /// Where the archive is published, relative to the catalog.
    pub location: String,
}

/// A packaging failure.
#[derive(Debug, thiserror::Error)]
pub enum ModuleArchiveError {
    /// A file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// The file concerned.
        path: PathBuf,
        /// The underlying failure.
        #[source]
        source: io::Error,
    },
    /// The manifest is not a version 1 module manifest.
    #[error("module manifest: {0}")]
    Manifest(#[from] ManifestError),
    /// The manifest could not be encoded.
    #[error("encoding the module manifest: {0}")]
    Encode(#[from] toml::ser::Error),
    /// A command route names a file the artifact would not run.
    #[error("entrypoint `{0}` is not an executable file of the archive")]
    Entrypoint(String),
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> ModuleArchiveError + '_ {
    move |source| ModuleArchiveError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Write the archive of one platform and return its `sha256:` digest.
///
/// `manifest.version` must already be the release version.
///
/// # Errors
///
/// [`ModuleArchiveError`] if an entrypoint is not an executable member, or a
/// file cannot be read, encoded or written.
#[implements("FR-023-AC-1", "FR-023-AC-2")]
pub fn write_archive(
    manifest: &ModuleManifest,
    files: &[ArchiveFile],
    out: &Path,
) -> Result<String, ModuleArchiveError> {
    let entrypoints = manifest
        .commands
        .iter()
        .flat_map(|command| &command.routes)
        .map(|route| &route.executable.entrypoint);
    for entrypoint in entrypoints {
        if !files
            .iter()
            .any(|file| file.executable && &file.path == entrypoint)
        {
            return Err(ModuleArchiveError::Entrypoint(entrypoint.clone()));
        }
    }

    let mut members = BTreeMap::new();
    members.insert(
        MANIFEST_FILE.to_owned(),
        (toml::to_string(manifest)?.into_bytes(), false),
    );
    for file in files {
        let bytes = fs::read(&file.source).map_err(at(&file.source))?;
        members.insert(file.path.clone(), (bytes, file.executable));
    }

    let mut archive = tar::Builder::new(Vec::new());
    for (path, (bytes, executable)) in &members {
        let mut header = tar::Header::new_ustar();
        header.set_size(bytes.len() as u64);
        header.set_mode(if *executable { 0o755 } else { 0o644 });
        header.set_mtime(0);
        header.set_uid(0);
        header.set_gid(0);
        archive
            .append_data(&mut header, path, bytes.as_slice())
            .map_err(at(out))?;
    }
    let bytes = archive.into_inner().map_err(at(out))?;
    fs::write(out, &bytes).map_err(at(out))?;
    Ok(digest(&bytes))
}

/// The `sha256:` digest of some bytes, as the catalog spells it.
#[must_use]
pub fn digest(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("sha256:{hex}")
}

/// The catalog entry that proposes one release.
///
/// `dependencies` is the release's list of `{ module, version }` requirements.
#[must_use]
#[implements("FR-023-AC-3")]
pub fn catalog_entry(
    manifest: &ModuleManifest,
    dependencies: &Value,
    artifacts: &[PlatformArtifact],
) -> Value {
    let contributions: Vec<Value> = manifest
        .commands
        .iter()
        .map(|command| json!({"key": {"kind": "command", "name": command.root}, "members": []}))
        .collect();
    let artifacts: Vec<Value> = artifacts
        .iter()
        .map(|artifact| {
            json!({
                "platform": artifact.platform,
                "digest": artifact.digest,
                "location": artifact.location,
            })
        })
        .collect();
    let id = manifest.id.to_string();
    let name = id.rsplit('/').next().unwrap_or_default();
    json!({
        "name": name,
        "version": manifest.version.to_string(),
        "contributions": ["command"],
        "release": {
            "artifacts": artifacts,
            "dependencies": dependencies,
            "contributions": contributions,
        },
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "in a test, a panic IS the failure report"
)]
mod tests {
    use ix_trace_rs::trace;

    use super::*;

    const MANIFEST: &str = r#"
manifest_version = 1
id = "agent-ix/demo"
version = "1.2.3"

[compatibility]
host = ">=0.1.0"

[[commands]]
root = "demo"
routes = [{ path = [], help = "Run", executable = { entrypoint = "bin/demo", mode = "passthrough" } }]
"#;

    fn manifest() -> ModuleManifest {
        ModuleManifest::parse(MANIFEST).unwrap()
    }

    fn binary(dir: &Path, executable: bool) -> Vec<ArchiveFile> {
        let source = dir.join("demo");
        fs::write(&source, b"binary").unwrap();
        vec![ArchiveFile {
            path: "bin/demo".to_owned(),
            source,
            executable,
        }]
    }

    #[trace("FR-023-AC-1")]
    #[test]
    fn equal_inputs_give_equal_archives() {
        let dir = tempfile::tempdir().unwrap();
        let files = binary(dir.path(), true);
        let (one, two) = (dir.path().join("one.tar"), dir.path().join("two.tar"));
        let first = write_archive(&manifest(), &files, &one).unwrap();
        let second = write_archive(&manifest(), &files, &two).unwrap();
        assert_eq!(first, second);
        assert_eq!(fs::read(&one).unwrap(), fs::read(&two).unwrap());
        assert!(String::from_utf8_lossy(&fs::read(&one).unwrap()).contains("1.2.3"));
    }

    #[trace("FR-023-AC-2")]
    #[test]
    fn a_missing_executable_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.tar");
        let result = write_archive(&manifest(), &binary(dir.path(), false), &out);
        assert!(matches!(result, Err(ModuleArchiveError::Entrypoint(_))));
        assert!(!out.exists());
    }

    #[trace("FR-023-AC-3")]
    #[test]
    fn the_entry_names_artifacts_dependencies_and_roots() {
        let dependencies = json!([{"module": "agent-ix/quire", "version": "^0.59"}]);
        let entry = catalog_entry(
            &manifest(),
            &dependencies,
            &[PlatformArtifact {
                platform: "linux/x86_64".to_owned(),
                digest: digest(b"x"),
                location: "demo.tar".to_owned(),
            }],
        );
        assert_eq!(entry["name"], "demo");
        assert_eq!(entry["release"]["dependencies"], dependencies);
        assert_eq!(entry["release"]["artifacts"][0]["platform"], "linux/x86_64");
        assert_eq!(entry["release"]["contributions"][0]["key"]["name"], "demo");
    }
}
