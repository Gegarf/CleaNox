pub(crate) mod ui;

use crate::logic::delete::{
    DeleteMode, DeleteOutcome, DeletePlan, Destination, UnavailableFile, days, is_eligible,
};
use crate::format::display_path;
use crate::logic::progress::Progress;
use crate::logic::scan::{FileMatch, ScanOutcome, canonical_scan_root, scan_directory};
use crate::logic::settings::{
    default_file_patterns, default_folder, load_dark_mode, load_file_patterns,
    load_last_delete_mode, load_last_scanned_folder, save_file_patterns, save_last_scanned_folder,
    validate_file_pattern,
};
use crate::update::{
    AvailableUpdate, ReleaseAvailability, check_latest_release,
};
use crate::update::install::download_and_install_update;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::SystemTime;

const FOLDER_LOAD_ERROR: &str = "Impossible de charger le dernier dossier :";
const FOLDER_SAVE_ERROR: &str = "Impossible d'enregistrer le dernier dossier :";
const FOLDER_OPEN_ERROR: &str = "Impossible d'ouvrir le dossier :";
const FOLDER_INVALID_ERROR: &str = "Le chemin «";
const MODE_LOAD_ERROR: &str = "Impossible de charger le dernier critère :";
const MODE_SAVE_ERROR: &str = "Impossible d'enregistrer le dernier critère :";
const THEME_LOAD_ERROR: &str = "Impossible de charger le thème :";
const THEME_SAVE_ERROR: &str = "Impossible d'enregistrer le thème :";
const PATTERNS_LOAD_ERROR: &str = "Impossible de charger les types de fichiers :";

fn load_setting<T>(
    errors: &mut Vec<String>,
    prefix: &str,
    load: impl FnOnce() -> std::io::Result<Option<T>>,
    default: impl FnOnce() -> T,
) -> T {
    match load() {
        Ok(Some(value)) => value,
        Ok(None) => default(),
        Err(error) => {
            errors.push(format!("{prefix} {error}"));
            default()
        }
    }
}

fn update_settings_error(current: &mut Option<String>, prefix: &str, message: Option<String>) {
    let mut errors: Vec<String> = current
        .take()
        .unwrap_or_default()
        .lines()
        .filter(|error| !error.starts_with(prefix))
        .map(str::to_owned)
        .collect();
    if let Some(message) = message {
        errors.push(message);
    }
    *current = (!errors.is_empty()).then(|| errors.join("\n"));
}

fn validate_pattern_input(
    patterns: &[String],
    input: &str,
    exclude_index: Option<usize>,
) -> Result<String, String> {
    let pattern = input.trim().to_owned();
    validate_file_pattern(&pattern).map_err(|error| error.to_string())?;
    if patterns.iter().enumerate().any(|(index, existing)| {
        Some(index) != exclude_index && existing.eq_ignore_ascii_case(&pattern)
    }) {
        return Err("Ce motif existe déjà.".to_owned());
    }
    Ok(pattern)
}

fn poll_task<T, R>(
    task: &mut Option<T>,
    try_recv: impl FnOnce(&T) -> Result<R, TryRecvError>,
) -> Option<Result<R, TryRecvError>> {
    let result = try_recv(task.as_ref()?);
    if !matches!(&result, Err(TryRecvError::Empty)) {
        *task = None;
    }
    Some(result)
}

enum PatternAction {
    Save,
    Cancel,
    Remove(usize),
    Edit(usize),
}

struct FileTask<T> {
    receiver: Receiver<T>,
    progress: Arc<Progress>,
    total: usize,
}

#[derive(Default)]
struct FileStats {
    total_size: u64,
    eligible_count: usize,
    eligible_size: u64,
    computed_at: Option<SystemTime>,
    next_eligible: Option<SystemTime>,
}

impl FileStats {
    fn new(files: &[FileMatch], mode: DeleteMode, now: SystemTime) -> Self {
        let mut stats = Self {
            computed_at: Some(now),
            ..Self::default()
        };
        for file in files {
            stats.total_size += file.size;
            if is_eligible(file.modified, mode, now) {
                stats.eligible_count += 1;
                stats.eligible_size += file.size;
            } else if let DeleteMode::OlderThan(age) = mode
                && let Some(next) = file.modified.checked_add(age)
            {
                stats.next_eligible = Some(stats.next_eligible.map_or(next, |old| old.min(next)));
            }
        }
        stats
    }
}

struct DeleteConfirmation {
    warnings: Vec<&'static str>,
    total_size: u64,
    plan: DeletePlan,
    permanent_reasons: Vec<&'static str>,
}

impl DeleteConfirmation {
    fn new(plan: DeletePlan, permanent_reasons: Vec<&'static str>) -> Self {
        Self {
            warnings: plan.warnings(),
            total_size: plan.total_size(),
            plan,
            permanent_reasons,
        }
    }

    fn permanent(mut plan: DeletePlan, unavailable: Vec<UnavailableFile>) -> Self {
        let (files, reasons) = unavailable
            .into_iter()
            .map(|unavailable| (unavailable.file, unavailable.reason))
            .unzip();
        plan.files = files;
        plan.destination = Destination::Permanent;
        Self::new(plan, reasons)
    }
}

pub(crate) struct CleaNoxApp {
    folder: String,
    dark_mode: bool,
    options_open: bool,
    help_open: bool,
    update_check_receiver: Option<Receiver<Result<ReleaseAvailability, String>>>,
    update_download_receiver: Option<Receiver<Result<(), String>>>,
    available_update: Option<AvailableUpdate>,
    update_status: Option<String>,
    update_should_exit: bool,
    file_patterns: Vec<String>,
    new_pattern: String,
    editing_pattern: Option<usize>,
    pattern_draft: String,
    options_message: Option<(String, bool)>,
    settings_error: Option<String>,
    files: Vec<FileMatch>,
    scan_errors: Vec<String>,
    mode: DeleteMode,
    scan_task: Option<FileTask<ScanOutcome>>,
    scan_summary: Option<String>,
    scan_cancelled: bool,
    delete_task: Option<FileTask<DeleteOutcome>>,
    scanned_root: Option<PathBuf>,
    confirm_delete: Option<DeleteConfirmation>,
    delete_plan: Option<DeletePlan>,
    delete_summaries: Vec<String>,
    stats: FileStats,
    window_centered: bool,
}

impl Default for CleaNoxApp {
    fn default() -> Self {
        let mut settings_errors = Vec::new();
        let folder = load_setting(
            &mut settings_errors,
            FOLDER_LOAD_ERROR,
            load_last_scanned_folder,
            || default_folder().to_string_lossy().into_owned(),
        );
        let mode = load_setting(
            &mut settings_errors,
            MODE_LOAD_ERROR,
            load_last_delete_mode,
            || DeleteMode::OlderThan(days(90)),
        );
        let file_patterns = load_setting(
            &mut settings_errors,
            PATTERNS_LOAD_ERROR,
            load_file_patterns,
            default_file_patterns,
        );
        let dark_mode = load_dark_mode().unwrap_or_else(|error| {
            settings_errors.push(format!("{THEME_LOAD_ERROR} {error}"));
            true
        });
        let settings_error = (!settings_errors.is_empty()).then(|| settings_errors.join("\n"));
        Self {
            folder,
            dark_mode,
            options_open: false,
            help_open: false,
            update_check_receiver: None,
            update_download_receiver: None,
            available_update: None,
            update_status: None,
            update_should_exit: false,
            file_patterns,
            new_pattern: String::new(),
            editing_pattern: None,
            pattern_draft: String::new(),
            options_message: None,
            settings_error,
            files: Vec::new(),
            scan_errors: Vec::new(),
            mode,
            scan_task: None,
            scan_summary: None,
            scan_cancelled: false,
            delete_task: None,
            scanned_root: None,
            confirm_delete: None,
            delete_plan: None,
            delete_summaries: Vec::new(),
            stats: FileStats::default(),
            window_centered: false,
        }
    }
}

impl CleaNoxApp {
    fn is_busy(&self) -> bool {
        self.scan_task.is_some()
            || self.delete_task.is_some()
            || self.confirm_delete.is_some()
            || self.update_download_receiver.is_some()
    }

    pub(crate) fn dark_mode(&self) -> bool {
        self.dark_mode
    }

    fn refresh_stats(&mut self, now: SystemTime) {
        self.stats = FileStats::new(&self.files, self.mode, now);
    }

    fn invalidate_results(&mut self) {
        self.scanned_root = None;
        self.files.clear();
        self.scan_errors.clear();
        self.confirm_delete = None;
        self.delete_summaries.clear();
        self.scan_summary = None;
        self.scan_cancelled = false;
        self.stats = FileStats::default();
    }

    fn add_file_pattern(&mut self) {
        let pattern = match validate_pattern_input(&self.file_patterns, &self.new_pattern, None) {
            Ok(pattern) => pattern,
            Err(message) => {
                self.options_message = Some((message, true));
                return;
            }
        };

        let mut patterns = self.file_patterns.clone();
        patterns.push(pattern);
        if self.store_file_patterns(patterns) {
            self.new_pattern.clear();
        }
    }

    fn save_file_pattern_edit(&mut self) {
        let Some(index) = self.editing_pattern else {
            return;
        };
        let pattern =
            match validate_pattern_input(&self.file_patterns, &self.pattern_draft, Some(index)) {
                Ok(pattern) => pattern,
                Err(message) => {
                    self.options_message = Some((message, true));
                    return;
                }
            };

        let mut patterns = self.file_patterns.clone();
        patterns[index] = pattern;
        if self.store_file_patterns(patterns) {
            self.editing_pattern = None;
            self.pattern_draft.clear();
        }
    }

    fn remove_file_pattern(&mut self, index: usize) {
        let mut patterns = self.file_patterns.clone();
        patterns.remove(index);
        if self.store_file_patterns(patterns) {
            self.editing_pattern = match self.editing_pattern {
                Some(editing) if editing == index => None,
                Some(editing) if editing > index => Some(editing - 1),
                editing => editing,
            };
            if self.editing_pattern.is_none() {
                self.pattern_draft.clear();
            }
        }
    }

    fn store_file_patterns(&mut self, patterns: Vec<String>) -> bool {
        if self.is_busy() {
            self.options_message =
                Some(("Attendez la fin de l’opération en cours.".to_owned(), true));
            return false;
        }
        match save_file_patterns(&patterns) {
            Ok(()) => {
                self.file_patterns = patterns;
                self.invalidate_results();
                self.clear_settings_error(PATTERNS_LOAD_ERROR);
                self.options_message = Some((
                    "Motifs enregistrés. Relancez l’analyse pour actualiser les résultats."
                        .to_owned(),
                    false,
                ));
                true
            }
            Err(error) => {
                self.options_message = Some((
                    format!("Impossible d’enregistrer les motifs : {error}"),
                    true,
                ));
                false
            }
        }
    }

    fn clear_settings_error(&mut self, prefix: &str) {
        update_settings_error(&mut self.settings_error, prefix, None);
    }

    fn set_settings_error(&mut self, prefix: &str, message: String) {
        update_settings_error(&mut self.settings_error, prefix, Some(message));
    }

    /// Vérifie le dossier choisi puis lance son analyse en arrière-plan.
    fn start_scan(&mut self) {
        let root = PathBuf::from(self.folder.trim());
        let scan_root = match canonical_scan_root(&root) {
            Ok(path) if path.is_dir() => path,
            Ok(_) => {
                self.set_settings_error(
                    FOLDER_INVALID_ERROR,
                    format!(
                        "Le chemin « {} » n'est pas un dossier.",
                        display_path(&root)
                    ),
                );
                return;
            }
            Err(error) => {
                self.set_settings_error(FOLDER_OPEN_ERROR, format!("{FOLDER_OPEN_ERROR} {error}"));
                return;
            }
        };

        self.clear_settings_error(FOLDER_INVALID_ERROR);
        self.clear_settings_error(FOLDER_OPEN_ERROR);
        match save_last_scanned_folder(&root) {
            Ok(()) => {
                self.clear_settings_error(FOLDER_LOAD_ERROR);
                self.clear_settings_error(FOLDER_SAVE_ERROR);
            }
            Err(error) => {
                self.set_settings_error(FOLDER_SAVE_ERROR, format!("{FOLDER_SAVE_ERROR} {error}"))
            }
        }
        self.invalidate_results();
        self.scanned_root = Some(scan_root.clone());
        let (sender, receiver) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        self.scan_task = Some(FileTask {
            receiver,
            progress: Arc::clone(&progress),
            total: 0,
        });
        let patterns = self.file_patterns.clone();
        thread::spawn(move || {
            let mut outcome = ScanOutcome::default();
            scan_directory(&scan_root, &patterns, &mut outcome, &progress);
            outcome
                .files
                .sort_by(|left, right| left.path.cmp(&right.path));
            outcome.cancelled = progress.is_cancelled();
            outcome.files_scanned = progress.processed();
            let _ = sender.send(outcome);
        });
    }

    fn confirm_deletion(&mut self) {
        let Some(root) = self.scanned_root.clone() else {
            return;
        };
        let now = SystemTime::now();
        let files: Vec<_> = self
            .files
            .iter()
            .filter(|file| is_eligible(file.modified, self.mode, now))
            .cloned()
            .collect();
        if !files.is_empty() {
            self.confirm_delete = Some(DeleteConfirmation::new(
                DeletePlan {
                    root,
                    files,
                    mode: self.mode,
                    patterns: self.file_patterns.clone(),
                    destination: Destination::Trash,
                },
                Vec::new(),
            ));
        }
    }

    /// Supprime uniquement les fichiers du plan confirmé.
    fn start_delete(&mut self, plan: DeletePlan) {
        let (sender, receiver) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        self.delete_task = Some(FileTask {
            receiver,
            progress: Arc::clone(&progress),
            total: plan.files.len(),
        });
        if plan.destination == Destination::Trash {
            self.delete_summaries.clear();
            self.scan_errors.clear();
        }
        self.delete_plan = Some(DeletePlan {
            root: plan.root.clone(),
            files: Vec::new(),
            mode: plan.mode,
            patterns: plan.patterns.clone(),
            destination: plan.destination,
        });
        thread::spawn(move || {
            let _ = sender.send(plan.execute(&progress));
        });
    }

    /// Récupère les résultats des tâches de fond et met à jour l'état affiché.
    fn poll_workers(&mut self) {
        let update_result = poll_task(&mut self.update_check_receiver, Receiver::try_recv);
        match update_result {
            Some(Ok(Ok(ReleaseAvailability::Available(update)))) => {
                self.available_update = Some(update);
                self.update_status = None;
            }
            Some(Ok(Ok(ReleaseAvailability::UpToDate))) => {
                self.available_update = None;
                self.update_status = Some("CleaNox est à jour.".to_owned());
            }
            Some(Ok(Ok(ReleaseAvailability::Pending(version)))) => {
                self.available_update = None;
                self.update_status = Some(format!(
                    "Mise à jour pas encore disponible. Les fichiers de la version {version} sont en cours de publication."
                ));
            }
            Some(Ok(Err(error))) => {
                self.available_update = None;
                self.update_status = Some(format!("Vérification impossible : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.available_update = None;
                self.update_status = Some("La vérification des mises à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let download_result = poll_task(&mut self.update_download_receiver, Receiver::try_recv);
        match download_result {
            Some(Ok(Ok(()))) => {
                self.update_status =
                    Some("Mise à jour téléchargée. Redémarrage pour l’installer…".to_owned());
                self.update_should_exit = true;
            }
            Some(Ok(Err(error))) => {
                self.update_status = Some(format!("Échec de la mise à jour : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.update_status =
                    Some("Le téléchargement de la mise à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let scan_result = poll_task(&mut self.scan_task, |task| task.receiver.try_recv());
        match scan_result {
            Some(Ok(outcome)) => {
                self.files = outcome.files;
                self.scan_errors = outcome.errors;
                self.refresh_stats(SystemTime::now());
                self.scan_cancelled = outcome.cancelled;
                let state = if outcome.cancelled {
                    "Analyse annulée"
                } else {
                    "Analyse terminée"
                };
                self.scan_summary = Some(format!(
                    "{state} · {} fichiers examinés · {} fichiers trouvés",
                    outcome.files_scanned,
                    self.files.len(),
                ));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scan_errors
                    .push("L'analyse s'est interrompue de façon inattendue.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let delete_result = poll_task(&mut self.delete_task, |task| task.receiver.try_recv());
        match delete_result {
            Some(Ok(outcome)) => {
                self.files
                    .retain(|file| !outcome.deleted.contains(&file.path));
                self.refresh_stats(SystemTime::now());
                if let Some(plan) = self.delete_plan.take() {
                    let action = match plan.destination {
                        Destination::Trash => "mis à la corbeille",
                        Destination::Permanent => "supprimés définitivement",
                    };
                    let failed = outcome.errors.len() - outcome.skipped;
                    let state = if outcome.cancelled {
                        "Suppression annulée"
                    } else {
                        "Suppression terminée"
                    };
                    self.delete_summaries.push(format!(
                        "{state} · {}/{} traités · {} {action} · {} ignorés · {failed} échecs",
                        outcome.processed,
                        outcome.total,
                        outcome.deleted.len(),
                        outcome.skipped,
                    ));
                    if !outcome.cancelled && !outcome.unavailable.is_empty() {
                        self.confirm_delete =
                            Some(DeleteConfirmation::permanent(plan, outcome.unavailable));
                    }
                }
                self.scan_errors.extend(outcome.errors);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.delete_plan = None;
                self.scan_errors
                    .push("La suppression s'est interrompue de façon inattendue.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    pub(crate) fn check_for_updates(&mut self) {
        if self.update_check_receiver.is_some() || self.update_download_receiver.is_some() {
            return;
        }

        self.available_update = None;
        self.update_status = Some("Vérification en cours…".to_owned());
        let (sender, receiver) = mpsc::channel();
        self.update_check_receiver = Some(receiver);
        thread::spawn(move || {
            let result = check_latest_release();
            let _ = sender.send(result);
        });
    }

    fn download_update(&mut self) {
        if self.is_busy() {
            return;
        }
        let Some(update) = self.available_update.clone() else {
            return;
        };
        self.update_status = Some("Téléchargement de la mise à jour…".to_owned());
        let (sender, receiver) = mpsc::channel();
        self.update_download_receiver = Some(receiver);
        thread::spawn(move || {
            let result = download_and_install_update(&update);
            let _ = sender.send(result);
        });
    }

    /// Ouvre le sélecteur de dossier, en partant du dossier actuellement saisi.
    fn choose_folder(&mut self) {
        let mut picker = rfd::FileDialog::new();
        let current = PathBuf::from(self.folder.trim());
        if current.is_dir() {
            picker = picker.set_directory(current);
        }
        if let Some(path) = picker.pick_folder() {
            let folder = path.to_string_lossy();
            if folder != self.folder {
                self.folder = folder.into_owned();
                self.invalidate_results();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_errors_are_updated_independently() {
        let mut errors = Some(format!(
            "{FOLDER_LOAD_ERROR} dossier\n{THEME_LOAD_ERROR} thème"
        ));
        update_settings_error(
            &mut errors,
            FOLDER_LOAD_ERROR,
            Some(format!("{FOLDER_SAVE_ERROR} écriture")),
        );
        assert_eq!(
            errors,
            Some(format!(
                "{THEME_LOAD_ERROR} thème\n{FOLDER_SAVE_ERROR} écriture"
            ))
        );

        update_settings_error(&mut errors, THEME_LOAD_ERROR, None);
        assert_eq!(errors, Some(format!("{FOLDER_SAVE_ERROR} écriture")));
        update_settings_error(&mut errors, FOLDER_SAVE_ERROR, None);
        assert_eq!(errors, None);
    }

    #[test]
    fn pattern_validation_handles_duplicates_and_current_edit() {
        let patterns = vec!["*.wmv".to_owned(), "audio.ndf".to_owned()];
        assert_eq!(
            validate_pattern_input(&patterns, " *.wmv ", Some(0)).unwrap(),
            "*.wmv"
        );
        assert!(validate_pattern_input(&patterns, "*.wmv", None).is_err());
        assert!(validate_pattern_input(&patterns, "audio.ndf", Some(0)).is_err());
        assert_eq!(
            validate_pattern_input(&patterns, " video.mp4 ", None).unwrap(),
            "video.mp4"
        );
    }

    #[test]
    fn poll_task_keeps_pending_and_drops_finished_tasks() {
        let (sender, receiver) = mpsc::channel();
        let mut task = Some(receiver);
        assert!(matches!(
            poll_task(&mut task, |receiver| receiver.try_recv()),
            Some(Err(TryRecvError::Empty))
        ));
        assert!(task.is_some());

        sender.send(42).unwrap();
        assert!(matches!(
            poll_task(&mut task, |receiver| receiver.try_recv()),
            Some(Ok(42))
        ));
        assert!(task.is_none());

        let (sender, receiver) = mpsc::channel::<()>();
        drop(sender);
        let mut task = Some(receiver);
        assert!(matches!(
            poll_task(&mut task, |receiver| receiver.try_recv()),
            Some(Err(TryRecvError::Disconnected))
        ));
        assert!(task.is_none());
    }
}
