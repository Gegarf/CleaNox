use std::borrow::Cow;
use std::path::Path;
use std::time::SystemTime;

use crate::logic::delete::SECONDS_PER_DAY;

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
    let seconds = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()),
        Err(error) => i64::try_from(error.duration().as_secs())
            .map(|seconds| -seconds - i64::from(error.duration().subsec_nanos() != 0)),
    };
    let Ok(seconds) = seconds else {
        return "date inconnue".to_owned();
    };
    if let Some(utc) = chrono::DateTime::from_timestamp(seconds, 0) {
        let local = utc.with_timezone(&chrono::Local);
        if let Some(date) = utc.naive_utc().checked_add_offset(*local.offset()) {
            return date.format("%Y-%m-%d %H:%M").to_string();
        }
    }
    let day_seconds = seconds.rem_euclid(SECONDS_PER_DAY as i64);
    let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_PER_DAY as i64));
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60,
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted_days = days_since_epoch + 719_468;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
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

    #[test]
    fn converts_days_across_epoch_and_leap_day() {
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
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
