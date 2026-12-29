use crate::progress::Progress;
use std::fs::{self, Metadata};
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

pub(crate) fn is_link_or_reparse_point(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

#[derive(Default)]
pub(crate) struct ScanOutcome {
    pub(crate) files: Vec<FileMatch>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
    pub(crate) visited: usize,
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
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            outcome
                .errors
                .push(format!("'{}' : {error}", directory.display()));
            return;
        }
    };

    for entry in entries {
        if progress.is_cancelled() {
            break;
        }
        progress.advance();
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                outcome.errors.push(format!(
                    "lecture d'une entrée dans '{}' : {error}",
                    directory.display()
                ));
                continue;
            }
        };
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                outcome
                    .errors
                    .push(format!("métadonnées de '{}' : {error}", path.display()));
                continue;
            }
        };

        if is_link_or_reparse_point(&metadata) {
            continue;
        }
        if metadata.is_dir() {
            scan_directory(&path, patterns, outcome, progress);
        } else if metadata.is_file() && path_matches_patterns(&path, patterns) {
            match metadata.modified() {
                Ok(modified) => outcome.files.push(FileMatch {
                    path,
                    size: metadata.len(),
                    modified,
                    identity: FileIdentity::from_metadata(&metadata),
                }),
                Err(error) => outcome.errors.push(format!(
                    "date de modification de '{}' : {error}",
                    path.display()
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

#[cfg(test)]
mod tests {
    use super::*;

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
