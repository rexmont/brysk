use std::fs;
use std::io::Write;
use std::path::PathBuf;

use rf_archive::{extract_with, ExtractionError, Options};

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("chanta-archsec-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &std::path::Path { &self.0 }
}
impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            w.start_file(*name, opt).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

fn make_zip_deflated(name: &str, data: &[u8]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file(name, opt).unwrap();
        w.write_all(data).unwrap();
        w.finish().unwrap();
    }
    buf.into_inner()
}

fn has_err(err: &anyhow::Error, needle: &str) -> bool {
    format!("{err:#}").to_lowercase().contains(&needle.to_lowercase())
}

#[test]
fn normal_zip_extracts() {
    let d = Scratch::new("normal");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("dir/hello.txt", b"hello"), ("b.txt", b"world")])).unwrap();
    let out = d.path().join("out");
    let stats = extract_with(&archive, &out, &Options::default(), &mut |_| {}, &|| false).unwrap();
    assert_eq!(stats.files, 2);
    assert_eq!(fs::read_to_string(out.join("dir/hello.txt")).unwrap(), "hello");
    assert_eq!(fs::read_to_string(out.join("b.txt")).unwrap(), "world");
}

#[test]
fn rejects_zip_slip() {
    let d = Scratch::new("slip");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("../evil.txt", b"boom")])).unwrap();
    let out = d.path().join("out");
    let err = extract_with(&archive, &out, &Options::default(), &mut |_| {}, &|| false).unwrap_err();
    let msg = format!("{err:#}").to_lowercase();
    assert!(msg.contains("güvensiz") || msg.contains("traversal") || msg.contains("path"), "{msg}");
    assert!(!d.path().join("evil.txt").exists());
}

#[test]
fn rejects_absolute_path() {
    let d = Scratch::new("abs");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("/etc/passwd", b"x")])).unwrap();
    let out = d.path().join("out");
    let err = extract_with(&archive, &out, &Options::default(), &mut |_| {}, &|| false).unwrap_err();
    assert!(has_err(&err, "güvensiz") || has_err(&err, "mutlak") || has_err(&err, "path"));
}

#[test]
fn enforces_total_extracted_size() {
    let d = Scratch::new("total");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("a.txt", b"hello world"), ("b.txt", b"hello again")])).unwrap();
    let out = d.path().join("out");
    let mut opts = Options::default();
    opts.policy.max_total_extracted_size = 5;
    let err = extract_with(&archive, &out, &opts, &mut |_| {}, &|| false).unwrap_err();
    assert!(err.downcast_ref::<ExtractionError>().is_some() || has_err(&err, "limit") || has_err(&err, "size"));
}

#[test]
fn enforces_single_file_size() {
    let d = Scratch::new("single");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("big.txt", &[b'a'; 1024])])).unwrap();
    let out = d.path().join("out");
    let mut opts = Options::default();
    opts.policy.max_single_file_size = 100;
    let err = extract_with(&archive, &out, &opts, &mut |_| {}, &|| false).unwrap_err();
    assert!(err.downcast_ref::<ExtractionError>().is_some() || has_err(&err, "size"));
}

#[test]
fn enforces_file_count() {
    let d = Scratch::new("count");
    let archive = d.path().join("a.zip");
    let entries: Vec<(String, Vec<u8>)> = (0..10).map(|i| (format!("f{i}.txt"), b"x".to_vec())).collect();
    let refs: Vec<(&str, &[u8])> = entries.iter().map(|(n,v)| (n.as_str(), v.as_slice())).collect();
    fs::write(&archive, make_zip(&refs)).unwrap();
    let out = d.path().join("out");
    let mut opts = Options::default();
    opts.policy.max_file_count = 3;
    let err = extract_with(&archive, &out, &opts, &mut |_| {}, &|| false).unwrap_err();
    assert!(err.downcast_ref::<ExtractionError>().is_some() || has_err(&err, "entries"));
}

#[test]
fn enforces_archive_size() {
    let d = Scratch::new("archsize");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("a.txt", b"hello")])).unwrap();
    let out = d.path().join("out");
    let mut opts = Options::default();
    opts.policy.max_archive_size = 10;
    let err = extract_with(&archive, &out, &opts, &mut |_| {}, &|| false).unwrap_err();
    assert!(err.downcast_ref::<ExtractionError>().is_some() || has_err(&err, "Archive exceeds maximum compressed size"));
}

#[test]
fn enforces_compression_ratio_on_deflated() {
    let d = Scratch::new("ratio");
    let archive = d.path().join("bomb.zip");
    // Highly compressible data: 1 MiB of zeros deflates to tiny size.
    let data = vec![0u8; 1024 * 1024];
    fs::write(&archive, make_zip_deflated("zeros.bin", &data)).unwrap();
    let out = d.path().join("out");
    let mut opts = Options::default();
    opts.policy.max_compression_ratio = 10;
    opts.policy.max_total_extracted_size = 10 * 1024 * 1024;
    opts.policy.max_single_file_size = 10 * 1024 * 1024;
    let err = extract_with(&archive, &out, &opts, &mut |_| {}, &|| false).unwrap_err();
    let msg = format!("{err:#}").to_lowercase();
    assert!(err.downcast_ref::<ExtractionError>().is_some() || msg.contains("ratio") || msg.contains("suspicious"), "{msg}");
}

#[test]
fn cancellation_stops_extraction() {
    let d = Scratch::new("cancel");
    let archive = d.path().join("a.zip");
    fs::write(&archive, make_zip(&[("a.txt", b"hello"), ("b.txt", b"world")])).unwrap();
    let out = d.path().join("out");
    let err = extract_with(&archive, &out, &Options::default(), &mut |_| {}, &|| true).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("İptal") || msg.to_lowercase().contains("cancel") || err.downcast_ref::<rf_archive::Cancelled>().is_some(), "{msg}");
}

#[test]
fn corrupted_archive_errors() {
    let d = Scratch::new("corrupt");
    let archive = d.path().join("bad.zip");
    fs::write(&archive, b"this is not a zip").unwrap();
    let out = d.path().join("out");
    let err = extract_with(&archive, &out, &Options::default(), &mut |_| {}, &|| false).unwrap_err();
    assert!(!format!("{err:#}").is_empty());
}
