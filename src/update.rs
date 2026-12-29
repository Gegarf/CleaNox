use std::time::Duration;
#[cfg(windows)]
use std::{fs, io};

#[derive(serde::Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(serde::Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub(crate) struct AvailableUpdate {
    pub(crate) version: semver::Version,
    pub(crate) download_url: String,
}

pub(crate) fn check_latest_release() -> Result<Option<AvailableUpdate>, String> {
    let release = reqwest::blocking::Client::builder()
        .user_agent(concat!("CleaNox/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?
        .get("https://api.github.com/repos/Gegarf/CleaNox/releases/latest")
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .and_then(|response| response.json::<GitHubRelease>())
        .map_err(|error| error.to_string())?;

    let latest = semver::Version::parse(release.tag_name.trim_start_matches('v'))
        .map_err(|error| format!("version publiée invalide : {error}"))?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .expect("la version définie dans Cargo.toml doit être valide");

    if latest <= current {
        return Ok(None);
    }

    let download_url = release
        .assets
        .into_iter()
        .find(|asset| asset.name == "CleaNox.exe")
        .map(|asset| asset.browser_download_url)
        .ok_or_else(|| "le fichier CleaNox.exe est absent de la dernière publication".to_owned())?;
    Ok(Some(AvailableUpdate {
        version: latest,
        download_url,
    }))
}

#[cfg(windows)]
pub(crate) fn download_and_install_update(url: &str) -> Result<(), String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;

    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable_name = executable
        .file_name()
        .ok_or_else(|| "nom de l’exécutable introuvable".to_owned())?
        .to_string_lossy();
    let parent = executable
        .parent()
        .ok_or_else(|| "dossier de l’exécutable introuvable".to_owned())?;
    let process_id = std::process::id();
    let downloaded = parent.join(format!("{executable_name}.download-{process_id}"));
    let updater = parent.join(format!("{executable_name}.update-{process_id}.ps1"));

    let download_result = (|| {
        let response = reqwest::blocking::Client::builder()
            .user_agent(concat!("CleaNox/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|error| error.to_string())?
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| error.to_string())?;
        let mut file = fs::File::create(&downloaded).map_err(|error| error.to_string())?;
        let mut response = response;
        io::copy(&mut response, &mut file).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);

        let mut signature = [0; 2];
        fs::File::open(&downloaded)
            .and_then(|mut file| file.read_exact(&mut signature))
            .map_err(|error| error.to_string())?;
        if signature != *b"MZ" {
            return Err("le fichier téléchargé n’est pas un exécutable Windows valide".to_owned());
        }
        Ok(())
    })();
    if let Err(error) = download_result {
        let _ = fs::remove_file(&downloaded);
        return Err(error);
    }

    let script = r#"
param([int]$processId, [string]$downloadedPath, [string]$targetPath)
$ErrorActionPreference = 'Stop'
try {
    Wait-Process -Id $processId -ErrorAction SilentlyContinue
    Move-Item -LiteralPath $downloadedPath -Destination $targetPath -Force
    Start-Process -FilePath $targetPath
    Remove-Item -LiteralPath $PSCommandPath -Force
} catch {
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'CleaNox - mise à jour') | Out-Null
}
"#;
    if let Err(error) = fs::write(&updater, script) {
        let _ = fs::remove_file(&downloaded);
        return Err(error.to_string());
    }
    let spawn_result = std::process::Command::new("powershell.exe")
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
        .arg(process_id.to_string())
        .arg(&downloaded)
        .arg(&executable)
        .creation_flags(0x08000000)
        .spawn();
    if let Err(error) = spawn_result {
        let _ = fs::remove_file(&downloaded);
        let _ = fs::remove_file(&updater);
        return Err(error.to_string());
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn download_and_install_update(_url: &str) -> Result<(), String> {
    Err("l’installation automatique est disponible uniquement sous Windows".to_owned())
}
