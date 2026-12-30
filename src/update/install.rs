use super::AvailableUpdate;
#[cfg(windows)]
use super::{parse_checksum, verify_checksum};
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
use crate::format::display_path;

#[cfg(windows)]
pub(crate) fn download_and_install_update(update: &AvailableUpdate) -> Result<(), String> {
    use std::fs;
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let parent = executable
        .parent()
        .ok_or_else(|| "dossier de l’exécutable introuvable".to_owned())?;
    let write_error = |error| {
        format!(
            "Impossible d’écrire dans « {} » : {error}. Placez CleaNox dans un dossier où vous avez le droit d’écrire, puis relancez-le.",
            display_path(parent),
        )
    };
    let staging = tempfile::Builder::new()
        .prefix("CleaNox-update-")
        .tempdir_in(parent)
        .map_err(write_error)?;
    let downloaded = staging.path().join("CleaNox.new.exe");
    let updater = staging.path().join("install-update.ps1");
    let ready = staging.path().join("ready");
    let mut file = fs::File::create_new(&downloaded).map_err(write_error)?;

    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("CleaNox/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?;
    let fetch = |url: &str| {
        client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
    };
    let mut checksum_contents = String::new();
    let checksum_bytes = fetch(&update.checksum_url)
        .map_err(|error| format!("téléchargement de l’empreinte SHA-256 : {error}"))?
        .take(1025)
        .read_to_string(&mut checksum_contents)
        .map_err(|error| format!("lecture de l’empreinte SHA-256 : {error}"))?;
    if checksum_bytes > 1024 {
        return Err("le fichier d’empreinte SHA-256 est trop grand".to_owned());
    }
    let expected = parse_checksum(&checksum_contents)?;

    let mut response = fetch(&update.download_url)
        .map_err(|error| format!("téléchargement de CleaNox.exe : {error}"))?;
    std::io::copy(&mut response, &mut file).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    drop(file);

    let mut file = fs::File::open(&downloaded).map_err(|error| error.to_string())?;
    verify_checksum(&mut file, expected)?;
    let mut signature = [0; 2];
    file.seek(SeekFrom::Start(0))
        .and_then(|_| file.read_exact(&mut signature))
        .map_err(|error| error.to_string())?;
    if signature != *b"MZ" {
        return Err("le fichier téléchargé n’est pas un exécutable Windows valide".to_owned());
    }
    drop(file);

    // Windows PowerShell 5.1 a besoin du BOM pour lire les messages UTF-8 du script.
    fs::write(
        &updater,
        concat!("\u{feff}", include_str!("install-update.ps1")),
    )
    .map_err(write_error)?;
    let powershell = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "dossier système Windows introuvable".to_owned())?
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(powershell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&updater)
        .arg(std::process::id().to_string())
        .arg(&executable)
        .arg(expected)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|error| format!("démarrage du programme d’installation : {error}"))?;

    let deadline = Instant::now() + Duration::from_secs(15);
    let startup = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let reason = fs::read_to_string(staging.path().join("startup-error.txt"))
                    .unwrap_or_else(|_| format!("code de sortie : {status}"));
                break Err(format!(
                    "le programme d’installation n’a pas démarré : {reason}"
                ));
            }
            Err(error) => {
                break Err(format!(
                    "surveillance du programme d’installation : {error}"
                ));
            }
            Ok(None) => {}
        }
        if ready.is_file() {
            break Ok(());
        }
        if Instant::now() >= deadline {
            break Err(
                "le programme d’installation n’a pas confirmé son démarrage à temps".to_owned(),
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if startup.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    } else {
        // Le script est responsable du dossier à partir du signal de démarrage.
        let _ = staging.keep();
    }
    startup
}

#[cfg(not(windows))]
pub(crate) fn download_and_install_update(update: &AvailableUpdate) -> Result<(), String> {
    let _ = (&update.download_url, &update.checksum_url);
    Err("l’installation automatique est disponible uniquement sous Windows".to_owned())
}
