use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};

use lcu_recorder::lcu::{find_lockfile, Target};
use lcu_recorder::{frames, help, record, schema, summarize, verify};

/// Gravador redigido da LCU (champ select real -> fixtures JSONL).
#[derive(Parser)]
#[command(name = "lcu-recorder", version)]
struct Cli {
    /// Caminho do lockfile do LeagueClient (padrão: procura em C:\Riot Games).
    #[arg(long, global = true)]
    lockfile: Option<PathBuf>,
    /// Só para testes: URL base de uma LCU falsa em loopback.
    #[arg(long, global = true, hide = true)]
    base_url: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Grava eventos do WebSocket + snapshots REST até você digitar `q`.
    Record {
        /// Cenário do checklist (ex.: draft-normal, aram, trade, dodge-outro).
        #[arg(long)]
        label: String,
        #[arg(long, default_value = "captures")]
        out: PathBuf,
        /// Prefixo de URI extra para gravar (repetível).
        #[arg(long = "prefix")]
        prefixes: Vec<String>,
        /// Intervalo dos snapshots REST em ms (0 desliga).
        #[arg(long, default_value_t = 1000)]
        snapshot_ms: u64,
        /// Pede o subprotocolo `wamp` no handshake.
        #[arg(long)]
        wamp_subprotocol: bool,
        /// Para sozinho depois de N segundos.
        #[arg(long)]
        seconds: Option<u64>,
    },
    /// Salva /help?format=Full (o esquema declarado pela build instalada).
    HelpDump {
        #[arg(long, default_value = "captures")]
        out: PathBuf,
    },
    /// Procura vazamentos no JSONL. Sai com código 1 se achar algo.
    Verify {
        file: PathBuf,
        /// Termo que não pode aparecer (seu Riot ID, login...). Repetível.
        #[arg(long = "forbid")]
        forbid: Vec<String>,
    },
    /// Linha do tempo + consistência WebSocket x REST.
    Summarize { file: PathBuf },
    /// Exporta um frame WAMP por linha (formato dos testes de replay).
    Frames {
        capture: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Compara objetos capturados com os tipos do /help.
    SchemaCheck {
        capture: PathBuf,
        help: PathBuf,
        #[arg(long, default_value = summarize::SESSION)]
        uri: String,
    },
}

fn target(cli_lockfile: Option<&PathBuf>, base_url: Option<&String>) -> Result<Target> {
    if let Some(base) = base_url {
        let password = std::env::var("LCU_RECORDER_TEST_PASSWORD").unwrap_or_default();
        return Target::new(base, &password);
    }
    let path = find_lockfile(cli_lockfile.map(PathBuf::as_path)).ok_or_else(|| {
        anyhow!("lockfile do League não encontrado; abra o cliente ou use --lockfile")
    })?;
    Target::from_lockfile(&path)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("erro: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Record {
            label,
            out,
            prefixes,
            snapshot_ms,
            wamp_subprotocol,
            seconds,
        } => {
            let mut opts = record::Options::new(&label, &out);
            opts.prefixes.extend(prefixes);
            opts.snapshot_every = (snapshot_ms > 0).then(|| Duration::from_millis(snapshot_ms));
            opts.subprotocol = wamp_subprotocol;
            opts.stop_after = seconds.map(Duration::from_secs);
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let stdin = std::io::stdin();
                let mut line = String::new();
                while stdin.read_line(&mut line).map(|n| n > 0).unwrap_or(false) {
                    if tx.send(std::mem::take(&mut line)).is_err() {
                        break;
                    }
                }
            });
            opts.notes = Some(rx);
            let lockfile = cli.lockfile.clone();
            let base = cli.base_url.clone();
            let path = record::record(
                || target(lockfile.as_ref(), base.as_ref()),
                opts,
                |s| eprintln!("[lcu-recorder] {s}"),
            )?;
            println!("gravado: {}", path.display());
            let report = verify::verify_file(&path, &[])?;
            print_report(&report);
            println!(
                "próximo passo: lcu-recorder verify {} --forbid \"SeuNome\" --forbid \"SuaTag\"",
                path.display()
            );
            Ok(if report.ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Cmd::HelpDump { out } => {
            let t = target(cli.lockfile.as_ref(), cli.base_url.as_ref())?;
            let path = help::dump(&t, &out)?;
            println!("esquema salvo: {}", path.display());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Verify { file, forbid } => {
            let report = verify::verify_file(&file, &forbid)?;
            print_report(&report);
            Ok(if report.ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Cmd::Summarize { file } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("ler {}", file.display()))?;
            print!("{}", summarize::summarize(&text).render());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Frames { capture, out } => {
            let text = std::fs::read_to_string(&capture).context("ler captura")?;
            let report = verify::verify_text(&text, &[]);
            if !report.ok() {
                print_report(&report);
                return Ok(ExitCode::from(1));
            }
            std::fs::write(&out, frames::export(&text)).context("gravar frames")?;
            println!("frames: {}", out.display());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::SchemaCheck { capture, help, uri } => {
            let capture = std::fs::read_to_string(&capture).context("ler captura")?;
            let help: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&help).context("ler esquema")?)
                    .context("esquema não é JSON")?;
            print!("{}", schema::check(&capture, &help, &uri));
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_report(r: &verify::Report) {
    println!("verificação: {} linhas", r.lines);
    for w in &r.warnings {
        println!("  aviso: {w}");
    }
    if r.ok() {
        println!("  nenhum vazamento encontrado");
    } else {
        for f in &r.findings {
            println!("  VAZAMENTO: {f}");
        }
    }
}
