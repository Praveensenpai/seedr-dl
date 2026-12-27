use anyhow::Result;
use colored::Colorize;
use seedr_dl::config::{load_auth, save_config, Config};
use seedr_dl::seedr::{ListContentsResponse, SeedrClient};
use std::io::{self, Write};
use std::path::PathBuf;

pub async fn handle_list(json: bool) -> Result<()> {
    let client = get_authenticated_client().await?;
    let list = client.list_root().await?;

    if json {
        let out = serde_json::to_string_pretty(&list)?;
        println!("{out}");
        return Ok(());
    }

    print_cloud_contents(&list);
    Ok(())
}

fn print_cloud_contents(list: &ListContentsResponse) {
    println!("  {}", "Seedr Cloud Contents:".cyan().bold());
    if list.torrents.is_empty() && list.folders.is_empty() {
        println!("  (Cloud is empty)");
        return;
    }
    for t in &list.torrents {
        let pct = t.progress.unwrap_or(0.0);
        println!("  • [Torrent {}] {} ({:.1}%)", t.id, t.name, pct);
    }
    for f in &list.folders {
        let sz_mb = f.size.unwrap_or(0) / 1_048_576;
        println!("  • [Folder {}] {} ({} MB)", f.id, f.name, sz_mb);
    }
}

pub async fn handle_delete(id: u64, non_interactive: bool) -> Result<()> {
    let client = get_authenticated_client().await?;
    if !non_interactive && !confirm_action("Delete cloud item?")? {
        println!("  Cancelled.");
        return Ok(());
    }
    if client.delete_folder(id).await.is_err() {
        client.delete_torrent(id).await?;
    }
    println!("  {} Cloud item {id} deleted.", "✔".green());
    Ok(())
}

pub async fn handle_clean(non_interactive: bool) -> Result<()> {
    let client = get_authenticated_client().await?;
    let list = client.list_root().await?;
    if list.folders.is_empty() {
        println!("  No completed folders to clean.");
        return Ok(());
    }
    if !non_interactive && !confirm_action("Delete all completed cloud folders?")? {
        println!("  Cancelled.");
        return Ok(());
    }
    client.delete_all_folders(&list.folders).await?;
    println!("  {} All completed cloud folders deleted.", "✔".green());
    Ok(())
}

pub async fn get_authenticated_client() -> Result<SeedrClient> {
    if let Some(auth) = load_auth()? {
        return Ok(SeedrClient::new(auth.access_token));
    }
    println!(
        "  {} No active Seedr credentials found. Let's log in!",
        "•".yellow()
    );
    let auth = seedr_dl::interactive_auth().await?;
    Ok(SeedrClient::new(auth.access_token))
}

pub fn handle_config(cfg: &mut Config, download_dir: Option<PathBuf>, show: bool) -> Result<()> {
    if show || download_dir.is_none() {
        println!(
            "  {}\n  • Download directory: {}",
            "Current Configuration:".cyan().bold(),
            cfg.download_dir.display()
        );
        return Ok(());
    }
    if let Some(dir) = download_dir {
        cfg.download_dir = dir;
        println!("  {} Updated default download directory.", "✔".green());
    }
    save_config(cfg)
}

fn confirm_action(prompt: &str) -> Result<bool> {
    print!("  {prompt} [y/N]: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("y"))
}
