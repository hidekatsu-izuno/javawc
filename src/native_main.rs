//! Only the app-specific data and selected entry points are linked per deployment.
#![cfg_attr(all(windows, javawc_desktop), windows_subsystem = "windows")]

#[cfg(javawc_image)]
fn main() -> std::process::ExitCode {
    use javawc::Application;

    // SAFETY: The native builder provides immutable bytes produced by its
    // matching Wasmtime engine. No run-time input can select a different image.
    static APP: Application = unsafe {
        Application::new(
            include_bytes!(env!("JAVAWC_NATIVE_METADATA")),
            include_bytes!(env!("JAVAWC_NATIVE_CODE")),
            include_bytes!(env!("JAVAWC_NATIVE_SELECTION")),
        )
    };
    APP.run()
}

#[cfg(not(javawc_image))]
fn main() -> std::process::ExitCode {
    eprintln!("Use javawc-cli native to build an application.");
    std::process::ExitCode::FAILURE
}
