use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> io::Result<Fixture> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "project-structure-test-{}-{}",
        std::process::id(),
        stamp
    ));
    fs::create_dir_all(dir.join("sub"))?;
    fs::write(dir.join("empty.txt"), b"")?;
    fs::write(dir.join("oneline.txt"), b"hello")?;
    fs::write(dir.join("trailing.txt"), b"a\nb\n")?;
    fs::write(dir.join("binary.bin"), [0u8, 1, 2])?;
    fs::write(dir.join("invalid.txt"), [b'a', 0xff, b'\n'])?;
    fs::write(dir.join("sub").join("nested.rs"), b"fn main() {}\n")?;

    let mut big = vec![b'a'; 70_000];
    big.push(b'\n');
    big.extend_from_slice("é".as_bytes());
    big.push(b'\n');
    fs::write(dir.join("big_utf8.txt"), big)?;

    let mut nul_late = vec![b'a'; 1024];
    nul_late.push(0);
    nul_late.push(b'\n');
    fs::write(dir.join("nul_late.txt"), nul_late)?;

    Ok(Fixture(dir))
}

fn run(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_project-structure"))
        .args(args)
        .output()
}

fn path_str(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 temp path"))
}

#[test]
fn short_count_flag_matches_long_flag_and_positional_order() -> io::Result<()> {
    let fixture = fixture()?;
    let path = path_str(&fixture.0)?;

    let long_lines = run(&["--count", "lines", path])?;
    let short_lines = run(&["-c", "lines", path])?;
    assert!(long_lines.status.success());
    assert!(short_lines.status.success());
    assert_eq!(short_lines.stdout, long_lines.stdout);

    let path_first = run(&[path, "-c"])?;
    assert!(path_first.status.success());
    assert_eq!(path_first.stdout, long_lines.stdout);

    let long_bytes = run(&["--count", "bytes", path])?;
    let short_bytes = run(&["-c", "bytes", path])?;
    assert!(long_bytes.status.success());
    assert!(short_bytes.status.success());
    assert_eq!(short_bytes.stdout, long_bytes.stdout);

    // Like --count, a bare -c directly before a non-value token treats it as the count value.
    let ambiguous = run(&["-c", path])?;
    assert!(!ambiguous.status.success());
    Ok(())
}

#[test]
fn line_and_byte_counts_preserve_edge_case_semantics() -> io::Result<()> {
    let fixture = fixture()?;
    let path = path_str(&fixture.0)?;

    let lines = run(&["-c", "lines", "-m", "compact", path])?;
    assert!(lines.status.success());
    let text = String::from_utf8_lossy(&lines.stdout);
    assert!(text.contains("empty.txt (0 lines)"), "{text}");
    assert!(text.contains("oneline.txt (1 line)"), "{text}");
    assert!(text.contains("trailing.txt (2 lines)"), "{text}");
    assert!(text.contains("binary.bin (3 bytes)"), "{text}");
    assert!(text.contains("invalid.txt (3 bytes)"), "{text}");
    assert!(text.contains("big_utf8.txt (2 lines)"), "{text}");
    assert!(text.contains("nul_late.txt (1 line)"), "{text}");

    let bytes = run(&["-c", "bytes", "-m", "compact", path])?;
    assert!(bytes.status.success());
    let text = String::from_utf8_lossy(&bytes.stdout);
    assert!(text.contains("empty.txt (0 bytes)"), "{text}");
    assert!(text.contains("oneline.txt (5 bytes)"), "{text}");
    assert!(text.contains("trailing.txt (4 bytes)"), "{text}");
    assert!(text.contains("binary.bin (3 bytes)"), "{text}");
    Ok(())
}
