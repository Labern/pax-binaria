// binaria (Pax Binaria): ports apps between platforms, in either direction.
//   binaria scan   <app dir> [--target windows|linux|ios|all] [--out dir] [--knowledge file]
//   binaria design <app dir> [--out dir]
//   binaria tests  <app dir> --to rust [--rust port.rs] [--use crate::path::*] [--out dir]
//   binaria checks <app dir> --target windows [--rust port.rs] [--port dir] [--out dir] [--knowledge file]
//
// One native binary for Windows, macOS and Linux. The knowledge base is built
// in; --knowledge points at another copy (say, one you're adding to).

mod checks;
mod design;
mod files;
mod js;
mod rust_sigs;
mod scan;
mod swift;
mod translate;

use std::path::{Path, PathBuf};

const USAGE: &str = "usage: binaria scan|design|tests|checks <app dir> [--target windows|linux|ios|all] [--to rust] [--rust port.rs] [--port dir] [--out dir]";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (Some(cmd), Some(dir)) = (argv.first(), argv.get(1)) else {
        println!("{USAGE}");
        std::process::exit(1);
    };
    let rest = &argv[2..];
    let flag = |name: &str| -> Option<String> {
        let k = rest.iter().position(|a| *a == format!("--{name}"))?;
        rest.get(k + 1).cloned()
    };
    let read_text = |p: &str| files::read(Path::new(p));

    let root = files::resolve(Path::new(dir));
    let root_str = root.to_string_lossy().into_owned();
    let out_dir = files::resolve(Path::new(&flag("out").unwrap_or_else(|| "out".into())));
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("binaria: can't create {}: {e}", out_dir.display());
        std::process::exit(1);
    }
    let save = |name: &str, text: &str| {
        let p: PathBuf = out_dir.join(name);
        if let Err(e) = std::fs::write(&p, text) {
            eprintln!("binaria: can't write {}: {e}", p.display());
            std::process::exit(1);
        }
        println!("wrote {}", p.display());
    };
    let knowledge = || {
        scan::load_knowledge(
            &flag("knowledge")
                .map(|p| read_text(&p))
                .unwrap_or_else(|| scan::KNOWLEDGE.to_string()),
        )
    };

    match cmd.as_str() {
        "scan" => {
            let r = scan::scan(&root, &root_str, &knowledge());
            save(
                "scan.md",
                &scan::scan_report(&r, &flag("target").unwrap_or_else(|| "all".into())),
            );
            save("scan.json", &js::pretty(&r.to_json()));
        }
        "design" => {
            let d = design::extract_design(&root, &root_str);
            save("design.md", &design::design_report(&d));
            save("design.json", &js::pretty(&d.to_json()));
            save("design.css", &design::design_css(&d));
        }
        "tests" => {
            if flag("to").as_deref() != Some("rust") {
                eprintln!("only --to rust so far");
                std::process::exit(1);
            }
            let suites = translate::extract_tests(&root);
            let opts = translate::Options {
                rust: flag("rust").map(|p| read_text(&p)),
                use_path: flag("use").filter(|u| !u.is_empty()),
            };
            let r = translate::tests_to_rust(&suites, &translate::read_app_decls(&root), &opts);
            println!(
                "{} translated, {} left for hand-porting",
                r.translated, r.ignored
            );
            save("tests.rs", &r.code);
            save("tests.md", &r.report);
            save("tests.json", &js::pretty(&translate::suites_json(&suites)));
        }
        "checks" => {
            let target = flag("target").unwrap_or_else(|| "windows".into());
            let s = scan::scan(&root, &root_str, &knowledge());
            let d = design::extract_design(&root, &root_str);
            let opts = translate::Options {
                rust: flag("rust").map(|p| read_text(&p)),
                use_path: None,
            };
            let t = translate::tests_to_rust(
                &translate::extract_tests(&root),
                &translate::read_app_decls(&root),
                &opts,
            );
            let port = flag("port")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("port"));
            let c = checks::build_checks(&root, &target, &s, &d, Some(&t), &files::resolve(&port));
            save(
                &format!("checks-{target}.md"),
                &checks::checks_report(&target, &c),
            );
            save(
                &format!("checks-{target}.json"),
                &js::pretty(&serde_json::Value::Array(
                    c.checks.iter().map(checks::Check::to_json).collect(),
                )),
            );
        }
        _ => {
            eprintln!("unknown command {cmd}");
            std::process::exit(1);
        }
    }
}
