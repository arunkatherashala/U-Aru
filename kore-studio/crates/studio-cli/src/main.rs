//! Command-line studio: everything here also works without a window.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use studio_cli::{avi::AviWriter, bench};
use studio_core::{animation, view::View, Project, Transform};
use studio_import::killer::KillerScene;
use studio_killer::film;
use studio_project::{create, project_dir, ContainerStore, ProjectStore};
use studio_render::{sha256_hex, AdapterChoice, Image, Offscreen, Overlay, RenderError};

const HELP: &str = "\
kore-studio-cli: KORE Studio without a window

  new <project-dir> [--name NAME]        make a project from starter.killer
      [--from FILE.killer [--at SEC]]    or from a Killer movie or scene
  info <project-dir>                     show what is inside
  import <project-dir> <file> [--at SEC] add an .obj, .gltf, .glb or .killer file
  script <project-dir> [out.killer]      write the project as a Killer script
  movie <project-dir | script.killer>    render the film, all shots in order
  render <project-dir> --out DIR         render one moment to PNG files
  play <script.killer> --out DIR         the same as movie
  world <project-dir | script.killer>    show terrain and props, run the physics again
                                         (a project keeps the new keys); --hash for digests
  avi <png-dir> <out.avi> [--fps N]      join PNG files into a video
  bench [battle.killer]                  measure the targets in docs/M1_P1_P2.md and M1_P3.md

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
    const VALUES: [&'static str; 9] =
        ["--name", "--at", "--out", "--size", "--frames", "--fps", "--from", "--orbit", "--avi"];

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
                Some(script) => {
                    let mut p = Project::new(&name);
                    let k = KillerScene::open(Path::new(script))?;
                    let import = match a.number("--at")? {
                        Some(t) => k.import(&p, t)?,
                        None => k.import_movie(&p)?,
                    };
                    import.command.apply(&mut p)?;
                    say!("{}", import.report);
                    p
                }
            };
            create(&store, &dir, &p)?;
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
        }
        "import" => {
            let (dir, mut p) = open()?;
            let file = a.path(1, "file")?;
            let import = match a.number::<f32>("--at")? {
                Some(t) => KillerScene::open(&file)?.import(&p, t)?,
                None => studio_import::import_file(&p, &file)?,
            };
            import.command.apply(&mut p)?;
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
            let p = if source.extension().is_some_and(|e| e.eq_ignore_ascii_case("killer")) {
                from_script(&source)?
            } else {
                open()?.1
            };
            if a.text("--out").is_none() && a.text("--avi").is_none() && !a.has("--hash") {
                return Err("movie: give --avi FILE, --out DIR or --hash".into());
            }
            let fps = a.number("--fps")?.unwrap_or(p.settings().fps).max(1);
            let from: f32 = a.number("--from")?.unwrap_or(0.0);
            let whole = ((animation::film_seconds(&p) - from) * fps as f32).round().max(1.0) as u32;
            let mut out = Output::new(&a, &p, fps)?;
            for i in 0..a.number("--frames")?.unwrap_or(whole) {
                let frame = film::frame_at(&p, from + i as f32 / fps as f32);
                let image = out.renderer.render_frame(&frame, out.size)?;
                out.frame(&image)?;
            }
            out.finish()?;
        }
        "world" => {
            let source = a.path(0, "project-dir or script.killer")?;
            let is_script = source.extension().is_some_and(|e| e.eq_ignore_ascii_case("killer"));
            let (dir, mut p) = if is_script { (source.clone(), from_script(&source)?) } else { open()? };
            say!("{}", studio_cli::world::run(&mut p, a.has("--hash"))?.trim_end());
            if !is_script && !p.world().simulations.is_empty() {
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
            let mut w = AviWriter::create(&out, (first.width, first.height), fps, 92)?;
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
        "help" | "--help" | "-h" => say!("{HELP}"),
        other => return Err(format!("unknown command {other:?}; run without arguments for help").into()),
    }
    Ok(())
}

/// The film a script describes.
fn from_script(source: &Path) -> Result<Project, Error> {
    let mut p = Project::new("play");
    KillerScene::open(source)?.import_movie(&p)?.command.apply(&mut p)?;
    Ok(p)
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
        let size = match a.text("--size") {
            None => (p.settings().width, p.settings().height),
            Some(s) => s
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                .filter(|(w, h)| *w > 0 && *h > 0)
                .ok_or_else(|| format!("--size: expected WxH, got {s:?}"))?,
        };
        let choice = if a.has("--software") { AdapterChoice::Software } else { AdapterChoice::HighPerformance };
        if let Some(d) = &dir {
            std::fs::create_dir_all(d)?;
        }
        let renderer = Offscreen::new(choice)?;
        say!("adapter: {}", renderer.gpu.description);
        let video = a.text("--avi").map(|f| AviWriter::create(Path::new(f), size, fps, 92)).transpose()?;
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
