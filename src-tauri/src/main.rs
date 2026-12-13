// Sembunyikan jendela konsol tambahan di build rilis Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fynx_launcher_lib::run();
}
