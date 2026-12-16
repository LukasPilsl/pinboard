//! Build-script decisions kept in a plain file so `build.rs` includes it with `#[path]` and the
//! crate's test build includes it too (build scripts cannot host `#[test]`s).

/// Whether the sidecars are built for both macOS architectures and lipo'd together.
/// `flag` is `PINBOARD_UNIVERSAL` (empty and "0" mean off, as `release.yml` passes an empty
/// string on non-universal legs), `triple` is `TAURI_ENV_TARGET_TRIPLE`.
pub fn is_universal(flag: Option<&str>, triple: Option<&str>) -> bool {
    flag.is_some_and(|v| !v.is_empty() && v != "0") || triple == Some("universal-apple-darwin")
}

#[cfg(test)]
mod tests {
    use super::is_universal;

    #[test]
    fn universal_decision() {
        assert!(!is_universal(None, None));
        assert!(!is_universal(Some(""), None));
        assert!(!is_universal(Some("0"), None));
        assert!(is_universal(Some("1"), None));
        assert!(is_universal(Some("true"), None));
        assert!(is_universal(None, Some("universal-apple-darwin")));
        assert!(!is_universal(Some(""), Some("aarch64-apple-darwin")));
    }
}
