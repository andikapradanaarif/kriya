use kriya::context::{
    build_context_snapshot, validate_expected_snapshot_id, validate_snapshot_identity,
    ContextError, ContextLimits, ContextPreview,
};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn write_file(root: &Path, logical: &str, bytes: &[u8]) {
    let path = root.join(logical);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("test parent directory should exist");
    }
    fs::write(path, bytes).expect("test file should be written");
}

fn selections(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

fn build(
    root: &Path,
    paths: &[&str],
    question: &str,
    limits: &ContextLimits,
) -> Result<kriya::context::ContextSnapshot, ContextError> {
    build_context_snapshot(root, &selections(paths), question, limits)
}

fn canonical_root(temp: &TempDir) -> PathBuf {
    fs::canonicalize(temp.path()).expect("temporary root should canonicalize")
}

#[test]
fn one_file_is_preserved_exactly_and_identified() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    let content = "fn main() {\n    println!(\"hi\");\n}\n";
    write_file(&root, "src/example.rs", content.as_bytes());

    let snapshot = build(
        &root,
        &["src/example.rs"],
        "What does this do?",
        &ContextLimits::default(),
    )
    .unwrap();

    assert_eq!(snapshot.files().len(), 1);
    let file = &snapshot.files()[0];
    assert_eq!(file.logical_path(), "src/example.rs");
    assert_eq!(file.content(), content);
    assert_eq!(file.byte_count(), content.len() as u64);
    assert_eq!(file.sha256().len(), 64);
    assert_eq!(snapshot.source_bytes(), content.len() as u64);
    assert_eq!(snapshot.snapshot_sha256().len(), 64);
}

#[test]
fn multiple_files_have_deterministic_lexical_order_and_correct_contents() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "z.txt", b"z-content");
    write_file(&root, "a.txt", b"a-content");

    let forward = build(&root, &["a.txt", "z.txt"], "q", &ContextLimits::default()).unwrap();
    let reverse = build(&root, &["z.txt", "a.txt"], "q", &ContextLimits::default()).unwrap();

    let paths: Vec<_> = forward
        .files()
        .iter()
        .map(|file| file.logical_path())
        .collect();
    assert_eq!(paths, ["a.txt", "z.txt"]);
    assert_eq!(forward.files()[0].content(), "a-content");
    assert_eq!(forward.files()[1].content(), "z-content");
    assert_eq!(forward, reverse);
}

#[test]
fn duplicate_selections_are_rejected_even_through_equivalent_spellings() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "a.txt", b"a");

    let direct = build(&root, &["a.txt", "a.txt"], "q", &ContextLimits::default()).unwrap_err();
    assert!(matches!(direct, ContextError::DuplicateSelection { .. }));

    let absolute = root.join("a.txt").to_string_lossy().into_owned();
    let equivalent = build(
        &root,
        &["a.txt", absolute.as_str()],
        "q",
        &ContextLimits::default(),
    )
    .unwrap_err();
    assert!(matches!(
        equivalent,
        ContextError::DuplicateSelection { .. }
    ));
}

#[test]
fn empty_files_are_valid_zero_byte_context() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "empty.txt", b"");

    let snapshot = build(&root, &["empty.txt"], "q", &ContextLimits::default()).unwrap();

    assert_eq!(snapshot.files()[0].byte_count(), 0);
    assert_eq!(snapshot.files()[0].content(), "");
    assert_eq!(snapshot.source_bytes(), 0);
}

#[test]
fn unicode_multiline_and_crlf_bytes_are_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    let content = "unicode:  — α\r\nsecond line\r\nfinal without newline";
    write_file(&root, "unicode.txt", content.as_bytes());

    let snapshot = build(&root, &["unicode.txt"], "q", &ContextLimits::default()).unwrap();

    assert_eq!(snapshot.files()[0].content(), content);
    assert_eq!(snapshot.files()[0].byte_count(), content.len() as u64);
}

#[test]
fn invalid_utf8_is_rejected_before_context_admission() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "bad.txt", &[0xff, 0xfe, 0xfd]);

    let error = build(&root, &["bad.txt"], "q", &ContextLimits::default()).unwrap_err();

    assert!(matches!(error, ContextError::InvalidUtf8 { .. }));
}

#[test]
fn binary_control_bytes_are_rejected_even_when_valid_utf8() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "binary.txt", b"abc\0def");

    let error = build(&root, &["binary.txt"], "q", &ContextLimits::default()).unwrap_err();

    assert!(matches!(error, ContextError::BinaryUnsupported { .. }));
}

#[test]
fn missing_files_directories_empty_questions_and_empty_selections_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    fs::create_dir_all(root.join("directory")).unwrap();
    let limits = ContextLimits::default();

    assert!(matches!(
        build(&root, &["missing.txt"], "q", &limits).unwrap_err(),
        ContextError::MissingFile { .. }
    ));
    assert!(matches!(
        build(&root, &["directory"], "q", &limits).unwrap_err(),
        ContextError::DirectoryUnsupported { .. }
    ));
    assert!(matches!(
        build(&root, &["missing.txt"], "   ", &limits).unwrap_err(),
        ContextError::EmptyQuestion
    ));
    assert!(matches!(
        build(&root, &[], "q", &limits).unwrap_err(),
        ContextError::EmptyFileSelection
    ));
}

#[test]
fn absolute_paths_inside_the_canonical_workspace_are_accepted() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "inside.txt", b"inside");
    let absolute = root.join("inside.txt");

    let snapshot =
        build_context_snapshot(&root, &[absolute], "q", &ContextLimits::default()).unwrap();

    assert_eq!(snapshot.files()[0].logical_path(), "inside.txt");
}

#[test]
fn paths_outside_the_workspace_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    let outside = tempfile::NamedTempFile::new().unwrap();
    let outside_path = outside.path().to_path_buf();

    let error =
        build_context_snapshot(&root, &[outside_path], "q", &ContextLimits::default()).unwrap_err();

    assert!(matches!(error, ContextError::PathOutsideWorkspace { .. }));
}

#[test]
fn parent_directory_traversal_is_rejected_even_when_it_remains_inside() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "src/a.txt", b"a");

    let error = build(&root, &["src/../src/a.txt"], "q", &ContextLimits::default()).unwrap_err();

    assert!(matches!(
        error,
        ContextError::ParentDirectoryTraversal { .. }
    ));
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_rejected() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "target.txt", b"target");
    symlink(root.join("target.txt"), root.join("link.txt")).unwrap();

    let error = build(&root, &["link.txt"], "q", &ContextLimits::default()).unwrap_err();

    assert!(matches!(error, ContextError::SymlinkUnsupported { .. }));
}

#[test]
fn file_count_per_file_aggregate_and_question_limits_are_enforced() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "a.txt", b"12345");
    write_file(&root, "b.txt", b"12345");

    let count_limited = ContextLimits {
        max_files: 1,
        ..ContextLimits::default()
    };
    assert!(matches!(
        build(&root, &["a.txt", "b.txt"], "q", &count_limited).unwrap_err(),
        ContextError::TooManyFiles { .. }
    ));

    let file_limited = ContextLimits {
        max_file_bytes: 4,
        ..ContextLimits::default()
    };
    assert!(matches!(
        build(&root, &["a.txt"], "q", &file_limited).unwrap_err(),
        ContextError::FileTooLarge { .. }
    ));

    let aggregate_limited = ContextLimits {
        max_aggregate_source_bytes: 9,
        ..ContextLimits::default()
    };
    assert!(matches!(
        build(&root, &["a.txt", "b.txt"], "q", &aggregate_limited).unwrap_err(),
        ContextError::AggregateTooLarge { .. }
    ));

    let question_limited = ContextLimits {
        max_question_bytes: 2,
        ..ContextLimits::default()
    };
    assert!(matches!(
        build(&root, &["a.txt"], "abc", &question_limited).unwrap_err(),
        ContextError::QuestionTooLarge { .. }
    ));
}

#[test]
fn snapshot_identity_is_deterministic_sensitive_and_validated() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "a.txt", b"before");
    let limits = ContextLimits::default();
    let first = build(&root, &["a.txt"], "q", &limits).unwrap();

    validate_expected_snapshot_id(first.snapshot_sha256()).unwrap();
    validate_snapshot_identity(&first, Some(first.snapshot_sha256())).unwrap();
    assert!(validate_expected_snapshot_id("ABC").is_err());
    assert!(matches!(
        validate_snapshot_identity(&first, Some(&"0".repeat(64))).unwrap_err(),
        ContextError::SnapshotMismatch { .. }
    ));

    write_file(&root, "a.txt", b"after");
    let second = build(&root, &["a.txt"], "q", &limits).unwrap();
    assert_ne!(first.snapshot_sha256(), second.snapshot_sha256());
}

#[test]
fn preview_omits_source_contents_but_preserves_identity_metadata() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    write_file(&root, "secret.txt", b"private source marker");
    let snapshot = build(&root, &["secret.txt"], "q", &ContextLimits::default()).unwrap();

    let preview = ContextPreview::from_snapshot(&snapshot);
    let json = serde_json::to_string(&preview).unwrap();

    assert!(json.contains("secret.txt"));
    assert!(json.contains(&snapshot.files()[0].sha256().to_string()));
    assert!(!json.contains("private source marker"));
}

#[test]
fn reading_a_snapshot_does_not_modify_workspace_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical_root(&temp);
    let path = root.join("a.txt");
    write_file(&root, "a.txt", b"stable");
    let before = fs::read(&path).unwrap();
    let metadata_before = fs::metadata(&path).unwrap();

    let _snapshot = build(&root, &["a.txt"], "q", &ContextLimits::default()).unwrap();

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::metadata(&path).unwrap().len(), metadata_before.len());
}
