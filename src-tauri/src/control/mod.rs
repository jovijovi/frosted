pub mod cli;
pub mod mcp;
pub mod protocol;
pub mod runtime;
pub mod transport;

use crate::control::protocol::{ControlRequest, ControlResponse};
use crate::control::transport::{ControlClient, ControlEndpoint, TransportError};
use std::io;

pub trait ControlBackend {
    fn send(
        &self,
        request: &ControlRequest,
        auto_launch: bool,
    ) -> Result<ControlResponse, TransportError>;
}

pub struct LiveControlBackend {
    endpoint: ControlEndpoint,
}

impl LiveControlBackend {
    pub fn resolve() -> Self {
        Self {
            endpoint: ControlEndpoint::resolve(),
        }
    }
}

impl ControlBackend for LiveControlBackend {
    fn send(
        &self,
        request: &ControlRequest,
        auto_launch: bool,
    ) -> Result<ControlResponse, TransportError> {
        ControlClient::send_with_auto_launch(&self.endpoint, request, auto_launch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlyDispatch {
    Exit(i32),
    LaunchGui { start_hidden: bool },
}

/// On Windows release builds (`windows_subsystem = "windows"`), attaches to the parent
/// terminal console for interactive CLI invocations (`ctl`, `--help`, `--version`) while
/// leaving redirected pipes and MCP stdio untouched.
#[cfg(windows)]
fn attach_parent_console_for_cli() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    // SAFETY: Standard Win32 call; fails harmlessly if no parent console exists or stdio is piped.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console_for_cli() {}

fn top_level_usage() -> &'static str {
    "Frosted — Cross-platform frameless desktop frosted-glass overlay\n\
\n\
Usage:\n\
  frosted [--hidden]             Launch Frosted (or focus existing instance)\n\
  frosted ctl <command> [args]   Control a running Frosted instance from CLI\n\
  frosted mcp                    Run Frosted as a stdio MCP server for AI agents\n\
  frosted --help | --version     Show help or version\n\
\n\
Run 'frosted ctl --help' for all control subcommands.\n"
}

/// Dispatches non-GUI subcommands (`ctl`, `mcp`, `--help`, `--version`) and single-instance
/// activation BEFORE GTK/WebKitGTK/Tauri initialization, keeping CLI/MCP stdout clean.
pub fn dispatch_early_args(args: &[String]) -> EarlyDispatch {
    // Ignore macOS Finder Process Serial Number argument when launched from .app bundle.
    let filtered: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with("-psn_"))
        .cloned()
        .collect();

    if filtered.is_empty() {
        let endpoint = ControlEndpoint::resolve();
        if ControlClient::try_wake_existing_instance(&endpoint, false) {
            return EarlyDispatch::Exit(0);
        }
        return EarlyDispatch::LaunchGui {
            start_hidden: false,
        };
    }

    match filtered[0].as_str() {
        "ctl" => {
            attach_parent_console_for_cli();
            let backend = LiveControlBackend::resolve();
            let code = cli::execute_with_backend(
                &filtered[1..],
                &backend,
                io::stdout().lock(),
                io::stderr().lock(),
            );
            EarlyDispatch::Exit(code)
        }
        "mcp" => {
            if filtered.len() > 1 {
                attach_parent_console_for_cli();
                if matches!(filtered[1].as_str(), "-h" | "--help") {
                    println!("Usage: frosted mcp\n\nStarts Frosted's newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout.");
                    return EarlyDispatch::Exit(0);
                }
                eprintln!(
                    "error: unexpected argument '{}' for 'frosted mcp'",
                    filtered[1]
                );
                return EarlyDispatch::Exit(2);
            }
            let backend = LiveControlBackend::resolve();
            let code = mcp::serve_stdio(&backend, io::stdin().lock(), io::stdout().lock());
            EarlyDispatch::Exit(code)
        }
        "--hidden" if filtered.len() == 1 => {
            let endpoint = ControlEndpoint::resolve();
            if ControlClient::try_wake_existing_instance(&endpoint, true) {
                return EarlyDispatch::Exit(0);
            }
            EarlyDispatch::LaunchGui { start_hidden: true }
        }
        "-h" | "--help" => {
            attach_parent_console_for_cli();
            print!("{}", top_level_usage());
            EarlyDispatch::Exit(0)
        }
        "-V" | "--version" => {
            attach_parent_console_for_cli();
            println!("frosted {}", env!("CARGO_PKG_VERSION"));
            EarlyDispatch::Exit(0)
        }
        other => {
            attach_parent_console_for_cli();
            eprintln!("error: unknown argument '{other}'. Run 'frosted --help' for usage.");
            EarlyDispatch::Exit(2)
        }
    }
}
