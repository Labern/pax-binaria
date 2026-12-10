use std::path::{Component, Path, PathBuf};

const SKIP: &[&str] = &[
    ".git",
    ".build",
    "build",
    "node_modules",
    "target",
    "DerivedData",
    "Pods",
    ".swiftpm",
    "dist",
    "windows",
];

/// Every file under `root` with one of `exts`, skipping build output and ports.
pub fn walk(root: &Path, exts: &[&str]) -> Vec<PathBuf> {
    fn visit(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if SKIP.contains(&name.as_str()) || name.starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                visit(&p, exts, out);
            } else if exts.iter().any(|x| name.ends_with(x)) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, exts, &mut out);
    out.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    out
}

pub fn read(p: &Path) -> String {
    match std::fs::read(p) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => {
            eprintln!("binaria: can't read {}: {e}", p.display());
            std::process::exit(1);
        }
    }
}

/// `p` relative to `root`, with forward slashes on every platform.
pub fn rel(root: &Path, p: &Path) -> String {
    let r = p.strip_prefix(root).unwrap_or(p);
    r.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// An absolute path with `.` and `..` resolved, like Node's `path.resolve`.
pub fn resolve(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The last part of a path, splitting on either slash.
pub fn base_name(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}
