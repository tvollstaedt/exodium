//! Pull selected entries out of one zip inside a torrent without downloading
//! the zip: the files that decide how a pack launches (confs, bats, scripts)
//! sit scattered between gigabytes of manuals, and with 32 MiB pieces only the
//! pieces that hold them are fetched.
//!
//!   cargo run --example extract_entries -- <file.torrent> <data_dir> <path suffix> <out_dir> <ext,ext,..> [exclude substring] [include,include,..]
//!
//! Entries land at `<out_dir>/<entry name>`; existing files are skipped, so an
//! interrupted run resumes.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use exodium_lib::torrent::manager::DownloadManager;
use exodium_lib::torrent::zip_range;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("usage: extract_entries <file.torrent> <data_dir> <path suffix> <out_dir> <ext,ext,..> [exclude substring] [include,include,..]");
        std::process::exit(2);
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run(args))
}

async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let torrent = PathBuf::from(&args[1]);
    let data_dir = PathBuf::from(&args[2]);
    let suffix = &args[3];
    let out_dir = PathBuf::from(&args[4]);
    let exts: Vec<String> = args[5].split(',').map(|e| e.trim().to_ascii_lowercase()).collect();
    let exclude = args.get(6).filter(|x| !x.is_empty()).cloned();
    let include: Vec<String> = args.get(7).map(|i| i.split(',').map(str::to_string).collect()).unwrap_or_default();

    let session_dir = data_dir.join("session");
    let persistence = session_dir.join("fastresume");
    std::fs::create_dir_all(&persistence)?;
    let parsed = lava_torrent::torrent::v1::Torrent::read_from_file(&torrent)?;
    let bitv = persistence.join(format!("{}.bitv", parsed.info_hash()));
    if !bitv.exists() {
        std::fs::write(&bitv, vec![0u8; parsed.pieces.len().div_ceil(8)])?;
    }
    let session = DownloadManager::create_session(&session_dir, &persistence).await?;
    let mgr = Arc::new(DownloadManager::new_with_session(session, &torrent, &data_dir, &persistence)?);
    let file = mgr
        .index()
        .find_by_suffix(suffix)
        .ok_or_else(|| anyhow::anyhow!("no file ending in {suffix} in the torrent"))?
        .clone();

    let started = Instant::now();
    let mut stream = loop {
        match mgr.stream_file(file.index).await {
            Ok(s) => break s,
            Err(e) if e.to_string().contains("initializing") => tokio::time::sleep(Duration::from_secs(2)).await,
            Err(e) => return Err(e),
        }
    };
    let entries = tokio::time::timeout(Duration::from_secs(3600), zip_range::read_central_directory(&mut stream, file.size))
        .await
        .map_err(|_| anyhow::anyhow!("central directory timed out"))??;
    let mut wanted: Vec<&zip_range::ZipEntry> = entries
        .iter()
        .filter(|e| !e.name.ends_with('/') && e.uncompressed_size > 0)
        .filter(|e| {
            let lower = e.name.to_ascii_lowercase();
            exts.iter().any(|x| lower.ends_with(x.as_str())) && exclude.as_deref().is_none_or(|x| !e.name.contains(x))
                && (include.is_empty() || include.iter().any(|i| e.name.contains(i.as_str())))
        })
        .collect();
    wanted.sort_by_key(|e| e.local_header_offset);
    let total: u64 = wanted.iter().map(|e| e.compressed_size).sum();
    println!("{} of {} entries selected, {:.1} MB payload", wanted.len(), entries.len(), total as f64 / 1e6);

    let (mut done, mut skipped) = (0usize, 0usize);
    for entry in &wanted {
        let target = out_dir.join(&entry.name);
        if target.exists() {
            skipped += 1;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match tokio::time::timeout(Duration::from_secs(600), zip_range::read_entry_with(&mut stream, entry, |_, _| true)).await {
            Ok(Ok(bytes)) => {
                std::fs::write(&target, bytes)?;
                done += 1;
            }
            Ok(Err(e)) => println!("FAIL {}: {e}", entry.name),
            Err(_) => println!("FAIL {}: timed out", entry.name),
        }
        if (done + skipped) % 100 == 0 {
            let s = mgr.session_transfer();
            println!("{}/{} in {:.0}s, peers={} down={} KB/s", done + skipped, wanted.len(), started.elapsed().as_secs_f64(), s.peers, s.download_bps / 1024);
        }
    }
    println!("finished: {done} written, {skipped} already present");
    drop(stream);
    mgr.shutdown_session().await;
    Ok(())
}
