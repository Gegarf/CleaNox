use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug)]
pub(crate) struct FileMatch {
    pub(crate) path: PathBuf,
    pub(crate) size: u64,
    pub(crate) modified: SystemTime,
}

pub(crate) struct ScanOutcome {
    pub(crate) files: Vec<FileMatch>,
    pub(crate) errors: Vec<String>,
}

/// Parcourt récursivement un dossier et collecte les fichiers ciblés et les erreurs d'accès.
pub(crate) fn scan_directory(
    directory: &Path,
    patterns: &[String],
    files: &mut Vec<FileMatch>,
    errors: &mut Vec<String>,
) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(format!("'{}' : {error}", directory.display()));
            return;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(format!(
                    "lecture d'une entrée dans '{}' : {error}",
                    directory.display()
                ));
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                errors.push(format!("type de '{}' : {error}", path.display()));
                continue;
            }
        };

        if file_type.is_dir() {
            scan_directory(&path, patterns, files, errors);
        } else if file_type.is_file()
            && path
                .file_name()
                .is_some_and(|name| is_target_file_name(name, patterns))
        {
            match fs::metadata(&path) {
                Ok(metadata) => match metadata.modified() {
                    Ok(modified) => files.push(FileMatch {
                        path,
                        size: metadata.len(),
                        modified,
                    }),
                    Err(error) => errors.push(format!(
                        "date de modification de '{}' : {error}",
                        path.display()
                    )),
                },
                Err(error) => errors.push(format!("métadonnées de '{}' : {error}", path.display())),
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
