//! openstage-a11y: checks a file or a folder of web pages against the OpenStage accessibility rules (A11Y-1).
//!
//!   openstage-a11y check <file or folder> [--json] [--project <project.json>] [--settings <settings.json>] [--strict]
//!   openstage-a11y repairs <file.docx> [--json]
//!   openstage-a11y repair <file.docx> --to <new.docx> [--choices <choices.json>] [--no-automatic] [--json]
//!   openstage-a11y rules [--json]
//!
//! `repairs` lists what can be done about each finding of a Word file. `repair` writes a new copy: with the repairs
//! that need no asking (unless `--no-automatic`), and those in the choices file, a list such as
//! `[{ "id": "heading-unmarked word/document.xml#object=paragraph 2", "answer": "2" }]`. It never writes over a file.
//!
//! It prints each rule's status and the findings, in words. `--json` prints the report as A11Y-1 section 4 sets it
//! out. `--project` reads the project's `accessibilityChecks` (ignored rules and findings, and blockers);
//! `--settings` reads a file that holds that object by itself. The exit code is 0 whatever is found, so a check never
//! stops a build; `--strict` makes it 1 when a finding of a blocker rule fails, for a build that asks for that. It is
//! 2 when the input cannot be read.

use openstage_a11y::repair::{self, Ask, Choice, Tier};
use openstage_a11y::{catalogue::catalogue, check_path, Options, Report, Settings, Status};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("usage: openstage-a11y check <file or folder> [--json] [--project <project.json>] [--settings <settings.json>] [--strict]");
    eprintln!("       openstage-a11y repairs <file.docx> [--json]");
    eprintln!("       openstage-a11y repair <file.docx> --to <new.docx> [--choices <choices.json>] [--no-automatic] [--json]");
    eprintln!("       openstage-a11y rules [--json]");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("rules") => {
            if args.iter().any(|a| a == "--json") {
                println!("{}", openstage_a11y::catalogue::RULES_JSON.trim_end());
            } else {
                let cat = catalogue();
                println!("{} revision {}, WCAG {} AA", cat.catalogue, cat.revision, cat.wcag);
                for r in &cat.rules {
                    let kind = if r.is_person() { "for a person" } else { r.basis.as_str() };
                    println!("{:<22} {:<16} {:<14} {}", r.id, r.wcag.join(", "), kind, r.title);
                }
            }
            ExitCode::SUCCESS
        }
        Some("check") => check(&args[1..]),
        Some("repairs") => list_repairs(&args[1..]),
        Some("repair") => make_repairs(&args[1..]),
        Some("--version") | Some("-V") => {
            println!("openstage-a11y {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

fn check(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let (mut json, mut strict) = (false, false);
    let mut settings = Settings::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            "--project" | "--settings" => {
                let Some(p) = args.get(i + 1) else { return usage() };
                let text = match std::fs::read(p) {
                    Ok(b) => openstage_a11y::text_of(&b),
                    Err(e) => {
                        eprintln!("{p} could not be read: {e}");
                        return ExitCode::from(2);
                    }
                };
                let value: serde_json::Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{p} is not JSON: {e}");
                        return ExitCode::from(2);
                    }
                };
                settings = if args[i] == "--project" {
                    Settings::from_project(&value)
                } else {
                    Settings::from_project(&serde_json::json!({ openstage_a11y::settings::MEMBER: value }))
                };
                i += 1;
            }
            a if !a.starts_with("--") && input.is_none() => input = Some(PathBuf::from(a)),
            _ => return usage(),
        }
        i += 1;
    }
    let Some(input) = input else { return usage() };
    let mut report = match check_path(&input, &Options::default()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{} {e}", input.display());
            return ExitCode::from(2);
        }
    };
    settings.apply(&mut report);
    if json {
        println!("{}", serde_json::to_string_pretty(&report).expect("a report is always JSON"));
    } else {
        print_words(&report);
    }
    if strict && !report.blocking.is_empty() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Says what went wrong, and gives the exit code for an input that cannot be read.
fn sorry(text: String) -> ExitCode {
    eprintln!("{text}");
    ExitCode::from(2)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{} could not be read: {e}", path.display()))
}

fn list_repairs(args: &[String]) -> ExitCode {
    let json = args.iter().any(|a| a == "--json");
    let [input] = &args.iter().filter(|a| *a != "--json").collect::<Vec<_>>()[..] else { return usage() };
    let found = read(Path::new(input)).and_then(|b| repair::offers(input, &b, &Options::default()).map_err(|e| format!("{input} {e}")));
    let found = match found {
        Ok(f) => f,
        Err(e) => return sorry(e),
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&found.offers).expect("offers are always JSON"));
        return ExitCode::SUCCESS;
    }
    for (o, f) in found.offers.iter().zip(&found.report.findings) {
        let tier = match o.tier {
            Tier::Automatic => "Automatic",
            Tier::Guided => "Guided",
            Tier::Manual => "Needs your words",
            Tier::ByHand => "By hand in Word",
        };
        println!("{tier}: {}", o.id);
        println!("    {}", f.message);
        println!("    {}", if o.tier == Tier::ByHand { &f.fix } else { &o.action });
        if o.ask != Ask::Nothing {
            println!("    Suggested answer: {}", o.suggestion.as_deref().unwrap_or("none; it needs yours"));
        }
    }
    ExitCode::SUCCESS
}

fn make_repairs(args: &[String]) -> ExitCode {
    let (mut input, mut to, mut choices) = (None, None, Vec::<Choice>::new());
    let (mut json, mut automatic) = (false, true);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "--no-automatic" => automatic = false,
            "--to" | "--choices" => {
                let Some(p) = args.get(i + 1) else { return usage() };
                if args[i] == "--to" {
                    to = Some(PathBuf::from(p));
                } else {
                    let list = read(Path::new(p)).and_then(|b| serde_json::from_str(&openstage_a11y::text_of(&b)).map_err(|e| format!("{p} is not a list of choices: {e}")));
                    match list {
                        Ok(l) => choices = l,
                        Err(e) => return sorry(e),
                    }
                }
                i += 1;
            }
            a if !a.starts_with("--") && input.is_none() => input = Some(PathBuf::from(a)),
            _ => return usage(),
        }
        i += 1;
    }
    let (Some(input), Some(to)) = (input, to) else { return usage() };
    let name = input.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let done = read(&input).and_then(|b| repair::repair(&name, &b, &choices, automatic, &Options::default()).map_err(|e| format!("{} {e}", input.display())));
    let done = match done {
        Ok(d) => d,
        Err(e) => return sorry(e),
    };
    // A new file only: this fails when there is one of that name, the input itself among them.
    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(&to).and_then(|mut f| std::io::Write::write_all(&mut f, &done.bytes));
    if let Err(e) = written {
        return sorry(format!("{} could not be written: {e}", to.display()));
    }
    if json {
        let all = serde_json::json!({ "done": done.done, "skipped": done.skipped, "before": done.before, "after": done.after });
        println!("{}", serde_json::to_string_pretty(&all).expect("a report is always JSON"));
        return ExitCode::SUCCESS;
    }
    println!("{} repair{} made in {}", done.done.len(), if done.done.len() == 1 { "" } else { "s" }, to.display());
    for d in &done.done {
        println!("  {}: {}", d.rule, d.action);
    }
    for s in &done.skipped {
        println!("Not made: {}", s.id);
        println!("    {}", s.reason);
    }
    println!("{}", done.before.summary_line("Before"));
    println!("{}", done.after.summary_line("After"));
    ExitCode::SUCCESS
}

fn print_words(r: &Report) {
    println!("{} ({}, {} file{})", r.input.name, r.input.kind, r.input.files, if r.input.files == 1 { "" } else { "s" });
    println!("{}", r.summary_line("Accessibility"));
    println!();
    for rule in &r.rules {
        let s = rule.status;
        println!("{} {:<14} {:<22} {}", s.symbol(), s.word(), rule.rule, rule.title);
    }
    if !r.findings.is_empty() {
        println!();
        for f in &r.findings {
            let place = f.at.key();
            let more = if f.count > 1 { format!(" (and {} more like it)", f.count - 1) } else { String::new() };
            println!("{} {}: {} {}{more}", f.status.symbol(), f.status.word(), f.rule, place);
            println!("    {}", f.message);
            if !f.fix.is_empty() {
                println!("    What to do: {}", f.fix);
            }
        }
    }
    if !r.checklist.is_empty() {
        println!();
        println!("Only a person can check:");
        for c in &r.checklist {
            println!("  {}: {}", c.title, c.message);
        }
    }
    if !r.limits.is_empty() {
        println!();
        println!("What this check could not do:");
        for l in &r.limits {
            println!("  {l}");
        }
    }
    if !r.blocking.is_empty() {
        println!();
        println!("Blocking publishing, because the project made these rules blockers:");
        for k in &r.blocking {
            println!("  {} {k}", Status::Fail.symbol());
        }
    }
}
