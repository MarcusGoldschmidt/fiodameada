const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
const BASE: f64 = 1024.0;

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit_index = 0usize;

    while value >= BASE && unit_index < UNITS.len() - 1 {
        value /= BASE;
        unit_index += 1;
    }

    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.trunc()).abs() < f64::EPSILON {
        format!("{} {}", rounded as u64, UNITS[unit_index])
    } else {
        format!("{rounded:.1} {}", UNITS[unit_index])
    }
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn formats_zero_and_small_values_as_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1023), "1023 B");
    }

    #[test]
    fn formats_kilobytes_and_megabytes() {
        assert_eq!(format_bytes(1024), "1 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1_048_576), "1 MB");
        assert_eq!(format_bytes(2_621_440), "2.5 MB");
    }

    #[test]
    fn formats_gigabytes_and_terabytes() {
        assert_eq!(format_bytes(1_073_741_824), "1 GB");
        assert_eq!(format_bytes(2_581_174_272), "2.4 GB");
        assert_eq!(format_bytes(1_099_511_627_776), "1 TB");
    }
}
