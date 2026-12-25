//! Cold Launch helper for spawning `piequeue-client.exe` (zero JVM startup!)
//! and locating the optional read-only Minecraft 1.16.1 client JAR.

use piequeue_client::AssetPack;
use scanner::AppSettings;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Locate `piequeue-client.exe` (or `piequeue-client` on non-Windows) beside the running binary,
/// falling back to `target/release/` and `target/debug/`.
pub fn find_client_binary() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "piequeue-client.exe"
    } else {
        "piequeue-client"
    };

    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let candidate = dir.join(exe_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    let fallbacks = [
        PathBuf::from("target").join("release").join(exe_name),
        PathBuf::from("target").join("debug").join(exe_name),
        PathBuf::from("piequeue").join("target").join("release").join(exe_name),
        PathBuf::from("piequeue").join("target").join("debug").join(exe_name),
    ];
    fallbacks.into_iter().find(|p| p.exists())
}

/// Spawn `piequeue-client.exe` detached with the user's current settings for instant cold play!
pub fn cold_launch_client(seed: i64, settings: &AppSettings) -> Result<String, String> {
    let Some(bin) = find_client_binary() else {
        return Err(
            "piequeue-client.exe not found beside piequeue.exe or in target/{release,debug}."
                .to_string(),
        );
    };

    let launch_rd = if settings.standard.toggle_standard_settings {
        if settings.standard.render_distance_on_world_join.enabled {
            settings.standard.render_distance_on_world_join.value.round() as i32
        } else {
            settings.standard.render_distance.round() as i32
        }
    } else {
        settings.rd_monument.max(settings.rd_entities)
    };
    let launch_fov = if settings.standard.toggle_standard_settings {
        if settings.standard.fov_on_world_join.enabled {
            settings.standard.fov_on_world_join.value
        } else {
            settings.standard.fov
        }
    } else {
        settings.fov_deg
    };

    let mut cmd = Command::new(&bin);
    cmd.arg("--seed")
        .arg(seed.to_string())
        .arg("--rd")
        .arg(launch_rd.clamp(2, 16).to_string())
        .arg("--fov")
        .arg(format!("{:.1}", launch_fov.clamp(30.0, 130.0)))
        .arg("--stretched")
        .arg(format!("{:.3}", settings.effective_preview_aspect().clamp(0.5, 2.5)));

    let jar = Path::new(&settings.minecraft_jar_path);
    if !settings.minecraft_jar_path.is_empty() && jar.exists() {
        cmd.arg("--jar").arg(jar);
    }

    if settings.prefer_dx12 {
        cmd.arg("--dx12");
    } else {
        cmd.arg("--vulkan");
    }
    if settings.world_preview.show_hotbar {
        cmd.arg("--show-hotbar");
    } else {
        cmd.arg("--hide-hotbar");
    }

    match cmd.spawn() {
        Ok(child) => Ok(format!(
            "Cold-launched seed {seed} in piequeue-client (PID {}) [{}]",
            child.id(),
            if settings.prefer_dx12 { "DX12" } else { "Vulkan" }
        )),
        Err(e) => Err(format!("Failed to launch {}: {e}", bin.display())),
    }
}

/// Load `AssetPack` from the configured Minecraft 1.16.1 JAR path, falling back gracefully.
pub fn load_asset_pack(jar_path: &str) -> AssetPack {
    let p = Path::new(jar_path);
    if !jar_path.is_empty() && p.exists() {
        AssetPack::load_from_jar(p)
    } else {
        AssetPack::fallback_only()
    }
}

/// Parse a user-entered seed string (exact `i64`, or Minecraft Java `String::hashCode()` for text seeds).
pub fn parse_mc_seed(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(n) = trimmed.parse::<i64>() {
        return Some(n);
    }
    // Exact Java String.hashCode() signed 32-bit widened to i64.
    let mut h: i32 = 0;
    for unit in trimmed.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    Some(h as i64)
}

/// Resolve a config/persistence file path cleanly in the current directory or app folder.
pub fn resolve_data_path(file_name: &str) -> PathBuf {
    let p = PathBuf::from(file_name);
    if p.is_absolute() {
        return p;
    }
    if p.exists() {
        return p;
    }
    // Also check alongside executable if not in CWD.
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let beside = dir.join(&p);
            if beside.exists() {
                return beside;
            }
        }
    }
    p
}
