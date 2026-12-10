//! Entry point for the Markdown Viewer application.
//! Handles both GUI and streaming (pipe) modes.

use content::ContentUpdate;
use log::{debug, error, info};
use source::Source;
use std::env;
use std::fs;
use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;

mod content;
mod detach;
mod error;
mod gui;
mod markdown;
mod menu;
mod plugins;
mod source;
mod streaming;

const USAGE: &str =
    "usage: homo [--wait] [FILE | [user@]host:path]\n       command | homo [--wait]";

struct CliArgs {
    /// Keep the terminal attached until the window closes, with logs on stderr.
    wait: bool,
    target: Option<String>,
}

/// What the window shows. A document is already read, so a launch that
/// reaches the GUI never opens an empty window.
enum Launch {
    Pipe,
    /// `source_name` is the path or `host:path` the user typed.
    Document {
        source_name: String,
        markdown: String,
        remote: bool,
    },
}

fn main() -> ExitCode {
    env_logger::Builder::from_default_env()
        .format_timestamp_secs()
        .init();

    let cli = parse_args(env::args().skip(1));
    debug!("Wait: {}, target: {:?}", cli.wait, cli.target);

    let launch = match prepare_launch(cli.target.as_deref()) {
        Ok(launch) => launch,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    if cli.wait || detach::is_detached_child() {
        run_gui(launch);
        return ExitCode::SUCCESS;
    }
    detach(&cli, &launch)
}

fn parse_args(args: impl Iterator<Item = String>) -> CliArgs {
    let mut cli = CliArgs {
        wait: false,
        target: None,
    };
    for arg in args {
        match arg.as_str() {
            "--wait" | "-w" => cli.wait = true,
            _ if cli.target.is_none() => cli.target = Some(arg),
            _ => {}
        }
    }
    cli
}

fn prepare_launch(target: Option<&str>) -> Result<Launch, String> {
    let Some(target) = target else {
        if io::stdin().is_terminal() {
            return Err(USAGE.to_string());
        }
        return Ok(Launch::Pipe);
    };
    let (markdown, remote) = if detach::is_detached_child() {
        (read_from_parent()?, detach::is_remote_document())
    } else {
        let source = source::resolve(target)?;
        let remote = matches!(source, Source::Remote(_));
        (read_document(source)?, remote)
    };
    Ok(Launch::Document {
        source_name: target.to_string(),
        markdown,
        remote,
    })
}

/// The parent reads the document before it returns, so a caller may delete
/// the file right after `homo file.md`, and ssh prompts reach the terminal.
fn read_document(source: Source) -> Result<String, String> {
    match source {
        Source::Local(path) => {
            fs::read_to_string(&path).map_err(|error| format!("homo: {path}: {error}"))
        }
        Source::Remote(remote) => {
            info!("Fetching remote file: {}", remote.display_name());
            source::fetch_remote(&remote)
        }
    }
}

/// The detached child never touches the target again: it may be gone already.
fn read_from_parent() -> Result<String, String> {
    io::read_to_string(io::stdin())
        .map_err(|error| format!("homo: cannot read the document from the parent: {error}"))
}

fn detach(cli: &CliArgs, launch: &Launch) -> ExitCode {
    let (payload, remote) = match launch {
        Launch::Document {
            markdown, remote, ..
        } => (Some(markdown.as_str()), *remote),
        Launch::Pipe => (None, false),
    };
    let args: Vec<String> = cli.target.iter().cloned().collect();
    match detach::spawn_detached(&args, payload, remote) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("homo: cannot start the viewer in the background: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_gui(launch: Launch) {
    if let Err(e) = plugins::manager::initialize_plugins() {
        error!("Failed to initialize plugin system: {e}");
    }

    let (sender, receiver) = mpsc::channel::<ContentUpdate>();
    let is_pipe_mode = matches!(launch, Launch::Pipe);
    thread::spawn(move || feed_content(launch, sender));
    gui::run_app(Some(receiver), is_pipe_mode);
    debug!("Application exiting");
}

fn feed_content(launch: Launch, sender: mpsc::Sender<ContentUpdate>) {
    match launch {
        Launch::Pipe => {
            if let Err(e) = streaming::read_from_pipe(sender) {
                error!("Streaming thread failed: {e}");
            }
        }
        Launch::Document {
            source_name,
            markdown,
            remote,
        } => streaming::send_document(sender, markdown, &source_name, remote),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> CliArgs {
        parse_args(list.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn test_parse_args_flag_in_any_position() {
        let cli = args(&["-w", "a.md"]);
        assert!(cli.wait);
        assert_eq!(cli.target.as_deref(), Some("a.md"));

        let cli = args(&["a.md", "--wait"]);
        assert!(cli.wait);
        assert_eq!(cli.target.as_deref(), Some("a.md"));
    }

    #[test]
    fn test_parse_args_defaults_to_detach() {
        let cli = args(&["a.md"]);
        assert!(!cli.wait);
        assert_eq!(args(&[]).target, None);
    }
}
