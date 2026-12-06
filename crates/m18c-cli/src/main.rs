use std::path::PathBuf;

use clap::{Parser, Subcommand};
use m18c_app::domain::{self, SearchSort};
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
    /// Download a chapter's pages (CLI slice)
    Download {
        chapter_id: i64,
        #[arg(long, default_value = ".")]
        out: PathBuf,
        #[arg(long)]
        limit: Option<usize>,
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
            let client = JmClient::new()?;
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
            let client = JmClient::new()?;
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
            let client = JmClient::new()?;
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
            let client = JmClient::new()?;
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
            let client = JmClient::new()?;
            let profile = client.login(&username, &password)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&profile)?);
            } else {
                println!("logged in as {} (uid={})", profile.username, profile.uid);
                println!("photo: {}", profile.photo_url);
            }
        }
        Some(Command::Download {
            chapter_id,
            out,
            limit,
        }) => {
            let client = JmClient::new()?;
            let report = m18c_infra::download::download_chapter(&client, chapter_id, &out, limit)?;
            if cli.json {
                println!(
                    "{{\"chapter_id\":{},\"title\":\"{}\",\"downloaded\":{},\"available\":{},\"output_dir\":\"{}\"}}",
                    report.chapter_id,
                    report.title.replace('"', "\\\""),
                    report.downloaded,
                    report.available,
                    report.output_dir.display()
                );
            } else {
                println!(
                    "{} ({}) -> {} [{}/{}]",
                    report.title,
                    report.chapter_id,
                    report.output_dir.display(),
                    report.downloaded,
                    report.available
                );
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

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}
