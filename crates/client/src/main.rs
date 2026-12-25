//! PieQueue standalone native Rust Minecraft 1.16.1 client entry point.
//!
//! Usage:
//! `piequeue-client --seed <i64> [--rd 8] [--fov 110] [--stretched 1.0] [--jar <path>] [--vulkan]`

use std::path::PathBuf;

use piequeue_client::{run_native_client, ClientConfig};

fn main() {
    let mut cfg = ClientConfig::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" | "-s" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.seed = val.parse::<i64>().unwrap_or_else(|_| {
                        eprintln!("Invalid --seed value: {val}");
                        std::process::exit(2);
                    });
                    i += 1;
                }
            }
            "--rd" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.render_distance = val.parse::<i32>().unwrap_or(8).clamp(2, 16);
                    i += 1;
                }
            }
            "--fov" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.fov_deg = val.parse::<f32>().unwrap_or(110.0).clamp(50.0, 130.0);
                    i += 1;
                }
            }
            "--stretched" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.stretched_aspect = val.parse::<f32>().unwrap_or(1.0).clamp(0.5, 2.5);
                    i += 1;
                }
            }
            "--jar" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.jar_path = PathBuf::from(val);
                    i += 1;
                }
            }
            "--vulkan" => {
                cfg.prefer_dx12 = false;
            }
            "--dx12" => {
                cfg.prefer_dx12 = true;
            }
            "--f5" => {
                if let Some(val) = args.get(i + 1) {
                    cfg.initial_f5 = val.parse::<u8>().unwrap_or(0).min(2);
                    i += 1;
                }
            }
            "--hide-hotbar" => {
                cfg.show_hotbar = false;
            }
            "--show-hotbar" => {
                cfg.show_hotbar = true;
            }
            "--help" | "-h" => {
                println!("Usage: piequeue-client --seed <i64> [--rd 8] [--fov 110] [--stretched 1.0] [--jar <path>] [--dx12|--vulkan]");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
            }
        }
        i += 1;
    }

    if let Err(err) = run_native_client(cfg) {
        eprintln!("piequeue-client error: {err}");
        std::process::exit(1);
    }
}
