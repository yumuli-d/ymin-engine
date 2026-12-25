#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod native;
fn main() {
    if let Err(error) = native::run() {
        native::show_error(&error.to_string());
    }
}
