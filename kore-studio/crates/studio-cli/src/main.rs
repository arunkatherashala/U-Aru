//! Command-line studio: everything here also works without a window.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use studio_cli::export::{export, Format, Settings, Sound};
use studio_cli::{bench, bench_light};
use studio_core::{animation, animation::Frame, view::View, Command, Project, Transform};
use studio_import::killer::KillerScene;
use studio_killer::film;
use studio_media::avi::AviWriter;
use studio_project::{create, project_dir, ContainerStore, ProjectStore};
use studio_render::{sha256_hex, AdapterChoice, Image, Offscreen, Overlay, RenderError};

const HELP: &str = "\
kore-studio-cli: K-Studios without a window

  new <project-dir> [--name NAME]        make a project from starter.killer
      [--from FILE.killer [--at SEC]]    or from a Killer movie or scene
  info <project-dir>                     show what is inside
  import <project-dir> <file> [--at SEC] add an .obj, .gltf, .glb or .killer file
  script <project-dir> [out.killer]      write the project as a Killer script
  export <project-dir | script.killer> <out.mp4 | out.avi | out.wav>
                                         the film with its sound in one file
  movie <project-dir | script.killer>    render the film, all shots in order, silent
  render <project-dir> --out DIR         render one moment to PNG files
  play <script.killer> --out DIR         the same as movie
  posters <project-dir | script.killer> --out DIR
                                         every shot with a picture line as a PNG file
  picture <project-dir | script.killer> <out.png> [--at SEC]
                                         one moment of the film as a PNG file
  world <project-dir | script.killer>    show terrain and props, run the physics again
                                         (a project keeps the new keys); --hash for digests
  avi <png-dir> <out.avi> [--fps N]      join PNG files into a video
  bench [battle.killer]                  measure the targets in docs/M1_P1_P2.md and M1_P3.md
  bench-light                            measure lamps and particles (docs/P5_light.md)

  new and import bring a movie with its shots and keys; with --at only the
  pose at that moment.

Options of movie, render and play (movie: give --avi, --out or both):
  --size WxH      picture size (default: from the project)
  --frames N      number of frames (render: 1, movie: all)
  --fps N         frames per second (default: from the project)
  --from SEC      movie: start time
  --at SEC        render: moment of the film
  --orbit DEG     render: turn the camera around the scene over all frames
  --avi FILE      also write a Motion-JPEG video
  --hash          print the SHA-256 of every PNG file, or without --out of the pixels
  --software      use the software rasteriser

Options of export, besides --size, --frames, --fps, --from and --software:
  --format F      mp4 (H.264 + AAC), avi (Motion-JPEG + PCM) or wav (only sound);
                  default: from the name of the file
  --audio FILE    this sound file instead of the sound of the film; none: silent
  --quality N     pictures, 1 to 100 (default: 92)
  --rate HZ       samples per second, 44100 or 48000 (default: 48000)
  --hash          print the SHA-256 of the sound (16-bit PCM) and of the file
";

/// Prints a line. A closed pipe (`... | head -1`) is not an error.
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

type Error = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Splits `--name value` options and flags from plain arguments.
struct Args {
    plain: Vec<String>,
    options: Vec<(String, Option<String>)>,
}

impl Args {
    const FLAGS: [&'static str; 2] = ["--hash", "--software"];
    const VALUES: [&'static str; 13] = [
        "--name",
        "--at",
        "--out",
        "--size",
        "--frames",
        "--fps",
        "--from",
        "--orbit",
        "--avi",
        "--format",
        "--audio",
        "--quality",
        "--rate",
    ];

    fn parse(args: &[String]) -> Result<Args, Error> {
        let mut out = Args { plain: Vec::new(), options: Vec::new() };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if Self::FLAGS.contains(&a.as_str()) {
                out.options.push((a.clone(), None));
            } else if Self::VALUES.contains(&a.as_str()) {
                let v = it.next().ok_or_else(|| format!("{a} needs a value"))?;
                out.options.push((a.clone(), Some(v.clone())));
            } else if a.starts_with("--") {
                return Err(format!("unknown option {a}; run without arguments for help").into());
            } else {
                out.plain.push(a.clone());
            }
        }
        Ok(out)
    }
    fn has(&self, name: &str) -> bool {
        self.options.iter().any(|(n, _)| n == name)
    }
    fn text(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|(n, _)| n == name)?.1.as_deref()
    }
    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>, Error> {
        self.text(name).map(|v| v.parse().map_err(|_| format!("{name}: bad number {v:?}").into())).transpose()
    }
    fn path(&self, i: usize, what: &str) -> Result<PathBuf, Error> {
        self.plain.get(i).map(PathBuf::from).ok_or_else(|| format!("missing argument: {what}").into())
    }
}

fn run(args: &[String]) -> Result<(), Error> {
    let Some(command) = args.first() else {
        say!("{HELP}");
        return Ok(());
    };
    let a = Args::parse(&args[1..])?;
    let store = ContainerStore;
    let open = || -> Result<(PathBuf, Project), Error> {
        let dir = project_dir(&a.path(0, "project-dir")?);
        let p = store.load(&dir)?;
        Ok((dir, p))
    };
    match command.as_str() {
        "new" => {
            let dir = a.path(0, "project-dir")?;
            let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
            let name = a.text("--name").map(str::to_string).or(folder).unwrap_or_else(|| "Untitled".into());
            let p = match a.text("--from") {
                None => studio_killer::starter_project(&name)?,
                Some(script) if a.text("--at").is_none() => {
                    let (mut p, report) = open_script(Path::new(script))?;
                    Command::SetProjectName(name).apply(&mut p)?;
                    say!("{report}");
                    p
                }
                Some(script) => {
                    let mut p = Project::new(&name);
                    let k = KillerScene::open(Path::new(script))?;
                    let import = k.import(&p, a.number("--at")?.unwrap_or(0.0))?;
                    import.command.apply(&mut p)?;
                    say!("{}", import.report);
                    p
                }
            };
            let sounds = a.text("--from").map(|f| sounds_to_copy(&p, Path::new(f), &dir)).transpose()?;
            create(&store, &dir, &p)?;
            copy_sounds(sounds.unwrap_or_default())?;
            say!("made {}", ContainerStore::project_file(&dir).display());
        }
        "info" => {
            let (_, p) = open()?;
            let s = p.settings();
            say!("{:?}: {}x{} at {} fps, {} frames", p.name(), s.width, s.height, s.fps, s.frames);
            say!(
                "{} nodes, {} meshes, {} materials, {} visible triangles",
                p.scene().len(),
                p.meshes().len(),
                p.materials().len(),
                p.visible_triangles()
            );
            let t = p.timeline();
            let tracks: usize = t.clips.values().map(|c| c.tracks.len()).sum();
            let keys: usize = t.clips.values().flat_map(|c| c.tracks.values()).map(Vec::len).sum();
            let (shots, seconds) = (t.cuts.len(), animation::film_seconds(&p));
            say!("film: {shots} shots, {seconds:.2} s; {} clips, {tracks} tracks, {keys} keys", t.clips.len());
            let (tracks, clips) = (t.audio.tracks.len(), t.audio.clips().count());
            say!("sound: {tracks} audio tracks, {clips} pieces, {} files", t.audio.files().len());
        }
        "import" => {
            let (dir, mut p) = open()?;
            let file = a.path(1, "file")?;
            let import = match a.number::<f32>("--at")? {
                Some(t) => KillerScene::open(&file)?.import(&p, t)?,
                None => studio_import::import_file(&p, &file)?,
            };
            import.command.apply(&mut p)?;
            copy_sounds(sounds_to_copy(&p, &file, &dir)?)?;
            store.save(&dir, &p)?;
            say!("{}", import.report);
        }
        "script" => {
            let (_, p) = open()?;
            let text = studio_killer::to_killer(&p);
            match a.plain.get(1) {
                Some(out) => std::fs::write(out, text)?,
                None => say!("{text}"),
            }
        }
        "render" => {
            let (_, p) = open()?;
            let p = film::frame_at(&p, a.number("--at")?.unwrap_or(0.0)).first;
            let frames = a.number("--frames")?.unwrap_or(1u32);
            let turn: f32 = a.number("--orbit")?.unwrap_or(0.0);
            let fps = a.number("--fps")?.unwrap_or(p.settings().fps);
            a.text("--out").ok_or("--out DIR is missing")?;
            let mut out = Output::new(&a, &p, fps)?;
            for i in 0..frames {
                let view = turned_view(&p, turn * i as f32 / frames as f32, out.size)?;
                let image = out.renderer.render(&p, &view, out.size, &Overlay::default())?;
                out.frame(&image)?;
            }
            out.finish()?;
        }
        "movie" | "play" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let p = if is_script(&source) { open_script(&source)?.0 } else { open()?.1 };
            if a.text("--out").is_none() && a.text("--avi").is_none() && !a.has("--hash") {
                return Err("movie: give --avi FILE, --out DIR or --hash".into());
            }
            let fps = a.number("--fps")?.unwrap_or(p.settings().fps).max(1);
            let from: f32 = a.number("--from")?.unwrap_or(0.0);
            let whole = ((animation::film_seconds(&p) - from) * fps as f32).round().max(1.0) as u32;
            let mut out = Output::new(&a, &p, fps)?;
            for i in 0..a.number("--frames")?.unwrap_or(whole) {
                let frame = film::frames_at(&p, from + i as f32 / fps as f32);
                let image = out.renderer.render_frames(&frame, out.size)?;
                out.frame(&image)?;
            }
            out.finish()?;
        }
        "posters" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let p = if is_script(&source) { open_script(&source)?.0 } else { open()?.1 };
            let dir = PathBuf::from(a.text("--out").ok_or("--out DIR is missing")?);
            let all = film::stills(&p);
            if all.is_empty() {
                return Err("the film has no posters: write 'picture' into a shot".into());
            }
            std::fs::create_dir_all(&dir)?;
            let mut renderer = Offscreen::new(adapter(&a))?;
            say!("adapter: {}", renderer.gpu.description);
            for (shot, file) in all {
                let (frame, size) = film::still(&p, &shot).ok_or("the shot is gone")?;
                let size = if a.text("--size").is_some() { picture_size(&a, &p)? } else { size };
                save_picture(&a, &mut renderer, &frame, size, &dir.join(file))?;
            }
        }
        "picture" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let to = a.path(1, "out.png")?;
            let p = if is_script(&source) { open_script(&source)?.0 } else { open()?.1 };
            let frame = film::frames_at(&p, a.number("--at")?.unwrap_or(0.0));
            let mut renderer = Offscreen::new(adapter(&a))?;
            save_picture(&a, &mut renderer, &frame, picture_size(&a, &p)?, &to)?;
        }
        "export" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let to = a.path(1, "out.mp4, out.avi or out.wav")?;
            let ending = to.extension().and_then(|e| e.to_str()).unwrap_or("");
            let name = a.text("--format").unwrap_or(ending);
            let format = Format::named(name).ok_or_else(|| format!("format {name:?} is not mp4, avi or wav"))?;
            let (p, folder) = if is_script(&source) {
                (open_script(&source)?.0, source.parent().unwrap_or(Path::new("")).to_path_buf())
            } else {
                let (dir, p) = open()?;
                (p, dir)
            };
            let sound = match a.text("--audio") {
                None => Sound::Film(folder),
                Some("none") => Sound::None,
                Some(file) => Sound::File(file.into()),
            };
            let fps = a.number("--fps")?.unwrap_or(p.settings().fps);
            let from: f64 = a.number("--from")?.unwrap_or(0.0);
            let quality = a.number("--quality")?.unwrap_or(studio_media::QUALITY);
            let rate = a.number("--rate")?.unwrap_or(48_000);
            if !(1..=100).contains(&quality) {
                return Err("--quality must be 1 to 100".into());
            }
            if !studio_audio::RATES.contains(&rate) {
                return Err("--rate must be 44100 or 48000".into());
            }
            let settings = Settings {
                format,
                sound,
                size: picture_size(&a, &p)?,
                fps,
                first: (from.max(0.0) * f64::from(fps)).round() as u64,
                frames: a.number("--frames")?,
                quality,
                rate,
            };
            let done = export(&p, &to, &settings, || {
                let renderer = Offscreen::new(adapter(&a))?;
                say!("adapter: {}", renderer.gpu.description);
                Ok(renderer)
            })?;
            if let Some(m) = &done.sound {
                if m.clipped > 0 {
                    let db = 20.0 * m.peak.log10();
                    say!("warning: the sound is {db:.1} dB too loud in {} samples; lower 'master' in mix", m.clipped);
                }
                if a.has("--hash") {
                    let pcm: Vec<u8> =
                        studio_audio::to_i16(&m.samples).iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                    say!("{}  sound", sha256_hex(&pcm));
                }
            }
            if a.has("--hash") {
                say!("{}  file", sha256_hex(&std::fs::read(&to)?));
            }
            let seconds = done.frames as f64 / f64::from(fps);
            say!(
                "{}: {} frames, {seconds:.2} s, {}, {:.2} MB",
                to.display(),
                done.frames,
                if done.sound.is_some() { "with sound" } else { "silent" },
                done.bytes as f64 / 1e6
            );
            let per = |d: std::time::Duration| d.as_secs_f64() / seconds;
            say!(
                "per second of film: mix {:.4} s, render {:.3} s, encode {:.3} s",
                per(done.mix),
                per(done.render),
                per(done.encode)
            );
        }
        "world" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let script = is_script(&source);
            let (dir, mut p) = if script { (source.clone(), open_script(&source)?.0) } else { open()? };
            say!("{}", studio_cli::world::run(&mut p, a.has("--hash"))?.trim_end());
            if !script && !p.world().simulations.is_empty() {
                store.save(&dir, &p)?;
                say!("saved");
            }
        }
        "avi" => {
            let (dir, out) = (a.path(0, "png-dir")?, a.path(1, "out.avi")?);
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
                .collect();
            files.sort();
            let first = Image::load_png(files.first().ok_or("the folder holds no PNG files")?)?;
            let fps = a.number("--fps")?.unwrap_or(30);
            let mut w = AviWriter::create(&out, (first.width, first.height), fps, 92, None)?;
            for f in &files {
                w.push(&Image::load_png(f)?)?;
            }
            w.finish()?;
            say!("{}: {} frames at {fps} fps", out.display(), files.len());
        }
        "bench" => {
            let battle = a.plain.first().map_or("examples/fruit_wars_battle10s.killer", String::as_str);
            let scratch = std::env::temp_dir().join(format!("kore-studio-bench-{}", std::process::id()));
            let result = bench::run(Path::new(battle), &scratch);
            let _ = std::fs::remove_dir_all(&scratch);
            result?;
        }
        "bench-light" => bench_light::run()?,
        "help" | "--help" | "-h" => say!("{HELP}"),
        other => return Err(format!("unknown command {other:?}; run without arguments for help").into()),
    }
    Ok(())
}

fn is_script(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("killer"))
}

/// A script as a project: a movie of `studio.play` lines is converted, a stage
/// with its own shots or sound is taken as it is.
fn open_script(path: &Path) -> Result<(Project, String), Error> {
    let k = KillerScene::open(path)?;
    let stage = &k.plan.stage;
    if k.plan.segments.is_empty() && !stage.timeline.is_empty() {
        let mut p = studio_killer::build(stage, Default::default()).map_err(|e| format!("{}: {e}", path.display()))?;
        // Simulations the script asks for have no keys yet: run them once, as `new --from` does.
        for baked in studio_world::bake_missing(&p)? {
            baked.command().apply(&mut p)?;
        }
        let report = format!("{} nodes, {} shots", p.scene().len(), p.timeline().cuts.len());
        return Ok((p, report));
    }
    let mut p = Project::new("play");
    let import = k.import_movie(&p)?;
    for what in &import.report.skipped {
        eprintln!("not shown: {what}");
    }
    import.command.apply(&mut p)?;
    Ok((p, import.report.to_string()))
}

/// Sound files that a script names and the project folder does not have yet.
fn sounds_to_copy(p: &Project, script: &Path, dir: &Path) -> Result<Vec<(PathBuf, PathBuf)>, Error> {
    let mut out = Vec::new();
    for name in p.timeline().audio.files() {
        let (from, to) = (script.parent().unwrap_or(Path::new("")).join(name), dir.join(name));
        if to.exists() {
            continue;
        }
        if !from.is_file() {
            return Err(format!("sound file {} is missing", from.display()).into());
        }
        out.push((from, to));
    }
    Ok(out)
}

fn copy_sounds(files: Vec<(PathBuf, PathBuf)>) -> Result<(), Error> {
    for (from, to) in files {
        std::fs::create_dir_all(to.parent().ok_or("bad sound path")?)?;
        std::fs::copy(from, to)?;
    }
    Ok(())
}

fn save_picture(a: &Args, r: &mut Offscreen, frame: &[Frame], size: (u32, u32), to: &Path) -> Result<(), Error> {
    let png = r.render_frames(frame, size)?.to_png()?;
    std::fs::write(to, &png).map_err(|e| format!("{}: {e}", to.display()))?;
    if a.has("--hash") {
        say!("{}  {}", sha256_hex(&png), to.display());
    } else {
        say!("{}: {} x {}", to.display(), size.0, size.1);
    }
    Ok(())
}

fn picture_size(a: &Args, p: &Project) -> Result<(u32, u32), Error> {
    match a.text("--size") {
        None => Ok((p.settings().width, p.settings().height)),
        Some(s) => s
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .filter(|(w, h)| *w > 0 && *h > 0)
            .ok_or_else(|| format!("--size: expected WxH, got {s:?}").into()),
    }
}

fn adapter(a: &Args) -> AdapterChoice {
    if a.has("--software") {
        AdapterChoice::Software
    } else {
        AdapterChoice::HighPerformance
    }
}

/// The project camera, turned around the vertical axis through the scene centre.
fn turned_view(p: &Project, degrees: f32, size: (u32, u32)) -> Result<View, Error> {
    let (id, camera) = p.render_camera().ok_or(RenderError::NoCamera)?;
    let center = p.bounds(&[]);
    let center = if center.is_empty() { Default::default() } else { center.center() };
    let mut turn = Transform::default();
    turn.set_euler_degrees(studio_core::glam::Vec3::Y * degrees);
    let around = Transform::at(center).matrix() * turn.matrix() * Transform::at(-center).matrix();
    Ok(View::new(around * p.scene().world(id), camera, size.0 as f32 / size.1 as f32))
}

/// Numbered PNG files, a video, or both.
struct Output {
    dir: Option<PathBuf>,
    size: (u32, u32),
    renderer: Offscreen,
    video: Option<AviWriter<std::io::BufWriter<std::fs::File>>>,
    hash: bool,
    count: usize,
    start: Instant,
}

impl Output {
    fn new(a: &Args, p: &Project, fps: u32) -> Result<Output, Error> {
        let dir = a.text("--out").map(PathBuf::from);
        let size = picture_size(a, p)?;
        if let Some(d) = &dir {
            std::fs::create_dir_all(d)?;
        }
        let renderer = Offscreen::new(adapter(a))?;
        say!("adapter: {}", renderer.gpu.description);
        let video = a.text("--avi").map(|f| AviWriter::create(Path::new(f), size, fps, 92, None)).transpose()?;
        Ok(Output { dir, size, renderer, video, hash: a.has("--hash"), count: 0, start: Instant::now() })
    }

    fn frame(&mut self, image: &Image) -> Result<(), Error> {
        let name = format!("frame_{:05}.png", self.count);
        let png = self.dir.as_ref().map(|_| image.to_png()).transpose()?;
        if self.hash {
            say!("{}  {name}", sha256_hex(png.as_deref().unwrap_or(&image.rgb)));
        }
        if let (Some(dir), Some(png)) = (&self.dir, png) {
            std::fs::write(dir.join(name), png)?;
        }
        if let Some(v) = &mut self.video {
            v.push(image)?;
        }
        self.count += 1;
        Ok(())
    }

    fn finish(self) -> Result<(), Error> {
        if let Some(v) = self.video {
            v.finish()?;
        }
        let s = self.start.elapsed().as_secs_f64();
        say!("{} frames in {s:.1} s ({:.3} s per frame)", self.count, s / self.count.max(1) as f64);
        Ok(())
    }
}
