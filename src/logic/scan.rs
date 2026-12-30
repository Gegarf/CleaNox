use crate::format::display_path;
use crate::logic::progress::Progress;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub(crate) struct FileMatch {
    pub(crate) path: PathBuf,
    pub(crate) size: u64,
    pub(crate) modified: SystemTime,
    pub(crate) identity: FileIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileIdentity {
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(not(unix))]
    created: Option<SystemTime>,
}

impl FileIdentity {
    pub(crate) fn from_metadata(metadata: &Metadata) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Self {
                device: metadata.dev(),
                inode: metadata.ino(),
            }
        }
        #[cfg(not(unix))]
        Self {
            created: metadata.created().ok(),
        }
    }
}

/// Vérifie les composants du chemin du haut vers le bas avant toute canonicalisation.
pub(crate) fn directory_has_link(directory: &Path) -> io::Result<bool> {
    let ancestors: Vec<_> = directory.ancestors().collect();
    for ancestor in ancestors.into_iter().rev() {
        // Certaines racines UNC ne se prêtent pas à une interrogation de métadonnées.
        if ancestor.parent().is_some() && fs::symlink_metadata(ancestor)?.file_type().is_symlink() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn canonical_scan_root(directory: &Path) -> io::Result<PathBuf> {
    directory.canonicalize()
}

#[derive(Default)]
pub(crate) struct ScanOutcome {
    pub(crate) files: Vec<FileMatch>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
    pub(crate) files_scanned: usize,
}

/// Parcourt récursivement un dossier et collecte les fichiers ciblés et les erreurs d'accès.
pub(crate) fn scan_directory(
    directory: &Path,
    patterns: &[String],
    outcome: &mut ScanOutcome,
    progress: &Progress,
) {
    if progress.is_cancelled() {
        return;
    }
    let entries = match (|| {
        // L’entrée a pu devenir un lien depuis son énumération. Une racine UNC
        // peut être énumérée même si ses métadonnées ne sont pas accessibles.
        if directory.parent().is_some() && fs::symlink_metadata(directory)?.file_type().is_symlink()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "le dossier est un lien symbolique ou une jonction",
            ));
        }
        fs::read_dir(directory)
    })() {
        Ok(entries) => entries,
        Err(error) => {
            outcome
                .errors
                .push(format!("'{}' : {error}", display_path(directory)));
            return;
        }
    };

    for entry in entries {
        if progress.is_cancelled() {
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                outcome.errors.push(format!(
                    "lecture d'une entrée dans '{}' : {error}",
                    display_path(directory)
                ));
                continue;
            }
        };
        let path = entry.path();
        // Sous Windows, ces métadonnées viennent de l’énumération du dossier.
        // On n’ouvre pas le fichier et on ne lit pas son contenu, même pour OneDrive.
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                outcome.errors.push(format!(
                    "métadonnées de '{}' : {error}",
                    display_path(&path)
                ));
                continue;
            }
        };

        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            scan_directory(&path, patterns, outcome, progress);
        } else if metadata.is_file() {
            progress.advance();
            if !path_matches_patterns(&path, patterns) {
                continue;
            }
            match metadata.modified() {
                Ok(modified) => outcome.files.push(FileMatch {
                    path,
                    size: metadata.len(),
                    modified,
                    identity: FileIdentity::from_metadata(&metadata),
                }),
                Err(error) => outcome.errors.push(format!(
                    "date de modification de '{}' : {error}",
                    display_path(&path)
                )),
            }
        }
    }
}

fn is_target_file_name(name: &std::ffi::OsStr, patterns: &[String]) -> bool {
    let name = name.to_string_lossy();
    patterns
        .iter()
        .any(|pattern| wildcard_matches(pattern, name.as_ref()))
}

pub(crate) fn path_matches_patterns(path: &Path, patterns: &[String]) -> bool {
    path.file_name()
        .is_some_and(|name| is_target_file_name(name, patterns))
}

fn wildcard_matches(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let value: Vec<char> = value.to_lowercase().chars().collect();
    let (mut pattern_index, mut value_index) = (0, 0);
    let mut star_index = None;
    let mut star_match_index = 0;

    while value_index < value.len() {
        if pattern_index < pattern.len()
            && pattern[pattern_index] != '*'
            && pattern[pattern_index] == value[value_index]
        {
            pattern_index += 1;
            value_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == '*' {
            star_index = Some(pattern_index);
            pattern_index += 1;
            star_match_index = value_index;
        } else if let Some(star_index) = star_index {
            pattern_index = star_index + 1;
            star_match_index += 1;
            value_index = star_match_index;
        } else {
            return false;
        }
    }

    while pattern_index < pattern.len() && pattern[pattern_index] == '*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

#[cfg(all(test, any(unix, windows)))]
pub(crate) fn make_test_directory_link(target: &Path, link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        let output = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType Junction -Path $env:CLEANOX_TEST_LINK -Target $env:CLEANOX_TEST_TARGET -ErrorAction Stop | Out-Null",
            ])
            .env("CLEANOX_TEST_LINK", link)
            .env("CLEANOX_TEST_TARGET", target)
            .output()?;
        if output.status.success() {
            Ok(())
        } else {
            Err(io::Error::other(String::from_utf8_lossy(&output.stderr)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(unix, windows))]
    #[test]
    fn scan_does_not_follow_directory_links_or_junctions() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let source = root.join("source");
        let target = root.join("cible");
        fs::create_dir(&source)?;
        fs::create_dir(&target)?;
        fs::write(source.join("visible.wmv"), "témoin")?;
        fs::write(target.join("cache.wmv"), "fichier hors du dossier")?;

        // PowerShell reçoit des chemins ordinaires pour la création de la jonction.
        let link = source.join("lien");
        make_test_directory_link(&temp.path().join("cible"), &temp.path().join("source/lien"))?;
        assert!(fs::symlink_metadata(&link)?.file_type().is_symlink());

        let mut outcome = ScanOutcome::default();
        scan_directory(
            &source,
            &["*.wmv".into()],
            &mut outcome,
            &Progress::default(),
        );
        assert!(outcome.errors.is_empty());
        assert_eq!(outcome.files.len(), 1);
        assert_eq!(outcome.files[0].path, source.join("visible.wmv"));
        Ok(())
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn resolves_a_selected_directory_link_or_junction() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let target = temp.path().join("cible");
        let nested = target.join("sous-dossier");
        fs::create_dir_all(&nested)?;
        fs::write(nested.join("visible.wmv"), "témoin")?;
        let link = temp.path().join("lien");
        make_test_directory_link(&target, &link)?;

        assert_eq!(canonical_scan_root(&link)?, target.canonicalize()?);
        let root = canonical_scan_root(&link.join("sous-dossier"))?;
        assert_eq!(root, nested.canonicalize()?);

        let mut outcome = ScanOutcome::default();
        scan_directory(&root, &["*.wmv".into()], &mut outcome, &Progress::default());
        assert!(outcome.errors.is_empty());
        assert_eq!(outcome.files.len(), 1);
        assert_eq!(outcome.files[0].path, root.join("visible.wmv"));
        Ok(())
    }

    #[test]
    fn matches_names_with_stars_and_without_case() {
        assert!(wildcard_matches("*.WMV", "clip.wmv"));
        assert!(wildcard_matches("*É**x*", "déXter"));
        assert!(wildcard_matches("audio.ndf", "AUDIO.NDF"));
        assert!(!wildcard_matches("a*b*c", "abxd"));
        assert!(!wildcard_matches("?.wmv", "x.wmv"));
        assert!(wildcard_matches("*", ""));
    }
}
