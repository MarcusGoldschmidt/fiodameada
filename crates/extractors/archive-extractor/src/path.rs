use crate::error::ArchiveError;

/// Normaliza e valida um caminho relativo dentro de um arquivo compactado.
pub fn sanitize_archive_path(raw: &str) -> Result<String, ArchiveError> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_matches('/');

    if trimmed.is_empty() {
        return Err(ArchiveError::PathTraversal(raw.to_string()));
    }

    if trimmed.starts_with('/') || trimmed.contains(':') {
        return Err(ArchiveError::PathTraversal(raw.to_string()));
    }

    for component in trimmed.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return Err(ArchiveError::PathTraversal(raw.to_string()));
        }
    }

    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_relative_paths() {
        assert_eq!(
            sanitize_archive_path("docs/report.pdf").unwrap(),
            "docs/report.pdf"
        );
    }

    #[test]
    fn rejects_parent_traversal() {
        assert!(sanitize_archive_path("../secret.txt").is_err());
        assert!(sanitize_archive_path("docs/../../secret.txt").is_err());
    }

    #[test]
    fn normalizes_backslashes() {
        assert_eq!(
            sanitize_archive_path("docs\\report.pdf").unwrap(),
            "docs/report.pdf"
        );
    }
}
