use anyhow::{Context, Result};
use clap::Parser;
use colored::Colorize;
use arboard::Clipboard;
use rand::Rng;
use rpassword::prompt_password;
use std::io::{self, Write};

use crate::cli::{Cli, Commands};
use crate::model::Entry;
use crate::store::{clear_hint, delete_vault, list_vaults, load_vault, save_vault, vault_path, read_hint, write_hint};
use crate::tui::run_tui;

fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = Clipboard::new().context("Failed to access clipboard")?;
    clipboard.set_text(text.to_owned()).context("Failed to copy to clipboard")?;
    Ok(())
}

fn generate_password(length: usize) -> Result<String> {
    if length == 0 {
        anyhow::bail!("Password length must be greater than zero");
    }

    const CHARSET: &[u8] =
        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()-_=+[]{}";
    let mut rng = rand::rng();
    let password: String = (0..length)
        .map(|_| {
            let idx = rng.random_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect();
    Ok(password)
}

fn prompt_master_password(hint: Option<&str>) -> Result<String> {
    if let Some(h) = hint {
        println!("{}", format!("Hint: {}", h).yellow());
    }
    let pwd = prompt_password("Master password: ").context("Failed to read password")?;
    if pwd.is_empty() {
        anyhow::bail!("Master password cannot be empty");
    }
    Ok(pwd)
}

fn confirm_action(prompt: &str, expected: &str) -> Result<bool> {
    print!("{prompt} Type '{expected}' to confirm: ");
    io::stdout().flush().ok();
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .context("Failed to read confirmation")?;
    Ok(input.trim() == expected)
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    let vault_name = cli.vault.clone();
    let path = vault_path(&vault_name)?;
    let hint = read_hint(&vault_name).ok().flatten();
    let master_password = prompt_master_password(hint.as_deref())?;

    // Load or create vault
    let mut vault = load_vault(&path, &master_password)?;

    match cli.command {
        Commands::Add {
            site,
            username,
            password,
            generate,
            length,
            tags,
        } => {
            if generate && password.is_some() {
                anyhow::bail!("Provide a password OR use --generate, not both");
            }

            let password = if generate {
                generate_password(length)?
            } else {
                match password {
                    Some(p) => p,
                    None => prompt_password("Password for site: ")
                        .context("Failed to read site password")?,
                }
            };

            if vault.entries.iter().any(|e| e.site == site) {
                eprintln!(
                    "{}",
                    format!(
                        "Entry for site '{}' already exists. Use a different name or remove first.",
                        site
                    )
                    .red()
                );
                return Ok(());
            }

            let id = vault.next_id;
            vault.next_id += 1;

            vault.entries.push(Entry {
                id,
                site: site.clone(),
                username,
                password,
                tags,
            });

            save_vault(&path, &vault, &master_password)?;
            println!("{}", format!("Added entry for '{}'", site).green());
        }

        Commands::Get { site, copy } => {
            if let Some(entry) = vault.entries.iter().find(|e| e.site == site) {
                println!("{}", format!("Site: {}", entry.site).bold());
                println!("  Username: {}", entry.username.cyan());
                if !entry.tags.is_empty() {
                    println!("  Tags: {}", entry.tags.join(", ").magenta());
                }
                if copy {
                    copy_to_clipboard(&entry.password)?;
                    println!("  Password: {}", "[copied to clipboard]".yellow());
                } else {
                    println!("  Password: {}", entry.password.yellow());
                }
            } else {
                eprintln!("{}", format!("No entry found for '{}'", site).red());
            }
        }

        Commands::Edit {
            site,
            username,
            password,
            generate,
            length,
            tags,
        } => {
            if generate && password.is_some() {
                anyhow::bail!("Provide a password OR use --generate, not both");
            }
            if username.is_none() && password.is_none() && !generate && tags.is_none() {
                anyhow::bail!("Nothing to update: provide username, password, tags, or --generate");
            }

            let new_password = if generate {
                Some(generate_password(length)?)
            } else {
                password
            };

            if let Some(entry) = vault.entries.iter_mut().find(|e| e.site == site) {
                let mut updated = false;
                if let Some(user) = username {
                    entry.username = user;
                    updated = true;
                }
                if let Some(pwd) = new_password {
                    entry.password = pwd;
                    updated = true;
                }
                if let Some(tag_list) = tags {
                    entry.tags = tag_list;
                    updated = true;
                }

                if updated {
                    save_vault(&path, &vault, &master_password)?;
                    println!("{}", format!("Updated entry for '{}'", site).green());
                } else {
                    println!("{}", format!("No changes applied to '{}'", site).yellow());
                }
            } else {
                eprintln!("{}", format!("No entry found for '{}'", site).red());
            }
        }

        Commands::Vaults => {
            let vaults = list_vaults()?;
            if vaults.is_empty() {
                println!("{}", "No vault files found. Add entries to create one.".yellow());
            } else {
                println!("{}", "Available vaults:".bold());
                for name in vaults {
                    println!("  {}", name);
                }
            }
        }

        Commands::Tui => {
            if vault.entries.is_empty() {
                println!("{}", "No entries in this vault yet. 🔐".yellow());
            } else {
                let dirty = run_tui(&mut vault)?;
                if dirty {
                    save_vault(&path, &vault, &master_password)?;
                    println!("{}", "Saved changes from TUI.".green());
                }
            }
        }

        Commands::Hint { value, clear } => {
            if clear {
                clear_hint(&vault_name)?;
                println!("{}", format!("Cleared hint for '{}'.", vault_name).green());
            } else if let Some(v) = value {
                write_hint(&vault_name, &v)?;
                println!("{}", format!("Saved hint for '{}'.", vault_name).green());
            } else {
                if let Some(h) = hint {
                    println!("{}", format!("Hint for '{}': {}", vault_name, h).yellow());
                } else {
                    println!("{}", format!("No hint set for '{}'.", vault_name).yellow());
                }
            }
        }

        Commands::ResetVault { force } => {
            if !force && !confirm_action("Reset vault will erase all entries.", &vault_name)? {
                println!("{}", "Reset cancelled.".yellow());
                return Ok(());
            }
            vault.entries.clear();
            vault.next_id = 0;
            save_vault(&path, &vault, &master_password)?;
            println!("{}", format!("Vault '{}' has been reset.", vault_name).green());
        }

        Commands::DeleteVault { force } => {
            if !force && !confirm_action("Deleting vault will remove the file.", &vault_name)? {
                println!("{}", "Delete cancelled.".yellow());
                return Ok(());
            }
            match delete_vault(&vault_name)? {
                true => println!("{}", format!("Deleted vault '{}'.", vault_name).green()),
                false => println!("{}", format!("Vault '{}' did not exist.", vault_name).yellow()),
            }
        }

        Commands::List => {
            if vault.entries.is_empty() {
                println!("{}", "No entries in vault yet. 🔐".green());
            } else {
                println!("{}", "Stored entries:".bold());
                for e in &vault.entries {
                    if e.tags.is_empty() {
                        println!("{} {}", format!("{:>3}.", e.id).cyan(), e.site);
                    } else {
                        println!(
                            "{} {} [{}]",
                            format!("{:>3}.", e.id).cyan(),
                            e.site,
                            e.tags.join(", ")
                        );
                    }
                }
            }
        }

        Commands::Remove { site } => {
            let before = vault.entries.len();
            vault.entries.retain(|e| e.site != site);
            if vault.entries.len() < before {
                save_vault(&path, &vault, &master_password)?;
                println!("{}", format!("Removed entry for '{}'", site).green());
            } else {
                eprintln!("{}", format!("No entry found for '{}'", site).red());
            }
        }
    }

    Ok(())
}
