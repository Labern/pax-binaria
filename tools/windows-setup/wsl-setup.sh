#!/usr/bin/env bash
# Ubuntu (WSL) dev setup. Run once after creating your Linux user:
#   wsl -d Ubuntu -- bash /mnt/c/dev/windows-setup/wsl-setup.sh
# Safe to re-run. Asks for your Linux password once (sudo).
set -euo pipefail
log() { printf '\n\033[36m=== %s ===\033[0m\n' "$*"; }

log "apt packages"
sudo apt-get update
sudo DEBIAN_FRONTEND=noninteractive apt-get -y upgrade
sudo DEBIAN_FRONTEND=noninteractive apt-get -y install \
  build-essential pkg-config cmake ninja-build clang lld gdb \
  libssl-dev zlib1g-dev libffi-dev \
  git git-lfs curl wget unzip zip ca-certificates gnupg \
  jq ripgrep fd-find fzf bat btop tree \
  python3 python3-venv python3-pip pipx \
  zsh zsh-autosuggestions zsh-syntax-highlighting
# Debian names: fd-find -> fd, bat -> batcat
mkdir -p "$HOME/.local/bin"
ln -sf "$(command -v fdfind)" "$HOME/.local/bin/fd"
ln -sf "$(command -v batcat)" "$HOME/.local/bin/bat"

log "GitHub CLI (official apt repo)"
if ! command -v gh >/dev/null; then
  sudo mkdir -p -m 755 /etc/apt/keyrings
  curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg | sudo tee /etc/apt/keyrings/githubcli-archive-keyring.gpg >/dev/null
  sudo chmod go+r /etc/apt/keyrings/githubcli-archive-keyring.gpg
  echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" \
    | sudo tee /etc/apt/sources.list.d/github-cli.list >/dev/null
  sudo apt-get update && sudo apt-get -y install gh
fi

log "Node (fnm + LTS), pnpm via corepack"
if ! command -v fnm >/dev/null && [ ! -x "$HOME/.local/share/fnm/fnm" ]; then
  curl -fsSL https://fnm.vercel.app/install | bash -s -- --skip-shell
fi
export PATH="$HOME/.local/share/fnm:$PATH"
eval "$(fnm env --shell bash)"
fnm install --lts && fnm default lts-latest
corepack enable

log "Rust (rustup)"
if ! command -v rustup >/dev/null && [ ! -x "$HOME/.cargo/bin/rustup" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
fi

log "uv (Python) and Bun"
command -v uv  >/dev/null || [ -x "$HOME/.local/bin/uv" ] || curl -LsSf https://astral.sh/uv/install.sh | env UV_NO_MODIFY_PATH=1 sh
command -v bun >/dev/null || [ -x "$HOME/.bun/bin/bun" ]  || curl -fsSL https://bun.sh/install | bash

log "Shell setup (~/.bashrc)"
MARK='# >>> windows-setup >>>'
if ! grep -qF "$MARK" "$HOME/.bashrc"; then
  cat >> "$HOME/.bashrc" <<'EOF'
# >>> windows-setup >>>
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/share/fnm:$PATH"
command -v fnm >/dev/null && eval "$(fnm env --use-on-cd --shell bash)"
[ -f /usr/share/doc/fzf/examples/key-bindings.bash ] && . /usr/share/doc/fzf/examples/key-bindings.bash
# <<< windows-setup <<<
EOF
fi

log "zsh as the login shell (starship prompt, autosuggestions, syntax highlighting, zoxide)"
[ -x "$HOME/.local/bin/starship" ] || curl -fsSL https://starship.rs/install.sh | sh -s -- -y -b "$HOME/.local/bin"
[ -x "$HOME/.local/bin/zoxide" ]   || curl -sSfL https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | sh -s -- --bin-dir "$HOME/.local/bin"
touch "$HOME/.zshrc"
if ! grep -qF "$MARK" "$HOME/.zshrc"; then
  cat >> "$HOME/.zshrc" <<'EOF'
# >>> windows-setup >>>
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/share/fnm:$PATH"
HISTFILE=~/.zsh_history HISTSIZE=50000 SAVEHIST=50000
setopt share_history hist_ignore_dups auto_cd
autoload -Uz compinit && compinit
command -v fnm >/dev/null && eval "$(fnm env --use-on-cd --shell zsh)"
[ -f /usr/share/doc/fzf/examples/key-bindings.zsh ] && . /usr/share/doc/fzf/examples/key-bindings.zsh
. /usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh
. /usr/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh
eval "$(zoxide init zsh)"
eval "$(starship init zsh)"
alias ls='ls --color=auto' ll='ls -la' cat='batcat --paging=never'
# <<< windows-setup <<<
EOF
fi
[ "$(getent passwd "$USER" | cut -d: -f7)" = "$(command -v zsh)" ] || sudo chsh -s "$(command -v zsh)" "$USER"

log "git: share Windows credentials, keep LF"
GCM="/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"
[ -x "$GCM" ] && git config --global credential.helper "$GCM"
git config --global core.autocrlf input
git config --global init.defaultBranch main
WIN_NAME=$(/mnt/c/Program\ Files/Git/cmd/git.exe config --global user.name 2>/dev/null | tr -d '\r' || true)
WIN_MAIL=$(/mnt/c/Program\ Files/Git/cmd/git.exe config --global user.email 2>/dev/null | tr -d '\r' || true)
[ -n "$WIN_NAME" ] && git config --global user.name "$WIN_NAME"
[ -n "$WIN_MAIL" ] && git config --global user.email "$WIN_MAIL"

log "Done"
echo "Open a new WSL shell to pick up PATH. Code stays on Windows (D:\\src); use WSL only for Linux-only tools."
