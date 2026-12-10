# Windows dev machine setup

The scripts that set up the Windows PC used for the ports. Each one is safe to re-run: anything already installed is skipped. Each asks for one UAC prompt and writes a log and a status file to `C:\dev`.

| Script | What it does |
|---|---|
| `setup.ps1` | The toolchain: Git, Node, Rust, LLVM/clang, CMake, Ninja, VS Build Tools, WebView2 and developer settings. Optional `-WithDocker` and `-WithSwift`. |
| `devdrive.ps1` | A Dev Drive (ReFS, performance mode) at D:, mounted at boot, with package caches moved onto it. Code goes in `D:\src\<owner>\<repo>`. |
| `extras.ps1` | Fonts (Inter, Cascadia Code, JetBrains Mono Nerd Font), Windows Terminal defaults and command-line tools. |
| `user-tools.ps1` | Per-user tools. |
| `mactype.ps1 -TestApps 'Usage.exe',...` | Excludes ported apps from MacType, so they're checked as other users will see them. |
| `zsh-windows.ps1`, `wsl-setup.sh` | A Mac-like shell on Windows, and WSL for Linux-only tooling. |
