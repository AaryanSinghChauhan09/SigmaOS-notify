#![forbid(unsafe_code)]

use sigmaos_notify::{
    daemon, history::History, notification::Notification, rules::RuleSet, spool::Spool, Urgency,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

fn usage() -> &'static str {
    "Usage: sigmaos-notify <command> [options]\n\
     \n\
     Commands:\n\
     \x20 send --app <name> --summary <text> [--body <text>] [--urgency low|normal|critical]\n\
     \x20      [--timeout <ms>] [--icon <name>] [--category <cat>] [--spool <dir>]\n\
     \x20 daemon [--once] [--interval <ms>] [--spool <dir>] [--history <file>] [--rules <file>]\n\
     \x20      [--popup <cmd...>]\n\
     \x20 history [--limit <n>] [--json] [--history <file>]\n\
     \x20 rules validate <file>\n\
     \n\
     Defaults: spool=/run/sigmaos/notify, history=/var/lib/sigmaos/notify/history.jsonl\n\
     \x20 -h, --help"
}

struct Cli {
    positional: Vec<String>,
    opts: Vec<(String, String)>,
    flags: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli {
        positional: Vec::new(),
        opts: Vec::new(),
        flags: Vec::new(),
    };
    let value_opts = [
        "--app",
        "--summary",
        "--body",
        "--urgency",
        "--timeout",
        "--icon",
        "--category",
        "--spool",
        "--history",
        "--rules",
        "--interval",
        "--limit",
        "--popup",
    ];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--popup" {
            // consumes the rest as argv template
            let rest: Vec<String> = args[i + 1..].to_vec();
            if rest.is_empty() {
                return Err("--popup requires a command".into());
            }
            cli.opts.push(("--popup".into(), rest.join(" ")));
            break;
        }
        if let Some((k, v)) = a.split_once('=') {
            if value_opts.contains(&format!("--{k}").as_str()) || value_opts.contains(&a) {
                cli.opts.push((format!("--{k}"), v.to_string()));
                i += 1;
                continue;
            }
        }
        if value_opts.contains(&a) {
            i += 1;
            let v = args.get(i).ok_or(format!("{a} requires a value"))?;
            cli.opts.push((a.to_string(), v.clone()));
        } else if a.starts_with('-') {
            cli.flags.push(a.to_string());
        } else {
            cli.positional.push(a.to_string());
        }
        i += 1;
    }
    Ok(cli)
}

impl Cli {
    fn opt(&self, name: &str) -> Option<&str> {
        self.opts
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

fn opt_path(cli: &Cli, name: &str, default: &str) -> PathBuf {
    PathBuf::from(cli.opt(name).unwrap_or(default))
}

fn load_rules(cli: &Cli) -> Result<RuleSet, String> {
    match cli.opt("--rules") {
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("rules: {e}"))?;
            serde_json::from_str(&text).map_err(|e| format!("rules parse: {e}"))
        }
        None => Ok(RuleSet::default()),
    }
}

fn cmd_send(cli: &Cli) -> Result<ExitCode, String> {
    let app = cli.opt("--app").ok_or("send requires --app")?;
    let summary = cli.opt("--summary").ok_or("send requires --summary")?;
    let mut n = Notification::new(app, summary);
    if let Some(b) = cli.opt("--body") {
        n.body = b.to_string();
    }
    if let Some(u) = cli.opt("--urgency") {
        n.urgency = Urgency::parse(u).ok_or(format!("bad urgency '{u}'"))?;
    }
    if let Some(t) = cli.opt("--timeout") {
        n.timeout_ms = t.parse().map_err(|_| "bad --timeout".to_string())?;
    }
    n.icon = cli.opt("--icon").map(str::to_string);
    n.category = cli.opt("--category").map(str::to_string);
    let spool =
        Spool::open(&opt_path(cli, "--spool", "/run/sigmaos/notify")).map_err(|e| e.to_string())?;
    let path = spool.send(&n).map_err(|e| e.to_string())?;
    if cli.has("--json") {
        println!(
            "{}",
            serde_json::json!({"queued": path.display().to_string()})
        );
    } else {
        println!("queued {}", path.display());
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_daemon(cli: &Cli) -> Result<ExitCode, String> {
    let spool =
        Spool::open(&opt_path(cli, "--spool", "/run/sigmaos/notify")).map_err(|e| e.to_string())?;
    let hist_path = opt_path(cli, "--history", "/var/lib/sigmaos/notify/history.jsonl");
    let mut hist = History::open(&hist_path, 500).map_err(|e| e.to_string())?;
    let rules = load_rules(cli)?;
    let interval = cli
        .opt("--interval")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(1000);
    let popup: Option<Vec<String>> = cli
        .opt("--popup")
        .map(|v| v.split_whitespace().map(str::to_string).collect());
    let once = cli.has("--once");
    loop {
        match daemon::poll_once(&spool, &rules, &mut hist, popup.as_deref()) {
            Ok(processed) => {
                if cli.has("--json") {
                    println!("{}", serde_json::to_string(&processed).unwrap_or_default());
                } else if !processed.is_empty() {
                    for p in &processed {
                        println!(
                            "#{} {} ({}): shown={} silent={}",
                            p.id, p.file, p.timeout_ms, p.shown, p.silent
                        );
                    }
                }
            }
            Err(e) => eprintln!("daemon poll error: {e}"),
        }
        if once {
            return Ok(ExitCode::SUCCESS);
        }
        std::thread::sleep(Duration::from_millis(interval));
    }
}

fn cmd_history(cli: &Cli) -> Result<ExitCode, String> {
    let hist = History::open(
        &opt_path(cli, "--history", "/var/lib/sigmaos/notify/history.jsonl"),
        500,
    )
    .map_err(|e| e.to_string())?;
    let limit = cli
        .opt("--limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let entries = hist.entries(limit).map_err(|e| e.to_string())?;
    if cli.has("--json") {
        println!("{}", serde_json::to_string_pretty(&entries).unwrap());
    } else {
        for e in entries {
            println!(
                "[{}] {} — {}{}",
                e.ts,
                e.notification.app_name,
                e.notification.summary,
                if e.shown { "" } else { " (silent)" }
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_rules_validate(cli: &Cli) -> Result<ExitCode, String> {
    let file = cli
        .positional
        .get(2)
        .ok_or("rules validate requires a file")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{e}"))?;
    let rs: RuleSet = serde_json::from_str(&text).map_err(|e| format!("invalid rules: {e}"))?;
    println!("{} rule(s) valid", rs.rules.len());
    Ok(ExitCode::SUCCESS)
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!("{}", usage());
        std::process::exit(if args.is_empty() { 2 } else { 0 });
    }
    let cli = parse_args(&args)?;
    let cmd = cli.positional.first().map(String::as_str).unwrap_or("");
    let result = match cmd {
        "send" => cmd_send(&cli),
        "daemon" => cmd_daemon(&cli),
        "history" => cmd_history(&cli),
        "rules" => cmd_rules_validate(&cli),
        _ => Err(format!("unknown command '{cmd}'\n{}", usage())),
    };
    match result {
        Ok(code) => Ok(code),
        Err(e) => {
            eprintln!("sigmaos-notify: {e}");
            std::process::exit(2);
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("sigmaos-notify: {e}");
            ExitCode::from(2)
        }
    }
}
