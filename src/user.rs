//! The game for its player: run with the settings the launcher keeps in
//! the wc3 settings folder (`launcher.bni`'s `[graphics]`; `game.bni`, the
//! game's own options), by any program with wc3-run in it: the launcher
//! (`wc3-launcher run`) and VS Code's extension (`wc3 run`, Test Map).
//! wc3-run itself, a developer's, runs with none of them.

use std::path::{Path, PathBuf};

/// `[graphics]`'s keys and the variable of ours each one is (a key is
/// there only where it isn't our default).
pub const GRAPHICS: &[(&str, &str)] = &[
    ("antialiasing", "WC3RUN_MSAA"),
    ("texture_filtering", "WC3RUN_ANISO"),
    ("sharpness", "WC3RUN_SHARPEN"),
    ("shadows", "WC3RUN_SHADOWS"),
    ("shadow_strength", "WC3RUN_SHADOW_STRENGTH"),
    ("contact_shadows", "WC3RUN_CONTACT"),
    ("ambient_occlusion", "WC3RUN_SSAO"),
    ("reflections", "WC3RUN_REFLECTIONS"),
    ("pixel_lights", "WC3RUN_PIXEL_LIGHTS"),
    ("all_lights", "WC3RUN_ALL_LIGHTS"),
    ("smooth_foliage", "WC3RUN_A2C"),
];

/// The user's settings folder for wc3: `~/Library/Application Support/wc3`,
/// `%APPDATA%\wc3`, `$XDG_CONFIG_HOME/wc3` (`~/.config/wc3`).
/// `WC3_LAUNCHER_SETTINGS`: another (tests: not the user's own).
pub fn folder() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(f) = var("WC3_LAUNCHER_SETTINGS") {
        Some(f)
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/wc3"))
    } else if cfg!(windows) {
        var("APPDATA").map(|a| a.join("wc3"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).map(|c| c.join("wc3"))
    }
}

/// `[graphics]` of `launcher.bni`'s text, as variables.
fn graphics(text: &str) -> Vec<(&'static str, String)> {
    let doc = bni_rs::parse_text(text);
    let Some(s) = doc.section("graphics") else { return Vec::new() };
    let value = |key: &str| s.get(key).next().and_then(|i| i.fields.first()).and_then(|f| bni_rs::string::unquote(f).ok()).filter(|v| !v.is_empty());
    GRAPHICS.iter().filter_map(|(key, env)| value(key).map(|v| (*env, v))).collect()
}

/// The game's environment by the player's settings.
pub fn env() -> Vec<(&'static str, String)> {
    let Some(folder) = folder() else { return Vec::new() };
    let mut env = std::fs::read_to_string(folder.join("launcher.bni")).map(|t| graphics(&t)).unwrap_or_default();
    // The game's own options (sound, video, keys ...) kept between runs.
    env.push(("WC3RUN_REGISTRY", folder.join("game.bni").to_string_lossy().into_owned()));
    env
}

/// `<program> run <folder> [arguments]`: the game on this thread, the
/// process's first, with the player's settings (a variable the caller set
/// stays the caller's). It ends as the game does; else 1, what's wrong
/// said.
pub fn run(program: &str, args: &[String]) -> i32 {
    let Some(folder) = args.first() else {
        eprintln!("usage: {program} run <the game's folder, or its War3.exe> [the game's arguments]");
        return 2;
    };
    crate::os::process_ready();
    for (k, v) in env() {
        if std::env::var_os(k).is_none() {
            // SAFETY: the process's first thread, alone yet.
            unsafe { std::env::set_var(k, v) };
        }
    }
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,cranelift_jit=warn,cranelift_codegen=warn")).format_timestamp_millis().try_init();
    // The guest's memory first: AppKit maps into the low 4 GB.
    let played = crate::cpu::new().map_err(|e| e.to_string()).and_then(|mut cpu| {
        crate::crash::install();
        crate::play(&mut cpu, Path::new(folder), &args[1..])
    });
    match played {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graphics_kept_given_as_variables() {
        assert_eq!(graphics("[game]\nfolder=\"x\"\n"), []);
        assert_eq!(graphics("[graphics]\nshadows=\"0\"\nantialiasing=\"1\"\nunknown=\"2\"\nsharpness=\"\"\n"), [("WC3RUN_MSAA", "1".to_string()), ("WC3RUN_SHADOWS", "0".to_string())]);
    }
}
