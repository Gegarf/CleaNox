use crate::format::display_path;
use crate::logic::progress::Progress;
use crate::logic::scan::{FileIdentity, FileMatch, directory_has_link, path_matches_patterns};
use std::collections::HashSet;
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
            "60" | "90" => Ok(Self::OlderThan(days(90))),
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

pub(crate) struct DeletePlan {
    pub(crate) root: PathBuf,
    pub(crate) files: Vec<FileMatch>,
    pub(crate) mode: DeleteMode,
    pub(crate) patterns: Vec<String>,
    pub(crate) destination: Destination,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    Trash,
    Permanent,
}

#[derive(Default)]
pub(crate) struct DeleteOutcome {
    pub(crate) deleted: HashSet<PathBuf>,
    pub(crate) cancelled: bool,
    pub(crate) processed: usize,
    pub(crate) total: usize,
    pub(crate) unavailable: Vec<UnavailableFile>,
    pub(crate) skipped: usize,
    pub(crate) errors: Vec<String>,
}

pub(crate) struct UnavailableFile {
    pub(crate) file: FileMatch,
    pub(crate) reason: &'static str,
}

enum TrashFailure {
    #[cfg_attr(not(any(windows, test)), expect(dead_code))]
    Unavailable(&'static str),
    Failed(String),
}

impl DeleteOutcome {
    fn record_trash_failure(&mut self, file: FileMatch, failure: TrashFailure) {
        let path = display_path(&file.path);
        match failure {
            TrashFailure::Unavailable(reason) => {
                self.errors.push(format!(
                    "{path} : mise à la corbeille impossible ({reason})"
                ));
                self.unavailable.push(UnavailableFile { file, reason });
            }
            TrashFailure::Failed(reason) => {
                self.errors.push(format!(
                    "{path} : mise à la corbeille impossible ({reason})"
                ));
            }
        }
    }
}

enum DeleteResult {
    Deleted,
    Skipped(&'static str),
    TrashFailed(trash::Error),
}

impl DeletePlan {
    pub(crate) fn execute(self, progress: &Progress) -> DeleteOutcome {
        let Self {
            root,
            files,
            mode,
            patterns,
            destination,
        } = self;
        let mut outcome = DeleteOutcome {
            total: files.len(),
            ..DeleteOutcome::default()
        };
        for file in files {
            if progress.is_cancelled() {
                outcome.cancelled = true;
                break;
            }
            match delete_if_still_eligible(&file, &root, mode, &patterns, destination) {
                Ok(DeleteResult::Deleted) => {
                    outcome.deleted.insert(file.path);
                }
                Ok(DeleteResult::Skipped(reason)) => {
                    outcome.skipped += 1;
                    outcome
                        .errors
                        .push(format!("{} : {reason}", display_path(&file.path)));
                }
                Ok(DeleteResult::TrashFailed(error)) => {
                    outcome.record_trash_failure(file, classify_trash_error(&error));
                }
                Err(error) => outcome
                    .errors
                    .push(format!("{} : {error}", display_path(&file.path))),
            }
            progress.advance();
        }
        outcome.processed = progress.processed();
        outcome
    }

    pub(crate) fn total_size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    pub(crate) fn warnings(&self) -> Vec<&'static str> {
        let mut warnings = Vec::new();
        if self.root.parent().is_none() {
            warnings.push("Ce dossier est la racine d’un disque ou d’un partage.");
        }

        let system_paths = [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(["/etc", "/usr", "/var", "/System", "/Library"].map(PathBuf::from));
        if system_paths
            .filter_map(|path| path.canonicalize().ok())
            .any(|path| self.root.starts_with(path))
        {
            warnings.push("Le dossier analysé est un dossier système ou se trouve dans celui-ci.");
        }

        if let Some(warning) = ["USERPROFILE", "HOME"]
            .into_iter()
            .filter_map(std::env::var_os)
            .filter_map(|path| fs::canonicalize(PathBuf::from(path)).ok())
            .find_map(|home| user_home_warning(&self.root, &home))
        {
            warnings.push(warning);
        }

        if self.patterns.iter().any(|pattern| {
            pattern.contains('*')
                && pattern
                    .chars()
                    .filter(|character| character.is_alphanumeric())
                    .count()
                    <= 2
        }) {
            warnings.push("Un motif très large peut sélectionner des fichiers sans rapport.");
        }
        warnings
    }
}

fn user_home_warning(root: &Path, home: &Path) -> Option<&'static str> {
    if home == root {
        Some("L’analyse couvre tout le dossier utilisateur.")
    } else if home.starts_with(root) {
        Some("Le dossier analysé contient tout le dossier utilisateur.")
    } else {
        None
    }
}

fn classify_trash_error(error: &trash::Error) -> TrashFailure {
    #[cfg(windows)]
    match error {
        // trash 5.4.2 expose directement le HRESULT du shell dans Error::Os.
        trash::Error::Os { code, .. } => return classify_windows_trash_error(*code as u32),
        trash::Error::CanonicalizePath { original } => {
            return TrashFailure::Failed(format!(
                "impossible de résoudre {}",
                display_path(original)
            ));
        }
        trash::Error::CouldNotAccess { target } => {
            return TrashFailure::Failed(format!(
                "impossible d’accéder à {}",
                display_path(Path::new(target)),
            ));
        }
        _ => {}
    }
    TrashFailure::Failed(error.to_string())
}

#[cfg(any(windows, test))]
fn classify_windows_trash_error(code: u32) -> TrashFailure {
    const RECYCLE_FORCE_NUKE: u32 = 0x8027_0036;
    const RECYCLE_SIZE_TOO_BIG: u32 = 0x8027_0037;
    const RECYCLE_BIN_NOT_FOUND: u32 = 0x8027_003A;
    let message = match code {
        RECYCLE_FORCE_NUKE => {
            return TrashFailure::Unavailable("Corbeille indisponible sur ce support");
        }
        RECYCLE_SIZE_TOO_BIG => {
            return TrashFailure::Unavailable("Fichier trop volumineux pour la corbeille");
        }
        RECYCLE_BIN_NOT_FOUND => {
            return TrashFailure::Unavailable("Corbeille introuvable ou indisponible");
        }
        0x8007_0020 | 0x8007_0021 | 0x8027_0027 | 0x8027_0028 => {
            "fichier utilisé par un autre processus"
        }
        0x8007_0005 | 0x8027_0021 | 0x8027_0022 | 0x8027_003F => "accès refusé",
        0x8007_04C7 | 0x8027_0000 | 0x8027_0001 => "opération annulée",
        0x8007_04EC | 0x8027_0048 | 0x8027_004A | 0x8027_004C | 0x8027_004E | 0x8027_004F => {
            "opération bloquée par une stratégie Windows"
        }
        0x8027_0038 => "chemin trop long pour la corbeille",
        _ => return TrashFailure::Failed(format!("erreur Windows 0x{code:08X}")),
    };
    TrashFailure::Failed(format!("{message} (0x{code:08X})"))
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

/// Revalide le fichier confirmé avant d’appeler le système de fichiers.
fn delete_if_still_eligible(
    file: &FileMatch,
    root: &Path,
    mode: DeleteMode,
    patterns: &[String],
    destination: Destination,
) -> io::Result<DeleteResult> {
    let path = &file.path;
    let Some(parent) = path.parent().filter(|parent| parent.starts_with(root)) else {
        return Ok(DeleteResult::Skipped("hors du dossier analysé"));
    };
    let checked_parent = directory_has_link(parent).and_then(|has_link| {
        if has_link {
            return Ok(false);
        }
        parent.canonicalize().map(|canonical| canonical == parent)
    });
    match checked_parent {
        Ok(true) => {}
        Ok(false) => return Ok(DeleteResult::Skipped("un dossier du chemin a été redirigé")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DeleteResult::Skipped("fichier disparu"));
        }
        Err(error) => return Err(error),
    }

    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DeleteResult::Skipped("fichier disparu"));
        }
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || !path_matches_patterns(path, patterns)
    {
        return Ok(DeleteResult::Skipped("chemin ou type de fichier modifié"));
    }

    let modified = metadata.modified()?;
    if !is_eligible(modified, mode, SystemTime::now()) {
        return Ok(DeleteResult::Skipped("fichier devenu non éligible"));
    }
    if modified != file.modified
        || metadata.len() != file.size
        || FileIdentity::from_metadata(&metadata) != file.identity
    {
        return Ok(DeleteResult::Skipped(
            "fichier modifié ou remplacé depuis l’analyse",
        ));
    }

    match destination {
        Destination::Trash => match trash::delete(path) {
            Ok(()) => Ok(DeleteResult::Deleted),
            Err(error) => Ok(DeleteResult::TrashFailed(error)),
        },
        Destination::Permanent => {
            fs::remove_file(path)?;
            Ok(DeleteResult::Deleted)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_recycle_bin_errors_allow_permanent_deletion() {
        for code in [0x8027_0036, 0x8027_0037, 0x8027_003A] {
            assert!(matches!(
                classify_windows_trash_error(code),
                TrashFailure::Unavailable(_)
            ));
        }
        for code in [
            0x8007_0020, // partage verrouillé par un processus
            0x8027_0027, // verrouillage signalé par le shell
            0x8007_0005, // accès refusé
            0x8027_0048, // stratégie Windows
            0x8007_04C7, // annulation
            0x8027_0035, // échec inconnu de la corbeille
            0x8027_0038, // chemin trop long
            0x8000_4002, // interface COM indisponible, motif ambigu
        ] {
            assert!(matches!(
                classify_windows_trash_error(code),
                TrashFailure::Failed(_)
            ));
        }
    }

    #[test]
    fn fallback_keeps_only_the_failed_file_with_its_recycle_bin_reason() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let mut outcome = DeleteOutcome::default();
        for (name, code) in [("ouvert.wmv", 0x8007_0020), ("volumineux.wmv", 0x8027_0037)] {
            let path = temp.path().join(name);
            fs::write(&path, "test")?;
            let metadata = fs::symlink_metadata(&path)?;
            let file = FileMatch {
                path,
                size: metadata.len(),
                modified: metadata.modified()?,
                identity: FileIdentity::from_metadata(&metadata),
            };
            outcome.record_trash_failure(file, classify_windows_trash_error(code));
        }
        assert_eq!(outcome.unavailable.len(), 1);
        assert!(outcome.unavailable[0].file.path.ends_with("volumineux.wmv"));
        assert_eq!(
            outcome.unavailable[0].reason,
            "Fichier trop volumineux pour la corbeille"
        );
        assert_eq!(outcome.errors.len(), 2);
        assert!(outcome.errors[0].contains("fichier utilisé"));
        Ok(())
    }

    #[test]
    fn warns_about_the_whole_user_folder_and_its_ancestors() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let users = root.join("Users");
        let home = users.join("Demo");
        let videos = home.join("Videos");
        let sibling = root.join("Users-Archives");
        fs::create_dir_all(&videos)?;
        fs::create_dir(&sibling)?;

        assert_eq!(
            user_home_warning(&home, &home),
            Some("L’analyse couvre tout le dossier utilisateur."),
        );
        assert_eq!(
            user_home_warning(&users, &home),
            Some("Le dossier analysé contient tout le dossier utilisateur."),
        );
        assert_eq!(user_home_warning(&videos, &home), None);
        assert_eq!(user_home_warning(&sibling, &home), None);
        Ok(())
    }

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
    fn processes_only_the_confirmed_plan_and_honours_cancellation() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().canonicalize()?;
        let path = root.join("confirme.wmv");
        fs::write(&path, "test")?;
        let other = root.join("autre.wmv");
        let metadata = fs::metadata(&path)?;
        let file = FileMatch {
            path: path.clone(),
            size: metadata.len(),
            modified: metadata.modified()?,
            identity: FileIdentity::from_metadata(&metadata),
        };
        let plan = || DeletePlan {
            root: root.clone(),
            files: vec![file.clone()],
            mode: DeleteMode::All,
            patterns: vec!["*.wmv".into()],
            destination: Destination::Permanent,
        };
        let confirmed = plan();
        fs::write(&other, "ajout après confirmation")?;
        let progress = Progress::default();
        progress.cancel();
        let cancelled = plan().execute(&progress);
        assert!(cancelled.cancelled);
        assert_eq!(cancelled.processed, 0);
        assert!(path.is_file());

        let completed = confirmed.execute(&Progress::default());
        assert_eq!(completed.deleted, HashSet::from([path]));
        assert_eq!(completed.processed, 1);
        assert!(other.is_file());
        Ok(())
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn deletion_rejects_a_parent_replaced_with_a_link_or_junction() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let original = root.join("original");
        let moved = root.join("deplace");
        fs::create_dir(&original)?;
        let path = original.join("clip.wmv");
        fs::write(&path, "test")?;
        let metadata = fs::symlink_metadata(&path)?;
        let file = FileMatch {
            path,
            size: metadata.len(),
            modified: metadata.modified()?,
            identity: FileIdentity::from_metadata(&metadata),
        };

        // L’identité et les métadonnées du fichier restent identiques après le déplacement.
        fs::rename(&original, &moved)?;
        crate::logic::scan::make_test_directory_link(
            &temp.path().join("deplace"),
            &temp.path().join("original"),
        )?;
        let result = delete_if_still_eligible(
            &file,
            &root,
            DeleteMode::All,
            &["*.wmv".into()],
            Destination::Permanent,
        )?;
        assert!(matches!(
            result,
            DeleteResult::Skipped("un dossier du chemin a été redirigé")
        ));
        assert!(moved.join("clip.wmv").is_file());
        Ok(())
    }

    #[test]
    fn deletes_only_a_regular_matching_eligible_file() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().canonicalize()?;
        let path = root.join("clip.wmv");
        fs::write(&path, "test")?;
        let metadata = fs::metadata(&path)?;
        let file = FileMatch {
            path: path.clone(),
            size: metadata.len(),
            modified: metadata.modified()?,
            identity: FileIdentity::from_metadata(&metadata),
        };
        let patterns = vec!["*.wmv".into()];
        let delete = |mode, patterns: &[String]| {
            delete_if_still_eligible(&file, &root, mode, patterns, Destination::Permanent)
        };
        assert!(matches!(
            delete(DeleteMode::OlderThan(days(90)), &patterns)?,
            DeleteResult::Skipped("fichier devenu non éligible")
        ));
        assert!(matches!(
            delete(DeleteMode::All, &["audio.ndf".into()])?,
            DeleteResult::Skipped(_)
        ));
        fs::write(&path, "test modifié")?;
        assert!(matches!(
            delete(DeleteMode::All, &patterns)?,
            DeleteResult::Skipped(_)
        ));

        // Un fichier modifié peut être supprimé après une nouvelle analyse.
        let metadata = fs::metadata(&path)?;
        let file = FileMatch {
            size: metadata.len(),
            modified: metadata.modified()?,
            identity: FileIdentity::from_metadata(&metadata),
            ..file
        };
        let delete = || {
            delete_if_still_eligible(
                &file,
                &root,
                DeleteMode::All,
                &patterns,
                Destination::Permanent,
            )
        };
        let other = root.join("autre.wmv");
        fs::write(&other, "test")?;
        assert!(matches!(delete()?, DeleteResult::Deleted));
        assert!(other.is_file());
        assert!(matches!(
            delete()?,
            DeleteResult::Skipped("fichier disparu")
        ));
        fs::create_dir(&path)?;
        assert!(matches!(delete()?, DeleteResult::Skipped(_)));
        Ok(())
    }
}
