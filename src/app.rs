mod ui;

use crate::delete::{DeleteMode, DeleteOutcome, days, delete_if_still_eligible, is_eligible};
use crate::scan::{FileMatch, ScanOutcome, path_matches_patterns, scan_directory};
use crate::settings::{
    default_file_patterns, default_folder, load_file_patterns, load_last_delete_mode,
    load_last_scanned_folder, save_file_patterns, save_last_scanned_folder, validate_file_pattern,
};
use crate::update::{AvailableUpdate, check_latest_release, download_and_install_update};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::SystemTime;

enum PatternAction {
    Save,
    Cancel,
    Remove(usize),
    Edit(usize),
}

pub(crate) struct AudioNdbApp {
    folder: String,
    dark_mode: bool,
    options_open: bool,
    help_open: bool,
    update_check_receiver: Option<Receiver<Result<Option<AvailableUpdate>, String>>>,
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
    scan_receiver: Option<Receiver<ScanOutcome>>,
    delete_receiver: Option<Receiver<DeleteOutcome>>,
    confirm_delete: bool,
    window_centered: bool,
}

impl Default for AudioNdbApp {
    fn default() -> Self {
        let mut settings_errors = Vec::new();
        let folder = match load_last_scanned_folder() {
            Ok(Some(folder)) => folder,
            Ok(None) => default_folder().to_string_lossy().into_owned(),
            Err(error) => {
                settings_errors.push(format!(
                    "Impossible de charger le dernier dossier : {error}"
                ));
                default_folder().to_string_lossy().into_owned()
            }
        };
        let mode = match load_last_delete_mode() {
            Ok(Some(mode)) => mode,
            Ok(None) => DeleteMode::OlderThan(days(90)),
            Err(error) => {
                settings_errors.push(format!(
                    "Impossible de charger le dernier critère : {error}"
                ));
                DeleteMode::OlderThan(days(90))
            }
        };
        let file_patterns = match load_file_patterns() {
            Ok(Some(patterns)) => patterns,
            Ok(None) => default_file_patterns(),
            Err(error) => {
                settings_errors.push(format!(
                    "Impossible de charger les types de fichiers : {error}"
                ));
                default_file_patterns()
            }
        };
        let settings_error = (!settings_errors.is_empty()).then(|| settings_errors.join("\n"));
        Self {
            folder,
            dark_mode: true,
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
            scan_receiver: None,
            delete_receiver: None,
            confirm_delete: false,
            window_centered: false,
        }
    }
}

impl AudioNdbApp {
    fn is_busy(&self) -> bool {
        self.scan_receiver.is_some() || self.delete_receiver.is_some()
    }

    fn eligible_count(&self) -> usize {
        let now = SystemTime::now();
        self.files
            .iter()
            .filter(|file| {
                path_matches_patterns(&file.path, &self.file_patterns)
                    && is_eligible(file.modified, self.mode, now)
            })
            .count()
    }

    fn add_file_pattern(&mut self) {
        let pattern = self.new_pattern.trim().to_owned();
        if let Err(error) = validate_file_pattern(&pattern) {
            self.options_message = Some((error.to_string(), true));
            return;
        }
        if self
            .file_patterns
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&pattern))
        {
            self.options_message = Some(("Ce motif existe déjà.".to_owned(), true));
            return;
        }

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
        let pattern = self.pattern_draft.trim().to_owned();
        if let Err(error) = validate_file_pattern(&pattern) {
            self.options_message = Some((error.to_string(), true));
            return;
        }
        if self
            .file_patterns
            .iter()
            .enumerate()
            .any(|(other_index, existing)| {
                other_index != index && existing.eq_ignore_ascii_case(&pattern)
            })
        {
            self.options_message = Some(("Ce motif existe déjà.".to_owned(), true));
            return;
        }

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
        match save_file_patterns(&patterns) {
            Ok(()) => {
                self.file_patterns = patterns;
                self.files
                    .retain(|file| path_matches_patterns(&file.path, &self.file_patterns));
                self.clear_settings_error("Impossible de charger les types de fichiers :");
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
        let Some(settings_error) = &self.settings_error else {
            return;
        };
        let remaining_errors: Vec<String> = settings_error
            .lines()
            .filter(|error| !error.starts_with(prefix))
            .map(str::to_owned)
            .collect();
        self.settings_error = (!remaining_errors.is_empty()).then(|| remaining_errors.join("\n"));
    }

    /// Vérifie le dossier choisi puis lance son analyse en arrière-plan.
    fn start_scan(&mut self) {
        let root = PathBuf::from(self.folder.trim());
        match fs::metadata(&root) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                self.settings_error = Some(format!(
                    "Le chemin « {} » n'est pas un dossier.",
                    root.display()
                ));
                return;
            }
            Err(error) => {
                self.settings_error = Some(format!("Impossible d'ouvrir le dossier : {error}"));
                return;
            }
        }

        self.settings_error = save_last_scanned_folder(&root)
            .err()
            .map(|error| format!("Impossible d'enregistrer le dernier dossier : {error}"));
        self.files.clear();
        self.scan_errors.clear();
        let (sender, receiver) = mpsc::channel();
        self.scan_receiver = Some(receiver);
        let patterns = self.file_patterns.clone();
        thread::spawn(move || {
            let mut outcome = ScanOutcome {
                files: Vec::new(),
                errors: Vec::new(),
            };
            scan_directory(&root, &patterns, &mut outcome.files, &mut outcome.errors);
            outcome
                .files
                .sort_by(|left, right| left.path.cmp(&right.path));
            let _ = sender.send(outcome);
        });
    }

    /// Supprime en arrière-plan les fichiers éligibles, après une nouvelle vérification.
    fn start_delete(&mut self) {
        let mode = self.mode;
        let patterns = self.file_patterns.clone();
        let now = SystemTime::now();
        let paths: Vec<PathBuf> = self
            .files
            .iter()
            .filter(|file| {
                path_matches_patterns(&file.path, &patterns)
                    && is_eligible(file.modified, mode, now)
            })
            .map(|file| file.path.clone())
            .collect();
        if paths.is_empty() {
            return;
        }

        let (sender, receiver) = mpsc::channel();
        self.delete_receiver = Some(receiver);
        thread::spawn(move || {
            let mut outcome = DeleteOutcome {
                deleted: Vec::new(),
                errors: Vec::new(),
            };
            for path in paths {
                match delete_if_still_eligible(&path, mode, &patterns) {
                    Ok(true) => outcome.deleted.push(path),
                    Ok(false) => {}
                    Err(error) => outcome.errors.push(format!("{} : {error}", path.display())),
                }
            }
            let _ = sender.send(outcome);
        });
    }

    /// Récupère les résultats des tâches de fond et met à jour l'état affiché.
    fn poll_workers(&mut self) {
        let update_result = self.update_check_receiver.as_ref().map(Receiver::try_recv);
        match update_result {
            Some(Ok(Ok(Some(update)))) => {
                self.update_check_receiver = None;
                self.available_update = Some(update);
                self.update_status = None;
            }
            Some(Ok(Ok(None))) => {
                self.update_check_receiver = None;
                self.available_update = None;
                self.update_status = Some("CleaNox est à jour.".to_owned());
            }
            Some(Ok(Err(error))) => {
                self.update_check_receiver = None;
                self.available_update = None;
                self.update_status = Some(format!("Vérification impossible : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.update_check_receiver = None;
                self.available_update = None;
                self.update_status = Some("La vérification des mises à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let download_result = self
            .update_download_receiver
            .as_ref()
            .map(Receiver::try_recv);
        match download_result {
            Some(Ok(Ok(()))) => {
                self.update_download_receiver = None;
                self.update_status =
                    Some("Mise à jour téléchargée. Redémarrage pour l’installer…".to_owned());
                self.update_should_exit = true;
            }
            Some(Ok(Err(error))) => {
                self.update_download_receiver = None;
                self.update_status = Some(format!("Échec de la mise à jour : {error}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.update_download_receiver = None;
                self.update_status =
                    Some("Le téléchargement de la mise à jour a échoué.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let scan_result = self.scan_receiver.as_ref().map(Receiver::try_recv);
        match scan_result {
            Some(Ok(outcome)) => {
                self.scan_receiver = None;
                self.files = outcome.files;
                self.scan_errors = outcome.errors;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scan_receiver = None;
                self.scan_errors
                    .push("L'analyse s'est interrompue de façon inattendue.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let delete_result = self.delete_receiver.as_ref().map(Receiver::try_recv);
        match delete_result {
            Some(Ok(outcome)) => {
                self.delete_receiver = None;
                self.files
                    .retain(|file| !outcome.deleted.contains(&file.path));
                self.scan_errors = outcome.errors;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.delete_receiver = None;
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
        if self.update_download_receiver.is_some() {
            return;
        }
        let Some(download_url) = self
            .available_update
            .as_ref()
            .map(|update| update.download_url.clone())
        else {
            return;
        };
        self.update_status = Some("Téléchargement de la mise à jour…".to_owned());
        let (sender, receiver) = mpsc::channel();
        self.update_download_receiver = Some(receiver);
        thread::spawn(move || {
            let result = download_and_install_update(&download_url);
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
            self.folder = path.to_string_lossy().into_owned();
        }
    }
}
