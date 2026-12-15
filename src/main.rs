//! SigmaOS-data-definition — ordered definition-plan CLI.
//!
//! Commands:
//!   sigmaos-data-definition add <file> <step> [step...]
//!   sigmaos-data-definition list <file>
//!   sigmaos-data-definition remove <file> <index>
//!   sigmaos-data-definition run <file>
//!   sigmaos-data-definition clear <file>
//!
//! A definition file holds one step per line (`#` comments allowed).
//! `run` executes each step via `sh -c`, in order, stopping at the
//! first failure.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sigmaos_data_definition::Plan;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-data-definition: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-data-definition <command>\n\
         \n\
         commands:\n\
         \x20 add <file> <step> [step...]\n\
         \x20 list <file>\n\
         \x20 remove <file> <index>\n\
         \x20 run <file>\n\
         \x20 clear <file>";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn load(path: &Path) -> Result<Plan, ExitCode> {
    Plan::load_from(path).map_err(|e| fail(format!("cannot load {}: {e}", path.display())))
}

fn save(plan: &Plan, path: &Path) -> Result<(), ExitCode> {
    plan.save_to(path)
        .map_err(|e| fail(format!("cannot save {}: {e}", path.display())))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let Some((cmd, rest)) = args.split_first() else {
        usage();
    };

    match cmd.as_str() {
        "add" => {
            let Some(f) = rest.first() else { usage() };
            let steps = &rest[1..];
            if steps.is_empty() {
                usage();
            }
            let file = PathBuf::from(f);
            let mut plan = match load(&file) {
                Ok(p) => p,
                Err(c) => return c,
            };
            if let Err(e) = plan.add_step(steps.join(" ")) {
                return fail(e);
            }
            if let Err(c) = save(&plan, &file) {
                return c;
            }
            println!("{} steps in {}", plan.len(), file.display());
            ExitCode::SUCCESS
        }
        "list" => {
            let Some(f) = rest.first() else { usage() };
            let plan = match load(Path::new(f)) {
                Ok(p) => p,
                Err(c) => return c,
            };
            for (i, s) in plan.steps().iter().enumerate() {
                println!("{:<4} {}", i + 1, s);
            }
            ExitCode::SUCCESS
        }
        "remove" => {
            let (Some(f), Some(idx)) = (rest.first(), rest.get(1)) else {
                usage()
            };
            let idx: usize = match idx.parse::<usize>() {
                Ok(v) if v > 0 => v - 1,
                _ => return fail("index must be a positive integer"),
            };
            let file = PathBuf::from(f);
            let plan = match load(&file) {
                Ok(p) => p,
                Err(c) => return c,
            };
            if idx >= plan.steps().len() {
                return fail(format!("no step {}", idx + 1));
            }
            let mut kept = Plan::new();
            for (i, s) in plan.steps().iter().enumerate() {
                if i != idx {
                    let _ = kept.add_step(s.clone());
                }
            }
            if let Err(c) = save(&kept, &file) {
                return c;
            }
            println!("{} steps in {}", kept.len(), file.display());
            ExitCode::SUCCESS
        }
        "run" => {
            let Some(f) = rest.first() else { usage() };
            let file = PathBuf::from(f);
            let plan = match load(&file) {
                Ok(p) => p,
                Err(c) => return c,
            };
            if let Err(e) = plan.validate() {
                return fail(e);
            }
            let total = plan.len();
            let mut i = 0usize;
            let result = plan.run(|step| {
                i += 1;
                println!("[{i}/{total}] {step}");
                let status = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(step)
                    .status()
                    .map_err(|e| e.to_string())?;
                if status.success() {
                    Ok(())
                } else {
                    Err(status.to_string())
                }
            });
            match result {
                Ok(done) => {
                    println!("completed {} steps", done.len());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "clear" => {
            let Some(f) = rest.first() else { usage() };
            let file = PathBuf::from(f);
            if let Err(e) = Plan::new().save_to(&file) {
                return fail(format!("cannot save: {e}"));
            }
            println!("cleared {}", file.display());
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
