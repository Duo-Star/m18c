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
    /// Show chapter pages (next slice)
    Pages {
        chapter_id: i64,
        #[arg(long)]
        json: bool,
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
            if json || cli.json {
                println!(
                    "{{\"chapter_id\":{chapter_id},\"pages\":[],\"status\":\"not_implemented\"}}"
                );
            } else {
                println!("pages is not implemented yet (chapter_id={chapter_id})");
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
