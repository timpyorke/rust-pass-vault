use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "pass-vault", about = "Local encrypted password manager")]
pub struct Cli {
    /// Vault name to use (stored under ~/.pass-vault/<name>.dat)
    #[arg(long, default_value = "vault", global = true)]
    pub vault: String,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Add a new password entry
    Add {
        /// Site name (e.g. github, gmail)
        site: String,
        /// Username or email
        username: String,
        /// Password (if not given, you will be prompted)
        password: Option<String>,
        /// Generate a random password instead of typing one
        #[arg(short, long)]
        generate: bool,
        /// Length for a generated password (default: 16)
        #[arg(short = 'n', long, default_value_t = 16)]
        length: usize,
        /// Tags/categories (repeatable or comma-separated)
        #[arg(short = 't', long = "tag", num_args = 1.., value_delimiter = ',')]
        tags: Vec<String>,
    },

    /// Get credentials for a site
    Get {
        /// Site name
        site: String,
        /// Copy password to clipboard instead of printing
        #[arg(short, long)]
        copy: bool,
    },

    /// Edit an existing entry
    Edit {
        /// Site name
        site: String,
        /// New username (optional)
        #[arg(short, long)]
        username: Option<String>,
        /// New password (if not given, you may use --generate or will be prompted)
        #[arg(short, long)]
        password: Option<String>,
        /// Generate a random password instead of typing one
        #[arg(short, long)]
        generate: bool,
        /// Length for a generated password (default: 16)
        #[arg(short = 'n', long, default_value_t = 16)]
        length: usize,
        /// Replace tags/categories (repeatable or comma-separated)
        #[arg(short = 't', long = "tag", num_args = 1.., value_delimiter = ',')]
        tags: Option<Vec<String>>,
    },

    /// List available vault files
    Vaults,

    /// Open a TUI to browse entries
    Tui,

    /// Reset current vault to empty (requires confirmation)
    ResetVault {
        /// Skip interactive confirmation
        #[arg(short = 'y', long)]
        force: bool,
    },

    /// Delete a vault file (requires confirmation)
    DeleteVault {
        /// Skip interactive confirmation
        #[arg(short = 'y', long)]
        force: bool,
    },

    /// Set or clear a master password hint (stored in plain text)
    Hint {
        /// New hint text (omit with --clear to remove)
        #[arg(long)]
        value: Option<String>,
        /// Clear the hint
        #[arg(long)]
        clear: bool,
    },

    /// List all stored sites
    List,

    /// Remove entry for a site
    Remove {
        /// Site name
        site: String,
    },
}
