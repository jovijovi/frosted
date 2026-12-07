#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use frosted_lib::backdrop::PlatformBackdropContext;

fn main() {
    #[cfg(target_os = "linux")]
    let backdrop_ctx = {
        let probe = frosted_lib::backdrop::linux::prepare_display_backend();
        PlatformBackdropContext::from_linux_probe(probe)
    };

    #[cfg(not(target_os = "linux"))]
    let backdrop_ctx = PlatformBackdropContext::native_default();

    frosted_lib::run(backdrop_ctx);
}
