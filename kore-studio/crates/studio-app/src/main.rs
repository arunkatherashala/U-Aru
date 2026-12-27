//! KORE Studio.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::path::PathBuf;
use std::time::Duration;
use studio_app::app::{Options, StudioApp};

fn main() -> eframe::Result {
    let (options, data) = match parse(std::env::args().skip(1)) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    match studio_app::log_file::init(&data) {
        Ok(path) => log::info!(target: "kore_studio", "started, log in {}", path.display()),
        Err(e) => eprintln!("no log file: {e}"),
    }
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("KORE Studio")
            .with_inner_size([1440.0, 860.0])
            .with_min_inner_size([900.0, 560.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let result = eframe::run_native(
        "kore-studio",
        native,
        Box::new(move |cc| {
            if let Some(s) = &cc.wgpu_render_state {
                let i = s.adapter.get_info();
                log::info!(target: "kore_studio", "adapter: {} ({:?}, {:?})", i.name, i.device_type, i.backend);
            }
            Ok(Box::new(StudioApp::new(&cc.egui_ctx, &data, options)))
        }),
    );
    match &result {
        Ok(()) => log::info!(target: "kore_studio", "closed"),
        Err(e) => log::error!(target: "kore_studio", "stopped: {e}"),
    }
    result
}

/// Options and the app's data folder.
fn parse(args: impl Iterator<Item = String>) -> Result<(Options, PathBuf), String> {
    let mut o = Options::default();
    let mut data =
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("kore-studio");
    let mut args = args;
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--import" => o.import = Some(value()?.into()),
            "--select" => o.select = Some(value()?),
            "--script" => o.script_tab = true,
            "--shots" => o.shots_tab = true,
            "--shot" => o.shot_side = true,
            "--item" => o.item = Some(value()?.parse().map_err(|_| "--item needs a number".to_string())?),
            "--world" => o.world_tab = true,
            "--film-camera" => o.through_camera = true,
            "--time" => o.time = Some(value()?.parse().map_err(|_| "--time needs seconds".to_string())?),
            "--play" => o.play = true,
            "--curves" => o.curves = true,
            "--data" => data = value()?.into(),
            "--screenshot" => o.screenshot = Some(value()?.into()),
            "--exit-after" => {
                let seconds: f32 = value()?.parse().map_err(|_| "--exit-after needs seconds".to_string())?;
                o.exit_after = Some(Duration::try_from_secs_f32(seconds).map_err(|e| e.to_string())?);
            }
            _ if a.starts_with("--") => return Err(format!("unknown option {a}")),
            _ => o.open = Some(a.clone().into()),
        }
    }
    Ok((o, data))
}
