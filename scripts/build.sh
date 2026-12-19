#!/usr/bin/env bash
set -euo pipefail

project_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
manifest_path="$project_root/Cargo.toml"
install_directory="$HOME/.local/bin"
binary_path="$project_root/target/release/docxers"

cargo build --release --locked --manifest-path "$manifest_path"

if [[ ! -f "$binary_path" ]]; then
    printf 'Build succeeded but executable was not found at %s\n' "$binary_path" >&2
    exit 1
fi

mkdir -p "$install_directory"
install -m 755 "$binary_path" "$install_directory/docxers"

shell_name="${SHELL:-bash}"
shell_name="${shell_name##*/}"

case "$shell_name" in
    bash) profile="$HOME/.bashrc" ;;
    zsh) profile="$HOME/.zshrc" ;;
    *) profile="$HOME/.profile" ;;
esac

path_marker="# docxers user PATH"
if ! grep -Fq "$path_marker" "$profile" 2>/dev/null; then
    {
        printf '\n%s\n' "$path_marker"
        printf 'export PATH="$HOME/.local/bin:$PATH"\n'
    } >> "$profile"
fi

export PATH="$install_directory:$PATH"
printf 'Built and installed docxers to %s\n' "$install_directory"
printf 'New shells will inherit the PATH update. In the current shell, run: export PATH="$HOME/.local/bin:$PATH"\n'
