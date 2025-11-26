# pass-vault

Local encrypted password manager backed by Argon2 + ChaCha20Poly1305.

## Features

- Master-password–protected vault stored at `~/.pass-vault/vault.dat`
- Add/get/list/remove entries
- Optional password generation on add/edit with configurable length
- Clipboard copy on get (`--copy`)
- Tags/categories for entries (`--tag`)
- Edit command to update username/password/tags
- Multiple vault files selectable via `--vault`
- TUI browser (`tui`) with keyboard navigation (q/Esc to exit, j/k or arrows to move)
  - In TUI: `p` show/hide password, `d` delete, `e` edit username/password, type to filter, Backspace to erase, Ctrl+U to clear
- Reset or delete vaults with confirmation (`reset-vault`, `delete-vault`; use `-y` to skip prompt)
- Master password hint support (`hint` command; hint shown before prompt)

## Usage

```bash
# Add with generated password (default length 16) in default vault
cargo run -- add github myuser --generate

# Use a separate vault file (stored as ~/.pass-vault/work.dat)
cargo run -- --vault work add jira me@work.com --generate

# List available vault files
cargo run -- vaults

# Open the TUI for the current vault (default vault unless overridden)
cargo run -- tui

# Reset or delete a vault (will prompt for confirmation unless -y)
cargo run -- reset-vault
cargo run -- delete-vault -y

# Set or clear a master password hint (stored in plaintext alongside the vault)
cargo run -- hint --value "first pet + street"
cargo run -- hint --clear

# Add with tags and custom length
cargo run -- add gmail me@example.com --generate --length 20 --tag personal,email

# Edit username and regenerate password
cargo run -- edit github --username newuser --generate --length 24

# Get and copy to clipboard instead of printing (from default vault)
cargo run -- get github --copy

# Switch vaults when reading
cargo run -- --vault work get jira --copy

# List entries (shows tags when present)
cargo run -- list

# Remove an entry
cargo run -- remove github
```

## Development

- Build: `cargo check`
- Format: `cargo fmt`
- Lint/tests: `cargo test` (uses a temp HOME; does not touch your real vaults)

## Security notes

- Vault is encrypted with a key derived from your master password via Argon2.
- Keep your master password safe; losing it means losing access to stored data.
- Clipboard copies are transient but can be read by other processes; use `--copy` only where you trust the environment.
