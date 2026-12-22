use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn test_root(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "mrs-explorer-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn copy_path_copies_exact_bytes_and_preserves_source() {
    let root = test_root("copy");
    let source_dir = root.join("source");
    let destination_dir = root.join("destination");
    fs::create_dir_all(&source_dir).unwrap();
    fs::create_dir_all(&destination_dir).unwrap();
    let source = source_dir.join("sample.bin");
    let expected = (0..=255).cycle().take(512 * 1024 + 17).collect::<Vec<u8>>();
    fs::write(&source, &expected).unwrap();

    let copied = copy_path(
        source.to_string_lossy().to_string(),
        destination_dir.to_string_lossy().to_string(),
    )
    .unwrap();

    assert_eq!(fs::read(&copied).unwrap(), expected);
    assert_eq!(fs::read(&source).unwrap(), expected);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn copy_path_refuses_existing_destination_without_overwriting() {
    let root = test_root("copy-conflict");
    let source_dir = root.join("source");
    let destination_dir = root.join("destination");
    fs::create_dir_all(&source_dir).unwrap();
    fs::create_dir_all(&destination_dir).unwrap();
    let source = source_dir.join("same.txt");
    let destination = destination_dir.join("same.txt");
    fs::write(&source, b"source").unwrap();
    fs::write(&destination, b"keep-existing").unwrap();

    assert!(copy_path(
        source.to_string_lossy().to_string(),
        destination_dir.to_string_lossy().to_string()
    )
    .is_err());
    assert_eq!(fs::read(&source).unwrap(), b"source");
    assert_eq!(fs::read(&destination).unwrap(), b"keep-existing");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn move_path_moves_file_and_keeps_exact_content() {
    let root = test_root("move");
    let source_dir = root.join("source");
    let destination_dir = root.join("destination");
    fs::create_dir_all(&source_dir).unwrap();
    fs::create_dir_all(&destination_dir).unwrap();
    let source = source_dir.join("move.txt");
    fs::write(&source, b"verified move payload").unwrap();

    let moved = move_path(
        source.to_string_lossy().to_string(),
        destination_dir.to_string_lossy().to_string(),
    )
    .unwrap();

    assert!(!source.exists());
    assert_eq!(fs::read(moved).unwrap(), b"verified move payload");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cancelled_transfer_keeps_temporary_source_untouched() {
    let root = test_root("cancel");
    let source = root.join("source.bin");
    let destination = root.join("destination.bin");
    fs::write(&source, b"source must remain intact").unwrap();
    let control = TransferControl {
        cancelled: AtomicBool::new(true),
        paused: AtomicBool::new(false),
    };

    assert!(check_transfer(&control).is_err());
    assert_eq!(fs::read(&source).unwrap(), b"source must remain intact");
    assert!(!destination.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recursive_copy_verification_detects_changed_content() {
    let root = test_root("verify");
    let source = root.join("source");
    let destination = root.join("destination");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    fs::write(source.join("item.txt"), b"original").unwrap();
    fs::write(destination.join("item.txt"), b"modified").unwrap();

    assert!(!files_match(&source, &destination).unwrap());
    fs::remove_dir_all(root).unwrap();
}
