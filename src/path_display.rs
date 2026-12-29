use std::borrow::Cow;
use std::path::Path;

/// Formate le chemin pour l’interface. Les opérations utilisent le chemin d’origine.
pub(crate) fn display_path(path: &Path) -> Cow<'_, str> {
    let path = path.to_string_lossy();
    #[cfg(windows)]
    let path = display_windows_path(path);
    path
}

#[cfg(any(windows, test))]
fn display_windows_path(path: Cow<'_, str>) -> Cow<'_, str> {
    let Some(tail) = path.strip_prefix(r"\\?\") else {
        return path;
    };
    if tail
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("UNC\\"))
    {
        return format!(r"\\{}", &tail[4..]).into();
    }
    match path {
        Cow::Borrowed(path) => Cow::Borrowed(&path[4..]),
        Cow::Owned(mut path) => {
            path.drain(..4);
            Cow::Owned(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_drive_and_network_paths_without_changing_their_source() {
        let cases = [
            (r"\\?\C:\Médias\clip.wmv", r"C:\Médias\clip.wmv"),
            (
                r"\\?\UNC\serveur\partage\été\clip.wmv",
                r"\\serveur\partage\été\clip.wmv",
            ),
            (r"\\?\unc\serveur\partage", r"\\serveur\partage"),
            (r"\\serveur\partage", r"\\serveur\partage"),
            (r"C:\Médias\clip.wmv", r"C:\Médias\clip.wmv"),
        ];
        for (original, display) in cases {
            assert_eq!(display_windows_path(Cow::Borrowed(original)), display);
            assert_eq!(
                display_windows_path(Cow::Owned(original.to_owned())),
                display
            );
            let path = Path::new(original);
            #[cfg(windows)]
            assert_eq!(display_path(path), display);
            #[cfg(not(windows))]
            assert_eq!(display_path(path), original);
            assert_eq!(path.as_os_str(), original);
        }
    }
}
