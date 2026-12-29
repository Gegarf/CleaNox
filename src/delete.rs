use crate::scan::path_matches_patterns;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io};

pub(crate) const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

pub(crate) fn days(count: u64) -> Duration {
    Duration::from_secs(count * SECONDS_PER_DAY)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeleteMode {
    All,
    OlderThan(Duration),
}

impl DeleteMode {
    pub(crate) fn setting_value(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::OlderThan(age) if age == days(30) => "30",
            Self::OlderThan(age) if age == days(90) => "90",
            Self::OlderThan(_) => "180",
        }
    }

    pub(crate) fn from_setting_value(value: &str) -> io::Result<Self> {
        match value {
            "all" => Ok(Self::All),
            "30" => Ok(Self::OlderThan(days(30))),
            "90" => Ok(Self::OlderThan(days(90))),
            "180" => Ok(Self::OlderThan(days(180))),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "critère de suppression enregistré invalide",
            )),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Tous les fichiers",
            Self::OlderThan(age) if age == days(30) => "Plus d'un mois",
            Self::OlderThan(age) if age == days(90) => "Plus de 3 mois",
            Self::OlderThan(_) => "Plus de 6 mois",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::All => "tous les fichiers trouvés",
            Self::OlderThan(age) if age == days(30) => {
                "les fichiers modifiés il y a au moins 30 jours"
            }
            Self::OlderThan(age) if age == days(90) => {
                "les fichiers modifiés il y a au moins 90 jours"
            }
            Self::OlderThan(_) => "les fichiers modifiés il y a au moins 180 jours",
        }
    }
}

pub(crate) struct DeleteOutcome {
    pub(crate) deleted: Vec<PathBuf>,
    pub(crate) errors: Vec<String>,
}

/// Détermine si la date de modification correspond au critère de suppression.
pub(crate) fn is_eligible(modified: SystemTime, mode: DeleteMode, now: SystemTime) -> bool {
    match mode {
        DeleteMode::All => true,
        DeleteMode::OlderThan(age) => now
            .checked_sub(age)
            .is_some_and(|cutoff| modified <= cutoff),
    }
}

/// Revalide le fichier juste avant sa suppression pour éviter une suppression obsolète.
pub(crate) fn delete_if_still_eligible(
    path: &Path,
    mode: DeleteMode,
    patterns: &[String],
) -> io::Result<bool> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() || !path_matches_patterns(path, patterns) {
        return Ok(false);
    }

    let modified = metadata.modified()?;
    if !is_eligible(modified, mode, SystemTime::now()) {
        return Ok(false);
    }

    fs::remove_file(path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eligibility_includes_the_cutoff() {
        let now = SystemTime::UNIX_EPOCH + days(100);
        let cutoff = now - days(90);
        let mode = DeleteMode::OlderThan(days(90));
        assert!(is_eligible(cutoff, mode, now));
        assert!(!is_eligible(cutoff + Duration::from_secs(1), mode, now));
        assert!(is_eligible(now + days(1), DeleteMode::All, now));
    }

    #[test]
    fn deletes_only_a_regular_matching_eligible_file() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("clip.wmv");
        fs::write(&path, "test")?;
        let patterns = vec!["*.wmv".into()];
        assert!(!delete_if_still_eligible(
            &path,
            DeleteMode::OlderThan(days(90)),
            &patterns
        )?);
        assert!(!delete_if_still_eligible(
            &path,
            DeleteMode::All,
            &["audio.ndf".into()]
        )?);
        assert!(path.is_file());
        assert!(delete_if_still_eligible(&path, DeleteMode::All, &patterns)?);
        assert_eq!(
            delete_if_still_eligible(&path, DeleteMode::All, &patterns)
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
        fs::create_dir(&path)?;
        assert!(!delete_if_still_eligible(
            &path,
            DeleteMode::All,
            &patterns
        )?);
        Ok(())
    }
}
