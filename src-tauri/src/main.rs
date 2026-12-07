#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use frosted_lib::backdrop::PlatformBackdropContext;
use frosted_lib::control::{dispatch_early_args, EarlyDispatch};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start_hidden = match dispatch_early_args(&args) {
        EarlyDispatch::Exit(code) => std::process::exit(code),
        EarlyDispatch::LaunchGui { start_hidden } => start_hidden,
    };

    #[cfg(target_os = "linux")]
    let backdrop_ctx = {
        let probe = frosted_lib::backdrop::linux::prepare_display_backend();
        PlatformBackdropContext::from_linux_probe(probe)
    };

    #[cfg(not(target_os = "linux"))]
    let backdrop_ctx = PlatformBackdropContext::native_default();

    frosted_lib::run(backdrop_ctx, start_hidden);
}
