//! Reads the central directory of every game archive in a torrent without
//! downloading the archives, for the path-compatibility sweep. One JSON line
//! per archive, appended as it completes; a rerun skips what is already in
//! the output.
//!
//!   cargo run --release --example archive_listings -- <file.torrent> <data_dir> <path prefix> <out.jsonl> [concurrency] [timeout secs]
//!
//! `<path prefix>` selects the archives (`eXo/eXoDOS/`); only `.zip` files
//! directly or deeply under it are read. Failures are logged and left out, so
//! the next run retries them.

use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use exodium_lib::torrent::manager::DownloadManager;
use exodium_lib::torrent::zip_range;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: archive_listings <file.torrent> <data_dir> <path prefix> <out.jsonl> [concurrency] [timeout secs]");
        std::process::exit(2);
    }
    let torrent = PathBuf::from(&args[1]);
    let data_dir = PathBuf::from(&args[2]);
    let prefix = args[3].clone();
    let out = PathBuf::from(&args[4]);
    let concurrency: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(6);
    let timeout = Duration::from_secs(args.get(6).and_then(|s| s.parse().ok()).unwrap_or(900));

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(torrent, data_dir, prefix, out, concurrency, timeout))
}

async fn run(
    torrent: PathBuf,
    data_dir: PathBuf,
    prefix: String,
    out: PathBuf,
    concurrency: usize,
    timeout: Duration,
) -> anyhow::Result<()> {
    let session_dir = data_dir.join("session");
    let persistence = session_dir.join("fastresume");
    std::fs::create_dir_all(&persistence)?;
    // Empty bitfield: without it librqbit hash-checks the placeholders first.
    let parsed = lava_torrent::torrent::v1::Torrent::read_from_file(&torrent)?;
    let bitv = persistence.join(format!("{}.bitv", parsed.info_hash()));
    if !bitv.exists() {
        std::fs::write(&bitv, vec![0u8; parsed.pieces.len().div_ceil(8)])?;
    }
    let session = DownloadManager::create_session(&session_dir, &persistence).await?;
    let mgr = Arc::new(DownloadManager::new_with_session(session, &torrent, &data_dir, &persistence)?);

    let mut done: HashSet<String> = HashSet::new();
    if let Ok(text) = std::fs::read_to_string(&out) {
        for line in text.lines() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(z) = v.get("zip").and_then(|z| z.as_str()) {
                    done.insert(z.to_string());
                }
            }
        }
    }
    let todo: Vec<(usize, String, u64)> = mgr
        .index()
        .files
        .iter()
        .filter(|f| f.path.starts_with(&prefix) && f.path.ends_with(".zip") && f.size > 0 && !done.contains(&f.path))
        .map(|f| (f.index, f.path.clone(), f.size))
        .collect();
    println!("{} archives to read ({} already done)", todo.len(), done.len());

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, u64, anyhow::Result<Vec<zip_range::ZipEntry>>)>();
    let sem = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let total = todo.len();
    for (index, path, size) in todo {
        let (mgr, sem, tx) = (Arc::clone(&mgr), Arc::clone(&sem), tx.clone());
        tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else { return };
            let started = Instant::now();
            let result = async {
                let mut stream = loop {
                    match mgr.stream_file(index).await {
                        Ok(s) => break s,
                        Err(e) if e.to_string().contains("initializing") && started.elapsed() < timeout => {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                        Err(e) => return Err(e),
                    }
                };
                tokio::time::timeout(timeout, zip_range::read_central_directory(&mut stream, size))
                    .await
                    .map_err(|_| anyhow::anyhow!("timed out after {:?}", timeout))?
            }
            .await;
            let _ = tx.send((path, size, result));
        });
    }
    drop(tx);

    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&out)?;
    let (mut ok, mut failed) = (0usize, 0usize);
    let started = Instant::now();
    let mut last_report = Instant::now();
    while let Some((path, size, result)) = rx.recv().await {
        match result {
            Ok(entries) => {
                let rows: Vec<serde_json::Value> = entries
                    .iter()
                    .filter(|e| !e.name.ends_with('/'))
                    .map(|e| serde_json::json!([e.name, e.uncompressed_size, e.method]))
                    .collect();
                // Directories matter for case and existence checks, so they
                // are kept as their own list.
                let dirs: Vec<&str> = entries.iter().filter(|e| e.name.ends_with('/')).map(|e| e.name.as_str()).collect();
                writeln!(file, "{}", serde_json::json!({ "zip": path, "size": size, "entries": rows, "dirs": dirs }))?;
                file.flush()?;
                ok += 1;
            }
            Err(e) => {
                println!("FAIL {path}: {e}");
                failed += 1;
            }
        }
        if last_report.elapsed() > Duration::from_secs(30) || ok + failed == total {
            let s = mgr.session_transfer();
            println!(
                "{}/{} done ({} failed) in {:.0}s, peers={} down={} KB/s",
                ok + failed,
                total,
                failed,
                started.elapsed().as_secs_f64(),
                s.peers,
                s.download_bps / 1024
            );
            last_report = Instant::now();
        }
    }
    println!("finished: {ok} read, {failed} failed");
    Ok(())
}
