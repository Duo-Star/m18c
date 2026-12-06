use clap::{Parser, Subcommand};
use m18c_app::domain;

#[derive(Debug, Parser)]
#[command(
    name = "m18c",
    version,
    about = "A lightweight, robust jmcomic client",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Search comics by keyword or JM id (Phase 1)
    Search {
        keyword: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value = "latest")]
        sort: String,
    },
    /// Show comic details (Phase 1)
    Comic { id: i64 },
    /// Show chapter pages (Phase 1)
    Pages {
        chapter_id: i64,
        #[arg(long)]
        json: bool,
    },
    /// Diagnose platform, proxies and mirrors (Phase 1)
    Doctor,
}

fn main() -> anyhow::Result<()> {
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
            println!(
                "search is not implemented yet (keyword={keyword:?}, page={page}, sort={sort})"
            );
        }
        Some(Command::Comic { id }) => {
            println!("comic is not implemented yet (id={id})");
        }
        Some(Command::Pages { chapter_id, json }) => {
            if json {
                println!("{}", serde_json_stub(chapter_id, domain::VERSION));
            } else {
                println!("pages is not implemented yet (chapter_id={chapter_id})");
            }
        }
        Some(Command::Doctor) => {
            println!("{}", m18c_app::banner());
            println!("os: {}", std::env::consts::OS);
            println!("arch: {}", std::env::consts::ARCH);
            println!("config: config.toml (resolved in Phase 1)");
        }
    }

    Ok(())
}

fn serde_json_stub(chapter_id: i64, version: &str) -> String {
    format!(
        "{{\"chapter_id\":{chapter_id},\"pages\":[],\"version\":\"{version}\",\"status\":\"not_implemented\"}}"
    )
}
