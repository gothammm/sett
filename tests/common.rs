use std::path::PathBuf;
use tempfile::TempDir;

/// Creates a temporary directory for testing and returns it.
/// The directory is automatically cleaned up when TempDir goes out of scope.
#[allow(dead_code)]
pub fn create_test_dir() -> TempDir {
    tempfile::tempdir().expect("Failed to create temporary directory")
}

/// Creates a temporary file with the given content.
#[allow(dead_code)]
pub fn create_test_file(dir: &std::path::Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).expect("Failed to write test file");
    path
}

/// Creates a temporary directory structure for testing.
#[allow(dead_code)]
pub fn create_test_structure() -> TempDir {
    let temp_dir = create_test_dir();
    let path = temp_dir.path();

    // Create files
    create_test_file(path, "file1.txt", "Content of file 1");
    create_test_file(path, "file2.txt", "Content of file 2");
    create_test_file(path, "file.rs", "fn main() { println!(\"Hello\"); }");
    create_test_file(path, "test.rs", "#[test] fn test() {}");

    // Create subdirectory
    let sub_dir = path.join("subdir");
    std::fs::create_dir(&sub_dir).expect("Failed to create subdirectory");
    create_test_file(&sub_dir, "nested.txt", "Nested content");

    temp_dir
}
