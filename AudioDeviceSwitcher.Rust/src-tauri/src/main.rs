#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Trim WebView2 memory footprint: single shared renderer, capped V8 heap, no unused Edge services
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-sync --disable-extensions --renderer-process-limit=1 --js-flags=--max-old-space-size=48",
        );
    }
    audio_device_switcher_rust_lib::run()
}
