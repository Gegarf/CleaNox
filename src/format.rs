use std::borrow::Cow;
use std::path::Path;
use std::time::SystemTime;

pub(crate) fn format_size(bytes: u64) -> String {
    const KO: u64 = 1024;
    const MO: u64 = KO * 1024;
    const GO: u64 = MO * 1024;
    const TO: u64 = GO * 1024;
    for (unit, label) in [(TO, "To"), (GO, "Go"), (MO, "Mo"), (KO, "Ko")] {
        if bytes >= unit {
            return format!("{:.1} {label}", bytes as f64 / unit as f64);
        }
    }
    format!("{bytes} octets")
}

pub(crate) fn format_time(time: SystemTime) -> String {
    let Some(seconds) = system_time_seconds(time) else {
        return "date inconnue".to_owned();
    };
    let Some(utc) = chrono::DateTime::from_timestamp(seconds, 0) else {
        return "date inconnue".to_owned();
    };
    utc.with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

fn system_time_seconds(time: SystemTime) -> Option<i64> {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).ok(),
        Err(error) => {
            let duration = error.duration();
            let seconds = i64::try_from(duration.as_secs()).ok()?;
            Some(-seconds - i64::from(duration.subsec_nanos() != 0))
        }
    }
}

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
    use std::time::Duration;

    #[test]
    fn formats_a_normal_date_like_chrono_local() {
        let seconds: i64 = 1_705_314_600; // 2024-01-15 10:30:00 UTC
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds as u64);
        let expected = chrono::DateTime::from_timestamp(seconds, 0)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
        assert_eq!(format_time(time), expected);
    }

    #[test]
    fn formats_a_date_before_1970() {
        let seconds: i64 = -60; // 1969-12-31 23:59:00 UTC
        let time = SystemTime::UNIX_EPOCH - Duration::from_secs(60);
        let expected = chrono::DateTime::from_timestamp(seconds, 0)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
        assert_eq!(format_time(time), expected);
    }

    #[test]
    fn shows_unknown_date_when_out_of_chrono_range() {
        let huge = 10_000_000_000_000_u64; // ~316 880 ans, hors plage chrono
        let future = SystemTime::UNIX_EPOCH + Duration::from_secs(huge);
        assert_eq!(format_time(future), "date inconnue");
        let past = SystemTime::UNIX_EPOCH - Duration::from_secs(huge);
        assert_eq!(format_time(past), "date inconnue");
    }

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
