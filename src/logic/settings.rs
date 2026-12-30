use crate::logic::delete::DeleteMode;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub(crate) fn default_folder() -> PathBuf {
    #[cfg(windows)]
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(user_profile)
            .join("Documents")
            .join("Mes Enregistrements");
    }

    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn last_scanned_folder_file() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let config_dir = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|path| path.join("AppData").join("Roaming"))
    });

    #[cfg(target_os = "macos")]
    let config_dir = std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|path| path.join("Library").join("Application Support"));

    #[cfg(not(any(windows, target_os = "macos")))]
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|path| path.join(".config"))
        });

    config_dir
        .map(|path| path.join("CleaNox").join("last-folder.txt"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "répertoire de configuration utilisateur introuvable",
            )
        })
}

fn last_delete_mode_file() -> io::Result<PathBuf> {
    let mut file = last_scanned_folder_file()?;
    file.set_file_name("last-delete-mode.txt");
    Ok(file)
}

fn file_patterns_file() -> io::Result<PathBuf> {
    let mut file = last_scanned_folder_file()?;
    file.set_file_name("file-patterns.txt");
    Ok(file)
}

pub(crate) fn default_file_patterns() -> Vec<String> {
    vec!["audio.ndf".to_owned(), "*.wmv".to_owned()]
}

pub(crate) fn load_last_scanned_folder() -> io::Result<Option<String>> {
    read_saved_value(&last_scanned_folder_file()?)
}

pub(crate) fn load_last_delete_mode() -> io::Result<Option<DeleteMode>> {
    load_delete_mode_from(&last_delete_mode_file()?)
}

fn load_delete_mode_from(file: &Path) -> io::Result<Option<DeleteMode>> {
    let Some(value) = read_saved_value(file)? else {
        return Ok(None);
    };
    let mode = DeleteMode::from_setting_value(value.trim())?;
    if value.trim() == "60" {
        write_saved_value(file, mode.setting_value())?;
    }
    Ok(Some(mode))
}

fn theme_file() -> io::Result<PathBuf> {
    Ok(last_scanned_folder_file()?.with_file_name("theme.txt"))
}

pub(crate) fn load_dark_mode() -> io::Result<bool> {
    match read_saved_value(&theme_file()?)?.as_deref().map(str::trim) {
        None | Some("dark") => Ok(true),
        Some("light") => Ok(false),
        Some(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "thème enregistré invalide",
        )),
    }
}

pub(crate) fn save_dark_mode(dark: bool) -> io::Result<()> {
    write_saved_value(&theme_file()?, if dark { "dark" } else { "light" })
}

pub(crate) fn load_file_patterns() -> io::Result<Option<Vec<String>>> {
    load_file_patterns_from(&file_patterns_file()?)
}

fn load_file_patterns_from(file: &Path) -> io::Result<Option<Vec<String>>> {
    let contents = match fs::read_to_string(file) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let mut patterns = Vec::new();
    for (index, line) in contents.lines().enumerate() {
        let pattern = line.trim();
        if pattern.is_empty() {
            continue;
        }
        validate_file_pattern(pattern).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("motif invalide à la ligne {} : {error}", index + 1),
            )
        })?;
        patterns.push(pattern.to_owned());
    }
    Ok(Some(patterns))
}

pub(crate) fn save_file_patterns(patterns: &[String]) -> io::Result<()> {
    save_file_patterns_to(&file_patterns_file()?, patterns)
}

fn save_file_patterns_to(file: &Path, patterns: &[String]) -> io::Result<()> {
    for pattern in patterns {
        validate_file_pattern(pattern)?;
    }
    write_saved_value(file, &patterns.join("\n"))
}

pub(crate) fn validate_file_pattern(pattern: &str) -> io::Result<()> {
    if pattern.trim().is_empty()
        || pattern.chars().count() > 255
        || !pattern.chars().any(char::is_alphanumeric)
        || pattern
            .chars()
            .any(|character| character.is_control() || r#"/\?<>:"|"#.contains(character))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "saisissez un nom de fichier valide (255 caractères max., avec au moins une lettre ou un chiffre); * est le joker",
        ));
    }
    Ok(())
}

fn read_saved_value(file: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(file) {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn write_saved_value(file: &Path, value: &str) -> io::Result<()> {
    let parent = file.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "chemin du fichier de configuration invalide",
        )
    })?;
    fs::create_dir_all(parent)?;
    fs::write(file, value.as_bytes())
}

pub(crate) fn save_last_scanned_folder(folder: &Path) -> io::Result<()> {
    write_saved_value(&last_scanned_folder_file()?, &folder.to_string_lossy())
}

pub(crate) fn save_last_delete_mode(mode: DeleteMode) -> io::Result<()> {
    write_saved_value(&last_delete_mode_file()?, mode.setting_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_file_patterns() {
        for pattern in ["audio.ndf", "*.wmv", "*a*", "vidéo*.mp4"] {
            assert!(validate_file_pattern(pattern).is_ok(), "{pattern}");
        }
        for pattern in ["", "*", "x/y", r"x\y", "x?.wmv", "x\ny", &"x".repeat(256)] {
            assert!(validate_file_pattern(pattern).is_err(), "{pattern}");
        }
    }

    #[test]
    fn migrates_the_old_sixty_day_criterion() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("last-delete-mode.txt");
        fs::write(&file, "60\r\n")?;
        assert_eq!(
            load_delete_mode_from(&file)?,
            Some(DeleteMode::OlderThan(crate::logic::delete::days(90)))
        );
        assert_eq!(fs::read_to_string(&file)?, "90");
        Ok(())
    }

    #[test]
    fn reads_and_writes_patterns() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("CleaNox/file-patterns.txt");
        assert_eq!(load_file_patterns_from(&file)?, None);
        let patterns = default_file_patterns();
        save_file_patterns_to(&file, &patterns)?;
        assert_eq!(load_file_patterns_from(&file)?, Some(patterns));
        assert!(save_file_patterns_to(&file, &["*".into()]).is_err());
        assert_eq!(
            load_file_patterns_from(&file)?,
            Some(default_file_patterns())
        );
        fs::write(&file, " *.wmv \r\n\r\n audio.ndf\r\n")?;
        assert_eq!(
            load_file_patterns_from(&file)?,
            Some(vec!["*.wmv".into(), "audio.ndf".into()])
        );
        fs::write(&file, "audio.ndf\ninvalid?")?;
        assert_eq!(
            load_file_patterns_from(&file).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        save_file_patterns_to(&file, &[])?;
        assert_eq!(load_file_patterns_from(&file)?, Some(vec![]));
        Ok(())
    }
}
