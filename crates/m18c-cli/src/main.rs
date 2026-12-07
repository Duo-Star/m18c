use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand};
use m18c_app::domain::{self, SearchSort};
use m18c_infra::download::{ChapterDownloadRequest, DownloadJob, DownloadManager, DownloadStatus};
use m18c_infra::{DEFAULT_MIRRORS, JmClient};

#[derive(Debug, Parser)]
#[command(
    name = "m18c",
    version,
    about = "A lightweight, robust jmcomic client",
    long_about = None
)]
struct Cli {
    /// Machine-readable JSON output.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Search comics by keyword or JM id
    Search {
        keyword: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value = "latest")]
        sort: String,
    },
    /// Show comic details (next slice)
    Comic { id: i64 },
    /// Show chapter pages
    Pages {
        chapter_id: i64,
        #[arg(long)]
        json: bool,
    },
    /// Fetch one page and save the un-scrambled image
    Page {
        chapter_id: i64,
        filename: String,
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Log in (password from --password or M18C_PASSWORD)
    Login {
        username: String,
        #[arg(long)]
        password: Option<String>,
    },
    /// Download a comic, or only selected chapters
    Download {
        comic_id: i64,
        /// Chapter id to download; repeat for multiple. Omit for all chapters.
        #[arg(long = "chapter")]
        chapters: Vec<i64>,
        /// Maximum number of chapters to queue (0 = all).
        #[arg(long = "limit-chapters", alias = "limit", default_value_t = 0)]
        limit_chapters: usize,
        /// Output root: each comic/chapter gets its own subdirectory.
        #[arg(long, default_value = ".")]
        out: PathBuf,
    },
    /// Export downloaded chapters to CBZ or PDF
    Export {
        comic_id: i64,
        /// Chapter id to export; repeat for multiple. Omit for all downloaded.
        #[arg(long = "chapter")]
        chapters: Vec<i64>,
        /// Export directory (default: <download_root>/exports).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Output format: cbz or pdf.
        #[arg(long, default_value = "cbz")]
        format: String,
        /// Skip existing export files.
        #[arg(long)]
        skip_existing: bool,
        /// Overwrite existing export files.
        #[arg(long)]
        overwrite: bool,
    },
    /// Diagnose platform, proxies and mirrors
    Doctor,
}

fn main() -> anyhow::Result<()> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    let cli = Cli::parse();

    let data_dir = std::env::var_os("M18C_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("m18c-data"));
    let cache_dir = std::env::var_os("M18C_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("m18c-cache"));
    m18c_infra::storage::init(data_dir, cache_dir)?;

    match cli.command {
        None => {
            println!("{}", m18c_app::banner());
            println!("Run `m18c --help` to see available commands.");
        }
        Some(Command::Search {
            keyword,
            page,
            sort,
        }) => {
            let sort = SearchSort::parse(&sort).ok_or_else(|| {
                anyhow::anyhow!("invalid sort `{sort}` (latest|views|pictures|likes)")
            })?;
            let client = new_client()?;
            let result = client.search(&keyword, page, sort)?;

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                println!(
                    "keyword={} page={} total={}",
                    result.keyword, page, result.total
                );
                for comic in &result.comics {
                    println!(
                        "{:>8}  {:<40}  {}",
                        comic.id,
                        truncate(&comic.name, 40),
                        comic.author
                    );
                }
            }
        }
        Some(Command::Comic { id }) => {
            let client = new_client()?;
            let comic = client.get_comic(id)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&comic)?);
            } else {
                println!("{} ({})", comic.name, comic.id);
                println!("author: {}", comic.author.join(", "));
                println!("tags: {}", comic.tags.join(", "));
                println!("chapters: {}", comic.chapters.len());
                for chapter in comic.chapters.iter().take(30) {
                    println!(
                        "  #{:<4} {:<8} {}",
                        chapter.order, chapter.id, chapter.title
                    );
                }
                if comic.chapters.len() > 30 {
                    println!("  ... and {} more", comic.chapters.len() - 30);
                }
            }
        }
        Some(Command::Pages { chapter_id, json }) => {
            let client = new_client()?;
            let chapter = client.get_chapter(chapter_id)?;
            if json || cli.json {
                println!("{}", serde_json::to_string_pretty(&chapter)?);
            } else {
                println!("{} ({})", chapter.title, chapter.id);
                println!("images: {}", chapter.images.len());
                for (index, image) in chapter.images.iter().enumerate() {
                    println!("  {:>4}  {image}", index + 1);
                }
            }
        }
        Some(Command::Page {
            chapter_id,
            filename,
            out,
        }) => {
            let client = new_client()?;
            let page = client.get_page(chapter_id, &filename)?;
            std::fs::write(&out, &page.bytes)?;
            println!(
                "saved {} bytes ({}) to {}",
                page.bytes.len(),
                page.mime,
                out.display()
            );
        }
        Some(Command::Login { username, password }) => {
            let password = password
                .or_else(|| std::env::var("M18C_PASSWORD").ok())
                .ok_or_else(|| anyhow::anyhow!("pass --password or set M18C_PASSWORD"))?;
            let client = new_client()?;
            let profile = client.login(&username, &password)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&profile)?);
            } else {
                println!("logged in as {} (uid={})", profile.username, profile.uid);
                println!("photo: {}", profile.photo_url);
            }
        }
        Some(Command::Download {
            comic_id,
            chapters,
            limit_chapters,
            out,
        }) => {
            let client = Arc::new(new_client()?);
            let settings = m18c_infra::settings::Settings::load()?;
            let manager = DownloadManager::global();
            manager.configure(
                settings.download.active_chapters,
                settings.download.page_workers,
                settings.download.retry_attempts,
                settings.download.retry_base_ms,
                settings.download.page_interval_ms,
            );
            manager.restore(Arc::clone(&client))?;
            let comic = client.get_comic(comic_id)?;
            let mut selected: Vec<_> = comic
                .chapters
                .iter()
                .filter(|chapter| chapters.is_empty() || chapters.contains(&chapter.id.get()))
                .cloned()
                .collect();

            if !chapters.is_empty() {
                let found: Vec<i64> = selected.iter().map(|chapter| chapter.id.get()).collect();
                let missing: Vec<i64> = chapters
                    .iter()
                    .copied()
                    .filter(|id| !found.contains(id))
                    .collect();
                if !missing.is_empty() {
                    anyhow::bail!("chapter id(s) not found in comic {comic_id}: {missing:?}");
                }
            }
            if limit_chapters > 0 {
                selected.truncate(limit_chapters);
            }
            if selected.is_empty() {
                anyhow::bail!("no chapters selected for comic {comic_id}");
            }

            if !cli.json {
                println!(
                    "{} ({}) · {} chapter(s) -> {}",
                    comic.name,
                    comic.id,
                    selected.len(),
                    out.display()
                );
            }

            let mut ids = Vec::with_capacity(selected.len());
            for chapter in &selected {
                let request = ChapterDownloadRequest {
                    comic_id,
                    comic_name: comic.name.clone(),
                    cover_url: comic.cover_url.clone(),
                    chapter_id: chapter.id.get(),
                    chapter_title: chapter.title.clone(),
                };
                let id = manager.enqueue(Arc::clone(&client), request, Some(out.clone()))?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }

            let mut seen: HashMap<i64, (DownloadStatus, u32, u32)> = HashMap::new();
            loop {
                let mut done = true;
                for id in &ids {
                    let Some(job) = manager.get(*id) else {
                        continue;
                    };
                    let key = (job.status, job.downloaded, job.total);
                    if seen.get(id) != Some(&key) {
                        seen.insert(*id, key);
                        if !cli.json {
                            print_download_line(&job);
                        }
                    }
                    if !job.status.is_terminal() {
                        done = false;
                    }
                }
                if done {
                    break;
                }
                std::thread::sleep(Duration::from_millis(400));
            }

            let jobs: Vec<DownloadJob> = ids.iter().filter_map(|id| manager.get(*id)).collect();
            let failed = jobs
                .iter()
                .filter(|job| job.status == DownloadStatus::Failed)
                .count();

            if cli.json {
                let value: Vec<_> = jobs.iter().map(download_json).collect();
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                let completed = jobs.len().saturating_sub(failed);
                println!(
                    "done: {completed}/{} chapter(s), failed {failed}",
                    jobs.len()
                );
                for job in jobs
                    .iter()
                    .filter(|job| job.status == DownloadStatus::Failed)
                {
                    println!("  failed {}: {}", job.chapter_id, job.error);
                }
            }

            if failed > 0 {
                anyhow::bail!("{failed} chapter download(s) failed");
            }
        }
        Some(Command::Export {
            comic_id,
            chapters,
            out,
            format,
            skip_existing,
            overwrite,
        }) => {
            let format = m18c_infra::export::ExportFormat::parse(&format)
                .ok_or_else(|| anyhow::anyhow!("format must be cbz or pdf"))?;
            let skip = if overwrite {
                false
            } else if skip_existing {
                true
            } else {
                m18c_infra::settings::Settings::load()?.export.skip_mode != "overwrite"
            };
            let report = m18c_infra::export::export_comic(
                comic_id,
                &chapters,
                format,
                out.as_deref(),
                skip,
            )?;
            if cli.json {
                let value = serde_json::json!({
                    "reports": report
                        .reports
                        .iter()
                        .map(|item| serde_json::json!({
                            "comic_id": item.comic_id,
                            "chapter_id": item.chapter_id,
                            "title": item.title,
                            "path": item.path.display().to_string(),
                            "format": item.format,
                            "pages": item.pages,
                            "bytes": item.bytes,
                            "skipped": item.skipped,
                        }))
                        .collect::<Vec<_>>(),
                    "failures": report
                        .failures
                        .iter()
                        .map(|item| serde_json::json!({
                            "chapter_id": item.chapter_id,
                            "error": item.error,
                        }))
                        .collect::<Vec<_>>(),
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                for item in &report.reports {
                    println!(
                        "{} ({} pages, {} kB){} -> {}",
                        item.title,
                        item.pages,
                        item.bytes / 1024,
                        if item.skipped { " [skipped]" } else { "" },
                        item.path.display()
                    );
                }
                for failure in &report.failures {
                    println!("failed {}: {}", failure.chapter_id, failure.error);
                }
                println!(
                    "exported {} chapter(s), failed {}",
                    report.reports.len(),
                    report.failures.len()
                );
            }
            if !report.failures.is_empty() {
                anyhow::bail!("{} chapter export(s) failed", report.failures.len());
            }
        }
        Some(Command::Doctor) => {
            println!("{}", m18c_app::banner());
            println!("os: {}", std::env::consts::OS);
            println!("arch: {}", std::env::consts::ARCH);
            println!("core version: {}", domain::VERSION);
            println!("mirrors:");
            for mirror in DEFAULT_MIRRORS {
                println!("  - {mirror}");
            }
            println!("config: config.toml (resolved in next slice)");
        }
    }

    Ok(())
}

fn new_client() -> anyhow::Result<JmClient> {
    let settings = m18c_infra::settings::Settings::load()?;
    Ok(JmClient::new_with_config(settings.client_config())?)
}

fn print_download_line(job: &DownloadJob) {
    let title = if job.chapter_title.is_empty() {
        format!("chapter {}", job.chapter_id)
    } else {
        job.chapter_title.clone()
    };
    let error = if job.error.is_empty() {
        String::new()
    } else {
        format!(" — {}", job.error)
    };
    let speed = if job.status == DownloadStatus::Running && job.speed_bps > 0 {
        format!(
            " · {:.1} MB/s · ~{}s",
            job.speed_bps as f64 / 1_048_576.0,
            job.eta_secs
        )
    } else {
        String::new()
    };
    println!(
        "[{:>4}/{}] {} · {}{}{}",
        job.downloaded,
        job.total,
        title,
        job.status.as_str(),
        speed,
        error
    );
}

fn download_json(job: &DownloadJob) -> serde_json::Value {
    serde_json::json!({
        "id": job.id,
        "comic_id": job.comic_id,
        "comic_name": job.comic_name,
        "chapter_id": job.chapter_id,
        "chapter_title": job.chapter_title,
        "downloaded": job.downloaded,
        "total": job.total,
        "status": job.status.as_str(),
        "error": job.error,
        "output_dir": job.output_dir.display().to_string(),
    })
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}
