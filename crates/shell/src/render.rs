//! Draws any view into a file, without touching the screen: `styled --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use styled_compose::parts::Busy;
use styled_compose::{Bitmap, Gfx, Painter};
use styled_core::agents::{Agent, Phase};
use styled_core::color::{rgb, Color, Palette};
use styled_core::config::{Agents, Config, Island};
use styled_core::date::Date;
use styled_core::edit::TextBox;
use styled_core::feeds::{Sky, Town, Weather};
use styled_core::i18n::tr;
use styled_core::ics::Event;
use styled_core::release::{Note, Release, Version};
use styled_core::removal::{Entry, Remove};
use styled_core::stash::{Picture, Sort, StashKind};
use styled_core::store::{OwnEvent, Todo};
use styled_core::tasks::Task;
use crate::accounts::Access;
use styled_core::usage::{Plan, Window};
use styled_core::{rect, Rect};
use styled_platform as os;
use styled_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// How far a list has been scrolled: `scroll=300`.
static SCROLL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `what out.png [light] [pl] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [style=mica] [corners=0] [waiting]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        // Our own wallpapers, one file each: `--render wallpapers <folder> [width] [height]`.
        if args.first().is_some_and(|a| a == "wallpapers") {
            let size = |n: usize, usual: u32| args.get(n).and_then(|a| a.parse().ok()).unwrap_or(usual);
            let (w, h) = (size(2, 1920), size(3, 1080));
            for s in &styled_core::scene::ALL {
                let since = std::time::Instant::now();
                let bgra = s.still(w, h);
                println!("{} {} ms", s.name, since.elapsed().as_millis());
                styled_platform::image::save_png(&std::path::Path::new(args.get(1).map_or(".", |a| a)).join(format!("{}.png", s.name)), &styled_platform::image::Pixels { w, h, bgra })?;
            }
            return Ok(());
        }
        // One made for sound during a made-up song: `--render song <folder> <name> [width] [height] [pictures]`, 30 a second.
        if args.first().is_some_and(|a| a == "song") {
            use styled_core::beat::{song, Beat, RATE};
            let size = |n: usize, usual: u32| args.get(n).and_then(|a| a.parse().ok()).unwrap_or(usual);
            let (w, h, n) = (size(3, 960), size(4, 540), size(5, 60));
            let Some(s) = args.get(2).and_then(|a| styled_core::scene::find(a)) else { return Ok(()) };
            let (mut b, step) = (Beat::default(), RATE as usize / 30);
            // It begins when it has heard a little.
            for i in 0..n as usize + 60 {
                b.hear(&(i * step..(i + 1) * step).map(song).collect::<Vec<_>>());
                if i >= 60 {
                    let bgra = s.at(w, h, i as f32 / 30.0 / styled_core::scene::LOOP, &b.now);
                    styled_platform::image::save_png(&std::path::Path::new(&args[1]).join(format!("{}-{:04}.png", s.name, i - 60)), &styled_platform::image::Pixels { w, h, bgra })?;
                }
            }
            return Ok(());
        }
        // Every cursor in every style, dark and light, on something light, dark and colourful; or one while it moves.
        if args.first().is_some_and(|a| a == "cursors") {
            use styled_core::color::{rgb, Finish};
            use styled_core::cursors::{draw, Look, Role};
            let side: u32 = args.iter().find_map(|a| a.strip_prefix("size=")?.parse().ok()).unwrap_or(48);
            let moving = args.iter().any(|a| a == "moving");
            let look = |finish: Finish, dark| Look { finish, dark, accent: finish.own().unwrap_or(rgb(0x7aa2f7)), tail: args.iter().any(|a| a == "tail"), border: !args.iter().any(|a| a == "bare"), clear: !args.iter().any(|a| a == "solid") };
            let rows: Vec<(Look, Option<f32>)> = if moving {
                (0..12).map(|i| (look([Finish::Smooth, Finish::Mica, Finish::Contrast][i / 4], i % 2 == 0), Some((i % 4) as f32 / 8.0 + 0.06))).collect()
            } else {
                [true, false].iter().flat_map(|d| Finish::ALL.map(|f| (look(f, *d), None))).collect()
            };
            let (w, h) = (side * Role::ALL.len() as u32, side * rows.len() as u32);
            let mut bgra = vec![255u8; (w * h * 4) as usize];
            for (y, (l, t)) in rows.iter().enumerate() {
                for (x, r) in Role::ALL.iter().enumerate() {
                    for (i, p) in draw(*r, l, side, *t).chunks_exact(4).enumerate() {
                        let (px, py) = (x as u32 * side + i as u32 % side, y as u32 * side + i as u32 / side);
                        let under = match if args.iter().any(|a| a == "plain") { 1 - (y >= Finish::ALL.len()) as u32 } else { px * 3 / w } {
                            0 => [248, 244, 243],
                            1 => [29, 22, 20],
                            _ => if (px + py) % 14 < 5 { [250, 170, 220] } else { [(px % 256) as u8, 90, 230] },
                        };
                        let at = ((py * w + px) * 4) as usize;
                        for c in 0..3 {
                            bgra[at + c] = (p[c] as u32 + under[c] as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
                        }
                    }
                }
            }
            let to = args.get(1).map_or("cursors.png", |a| a);
            styled_platform::image::save_png(std::path::Path::new(to), &styled_platform::image::Pixels { w, h, bgra })?;
            return Ok(());
        }
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        styled_core::i18n::set_polish(has("pl"));
        // Texts of a language that is not built in, from a file.
        if let Some(f) = val("texts") {
            styled_core::i18n::set_other(Some(("other", &styled_core::store::load(std::path::Path::new(f)))));
        }
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        st.cfg.top.on = has("top") || has("topall");
        if has("topall") {
            st.cfg.top.items = styled_core::config::Piece::ALL.to_vec();
        }
        if has("marks") {
            use styled_core::config::{FullMark, MarkStyle, Sign};
            let m = &mut st.cfg.bar.marks;
            m.style = MarkStyle::Frame;
            let set = |k: &str, s: &mut Sign| {
                if let Some(v) = val(k) {
                    *s = match v {
                        "dot" => Sign::Dot,
                        "square" => Sign::Square,
                        "diamond" => Sign::Diamond,
                        "plus" => Sign::Plus,
                        "number" => Sign::Number,
                        _ => Sign::Nothing,
                    };
                }
            };
            set("several", &mut m.several);
            set("news", &mut m.news);
            set("pinned", &mut m.pinned);
            set("front", &mut m.front);
            m.bend = match val("bend") {
                Some("slant") => styled_core::around::Bend::Slant,
                Some("square") => styled_core::around::Bend::Square,
                _ => m.bend,
            };
            (m.joined, m.faint, m.bold) = (!has("split"), has("faint"), has("bold"));
            if has("down") {
                st.wins.iter_mut().filter(|w| w.hwnd == 1 || w.hwnd / 10 == 4).for_each(|w| w.minimized = true);
            }
            if has("frame") {
                m.full = FullMark::Frame;
            }
        }
        if let Some(f) = val("fps").and_then(|f| f.parse::<f32>().ok()) {
            st.cfg.top.frames = true;
            st.fps = (0..24).map(|i| f * (0.82 + 0.18 * (i as f32 * 1.3).sin() * (i as f32 * 0.5).cos())).chain([f]).collect();
            st.cfg.top.fps = match val("look") {
                Some("colour") => styled_core::config::FpsLook::Colour,
                Some("curve") => styled_core::config::FpsLook::Curve,
                _ => styled_core::config::FpsLook::Plain,
            };
        }
        if has("both") {
            for p in st.cfg.top.items.clone() {
                st.cfg.put_on_bar(p, true);
            }
        }
        if val("topheight").is_some() {
            st.cfg.top.height = val("topheight").and_then(|h| h.parse().ok()).unwrap_or(32.0);
        }
        st.cfg.top.gap = val("topgap").and_then(|g| g.parse().ok());
        if has("half") {
            st.cfg.top.width = 0.5;
        }
        if let Some(c) = val("icon") {
            st.cfg.look.icon = c.into();
        }
        // Read as the settings file would be.
        let look = format!("[look]\nfinish = \"{}\"\ncorners = {}", val("style").unwrap_or("smooth"), val("corners").unwrap_or("28"));
        let look = Config::parse(&look).look;
        (st.cfg.look.finish, st.cfg.look.corners) = (look.finish, look.corners);
        if let Some(t) = val("tint").and_then(|t| t.parse().ok()) {
            st.pal = Palette::new(!has("light"), st.accent, t);
        }
        if let (None, Some(own)) = (val("accent"), look.finish.own()) {
            st.pal = Palette::new(!has("light"), own, val("tint").and_then(|t| t.parse().ok()).unwrap_or(st.cfg.look.tint));
        }
        st.pal = st.pal.finish(look.finish);
        // The look of somebody else, from a file with their code.
        if let Some(s) = val("code").and_then(|f| styled_core::share::read(&std::fs::read_to_string(f).ok()?).ok()) {
            s.put(&mut st.cfg);
            let l = &st.cfg.look;
            st.pal = Palette::new(l.theme != styled_core::config::Theme::Light, l.accent_in(l.finish, None, st.accent), l.tint).finish(l.finish);
            st.look_before = true;
        }
        st.cfg.cursor.on = has("cursor");
        st.cfg.cursor.clear = !has("solid");
        if let Some(f) = val("cursor") {
            st.cfg.cursor.finish = Config::parse(&format!("[cursor]\nfinish = \"{f}\"")).cursor.finish;
        }
        // Connected to Claude, but nobody has signed in.
        if has("waiting") {
            st.accounts = vec![styled_core::usage::waiting()];
            st.cfg.ai.claude = true;
            st.found.claude = crate::accounts::Access::SignedOut;
        }
        SCROLL.store(val("scroll").and_then(|s| s.parse().ok()).unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
        let name = args.first().map_or("bar", |s| s.as_str());
        if has("more") {
            use styled_core::config::{Extent, Gadget};
            st.cfg.widgets.add(Gadget::World, Extent::Medium);
            st.cfg.widgets.add(Gadget::Photo, Extent::Medium);
        }
        // Some of the apps in folders, one of which something is just being put into.
        if has("folders") || name == "folder" {
            let id = |i: usize| st.apps[i].id.clone();
            let folders = vec![
                styled_core::folders::Folder { id: 1, name: "Work".into(), apps: vec![id(0), id(1), id(2), id(3), id(5)] },
                styled_core::folders::Folder { id: 2, name: String::new(), apps: vec![id(4), id(7)] },
            ];
            (st.cfg.bar.folders, st.into) = (folders, Some("folder:2".into()));
            st.drafts.insert(Field::Folder(1), TextBox::new("Work"));
        }
        // `look-code out.txt [style=ruby] [picture=photo.jpg]`: the look as others get it, and the picture back out of it.
        if name == "look-code" {
            let p = val("picture").and_then(crate::looks::packed);
            let code = styled_core::share::write(&st.cfg, None, p.as_deref());
            let back = styled_core::share::read(&code).ok().and_then(|s| crate::looks::unpacked(&s.picture?));
            let _ = std::fs::write(args.get(1).map_or("look.txt", |a| a), code);
            println!("{}", back.unwrap_or_default());
            return Ok(());
        }
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| styled_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = styled_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
            st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), None));
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        // What is looked for in the settings.
        if let Some(t) = val("find") {
            st.drafts.insert(Field::Setting, TextBox::new(t));
        }
        if let Some(t) = val("tongue") {
            st.drafts.insert(Field::Tongue, TextBox::new(t));
        }
        // What is looked for in Start, with the settings of this Windows.
        if let Some(t) = val("ask") {
            st.options = os::options::all();
            st.drafts.insert(Field::Search, TextBox::new(t));
            st.results = crate::search::results(&st, t);
            st.sift(name.ends_with("part").then_some(Part::Settings));
        }
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    if name == "settings-windows" {
        use styled_core::zones::{Member, Set, LAYOUTS};
        let ids: Vec<String> = st.apps.iter().take(3).map(|a| a.id.clone()).collect();
        let windows = ids.into_iter().zip(LAYOUTS[3]).map(|(app, part)| Member { app, part: *part, ..Default::default() }).collect();
        st.cfg.windows.sets = vec![Set { name: "Work".into(), windows }];
    }
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "home" => What::Home,
        "month" => {
            st.month = true;
            What::Home
        }
        "notes" => {
            What::Widget(Island::Notifications)
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "spot" | "spot-part" => {
            st.field = Some(Field::Search);
            What::Spot
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-emoji" | "clips-pictures" | "clips-search" | "clips-empty" | "clips-symbols" | "clips-kaomoji" | "clips-key" | "clips-gifs" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if let Some(s) = [("emoji", Sort::Emoji), ("symbols", Sort::Symbols), ("kaomoji", Sort::Kaomoji), ("key", Sort::Gifs), ("gifs", Sort::Gifs)].iter().find(|s| name.ends_with(s.0)) {
                st.sort = s.1;
                st.emoji = s.1.set().map(|s| styled_core::emoji::find(s, "", &["🥰".into(), "😂".into()])).unwrap_or_default();
                if name.ends_with("emoji") {
                    let all = styled_core::emoji::faces();
                    let _ = styled_compose::faces::draw(&all, 72, |from, v| {
                        st.faces.extend(all[from..].iter().zip(v).map(|(t, p)| (*t, Bitmap::new(72, 72, p))));
                        from < 128
                    });
                }
                if name.ends_with("gifs") {
                    st.cfg.feeds.giphy = "x".into();
                    let one = |n: usize| styled_core::feeds::Gif { id: n.to_string(), title: "Happy Cat".into(), shape: [1.0, 1.4, 0.6, 0.75, 1.8, 1.0, 0.56][n % 7], still: String::new(), file: String::new(), page: String::new() };
                    st.gifs = (0..14).map(one).collect();
                }
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "run" | "run-list" | "run-failed" => {
            st.run.list = ["notepad", "cmd", "shell:startup", r"C:\Program Files", "msconfig", "regedit", "calc"].map(String::from).to_vec();
            (st.run.open, st.run.at) = (name == "run-list", (name == "run-list").then_some(1));
            st.drafts.insert(Field::Run, TextBox::new(if name == "run-failed" { "notpad" } else { "notepad" }));
            st.field = Some(Field::Run);
            if name == "run-failed" {
                st.run.failed = tr("Windows cannot find “{}”. Is it written correctly?").replace("{}", "notpad");
            }
            What::Run
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "zones" => {
            st.zone = Some(Zone { monitor: 0, at: Some((3, 1)), to: None });
            What::Zones
        }
        "files" | "files-list" | "files-look" | "files-home" | "files-find" => {
            use crate::views::files::Files;
            use styled_platform::folder::Item;
            let (web, now) = (r"C:\Windows\Web", styled_platform::util::now());
            let e = |name: &str, path: String, kind: &str, folder, size, days: i64| Item { name: name.into(), path, kind: kind.into(), folder, size, when: now - days * 86_400, hidden: false };
            let home = std::env::var("USERPROFILE").unwrap_or_default();
            let at = format!(r"{home}\Pictures");
            st.files = Files {
                at: at.clone(),
                trail: vec![(tr("Home").into(), "home".into()), (tr("Pictures").into(), at)],
                list: name == "files-list",
                can_back: true,
                sizes: [(r"C:\Windows\Media".to_string(), (Some(148_000_000), 0))].into(),
                chosen: [if name == "files-home" { 99 } else { 5 }].into(),
                lead: Some(5),
                pins: [(tr("Desktop"), "Desktop"), (tr("Downloads"), "Downloads"), (tr("Documents"), "Documents"), (tr("Pictures"), "Pictures"), (tr("Music"), "Music"), (tr("Videos"), "Videos")].iter().map(|p| (p.0.to_string(), format!(r"{home}\{}", p.1))).collect(),
                entries: vec![
                    e("Camera", r"C:\Windows\Media".into(), "File folder", true, 0, 0),
                    e("Holiday 2026", r"C:\Windows\Media".into(), "File folder", true, 0, 3),
                    e("Screenshots", r"C:\Windows\Media".into(), "File folder", true, 0, 1),
                    e("Beach.jpg", format!(r"{web}\Wallpaper\ThemeB\img25.jpg"), "JPG File", false, 3_400_000, 0),
                    e("Harbour.jpg", format!(r"{web}\Wallpaper\ThemeC\img30.jpg"), "JPG File", false, 2_800_000, 0),
                    e("Mountains.jpg", format!(r"{web}\Wallpaper\ThemeA\img21.jpg"), "JPG File", false, 4_100_000, 1),
                    e("Flower.jpg", format!(r"{web}\Wallpaper\ThemeD\img33.jpg"), "JPG File", false, 1_900_000, 5),
                    e("Wallpaper.jpg", format!(r"{web}\Wallpaper\Windows\img19.jpg"), "JPG File", false, 5_200_000, 5),
                    e("Packing list for the summer holiday by the sea, second version.txt", r"C:\Windows\win.ini".into(), "Text Document", false, 4_000, 40),
                    e("Notes app.exe", r"C:\Windows\notepad.exe".into(), "Application", false, 210_000, 400),
                ],
                ..Default::default()
            };
            let d = |path: &str, name: &str, kind: &str, free: u64, total: u64| styled_platform::drives::Drive { path: path.into(), name: name.into(), kind: kind.into(), free: free << 30, total: total << 30, device: total == 0, ..Default::default() };
            st.files.drives = vec![d(r"C:\", "Local Disk (C:)", "Local Disk", 180, 476), d(r"D:\", "Windows 11 (D:)", "USB Drive", 58, 59), d(r"E:\", "Games and films (E:)", "Local Disk", 30, 931)];
            st.files.devices = vec![d(r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_0000&pid_0000#none#{6ac27878-a6fa-4155-ba85-f98f491d4f33}", "Ola's phone", "Portable Device", 0, 0)];
            if name == "files-home" {
                let all: Vec<_> = st.files.drives.iter().chain(&st.files.devices).map(|d| Item { name: d.name.clone(), path: d.path.clone(), folder: true, ..Default::default() }).collect();
                (st.files.at, st.files.entries) = (crate::views::files::HOME.into(), all);
                st.files.trail.truncate(1);
                st.files.groups = vec![(0, tr("Drives").into()), (3, tr("Phones and cameras").into())];
                (st.files.chosen, st.files.lead) = ([1].into(), Some(1));
            }
            if name == "files-find" {
                (st.files.query, st.files.busy, st.files.looking) = ("a".into(), true, format!(r"{home}\Pictures\Holiday 2026"));
                st.files.entries[2].hidden = true;
                st.drafts.insert(Field::Files, styled_core::edit::TextBox::new("a"));
            }
            if name == "files-look" {
                st.files.look = Some(crate::views::files::Look { item: st.files.entries[5].clone(), text: None });
                return Some(vec![What::FileLook]);
            }
            st.cfg.bar.order = vec![Island::Pill, Island::Cpu, Island::Memory, Island::Network, Island::Apps, Island::Status, Island::Ai, Island::Notifications];
            What::Files
        }
        "props" | "props-link" | "props-details" | "props-compat" | "props-security" => {
            use styled_platform::folder::props;
            let path = match name {
                "props-link" => r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Administrative Tools\Task Scheduler.lnk",
                "props-compat" | "props-security" => r"C:\Windows\regedit.exe",
                _ => r"C:\Windows\Web\Wallpaper\ThemeA\img21.jpg",
            };
            let p = props(&[path.into()])?;
            st.sheet = crate::views::props::Sheet { old: p.clone(), new: p, ready: true, weighed: true, ..Default::default() };
            st.sheet.tab = match name {
                "props-link" => crate::views::props::Tab::Link,
                "props-details" => crate::views::props::Tab::Details,
                "props-compat" => crate::views::props::Tab::Compat,
                "props-security" => crate::views::props::Tab::Security,
                _ => Default::default(),
            };
            for (f, t) in st.sheet.fields() {
                st.drafts.insert(f, styled_core::edit::TextBox::new(&t));
            }
            What::Props
        }
        "going" | "going-slim" | "going-paused" | "going-done" | "going-ask" | "going-merge" => {
            use styled_platform::going::{Going, Kind};
            let (total, begun) = (4_600_000_000u64, Instant::now());
            let mut g = Going { kind: Kind::Copy, items: (0, 12), from: "Local Disk (C:)".into(), to: "Holiday (D:)".into(), item: "Mountains.jpg".into(), path: r"C:\Windows\Web\Wallpaper\ThemeA\img21.jpg".into(), ..Default::default() };
            let mut done = 0;
            for i in 0..60u64 {
                done += (62.0 + 24.0 * (i as f64 / 5.0).sin() + 9.0 * (i as f64 * 1.7).sin()) as u64 * 1_000_000 / 2;
                (g.bytes, g.items.0) = ((done, total), done * 12 / total);
                st.going.take(g.clone(), begun + Duration::from_millis(i * 500));
            }
            if name == "going-done" {
                (g.end, g.bytes.0, g.items.0) = (Some(true), total, 12);
                st.going.take(g, begun + Duration::from_secs(31));
            }
            if name == "going-paused" {
                st.going.pause(true);
            }
            st.going.flow(true);
            st.going.open = matches!(name, "going" | "going-done");
            if name.ends_with("ask") || name.ends_with("merge") {
                let web = r"C:\Windows\Web\Wallpaper\ThemeA\img21.jpg";
                let now = styled_platform::util::now();
                let ask = styled_platform::going::Ask { files: if name.ends_with("ask") { 1 } else { 0 }, folders: 1, name: if name.ends_with("ask") { "Mountains.jpg" } else { "Holiday 2026" }.into(), new: web.into(), old: web.into(), new_is: (4_100_000, now - 4000), old_is: (3_900_000, now - 400_000) };
                st.going.now.ask = Some(ask);
            }
            What::Going
        }
        "folder" => What::Folder("folder:1".into()),
        "windows" => What::Windows("Notes".into()),
        "dynamic-rings" | "dynamic-message" => {
            st.cfg.island.on = true;
            let n = st.notes.first().cloned()?;
            if name == "dynamic-rings" {
                st.call = Some(os::notify::Note { title: "Ola".into(), body: tr("Incoming call").into(), ..n });
            } else {
                (st.toast, st.isle_open, st.track, st.timer) = (Some(Toast { note: n, until: Instant::now() + Duration::from_secs(60), to: To::Sender }), true, None, None);
            }
            What::Dynamic
        }
        n if n.starts_with("isle-") => {
            st.cfg.island.on = true;
            (st.toast, st.code, st.shot, st.call) = (None, None, None, None);
            let soon = Instant::now() + Duration::from_secs(60);
            let battery = |plugged, percent| os::power::Battery { percent, charging: plugged, plugged, saver: false, minutes: None };
            let came = |name: &str, drive, here, battery| Flash::Came(os::coming::Came { name: name.into(), drive, here, battery });
            let note = st.notes.first().cloned()?;
            let mut talk = |muted| {
                st.call = Some(os::notify::Note { title: "Ola Nowak".into(), ..note.clone() });
                st.talk = Some(os::calls::Talk { end: "x".into(), mute: Some("y".into()), muted, video: false });
            };
            let flash = match &n[5..] {
                "talk" => { talk(false); None }
                "talk-muted" => { talk(true); None }
                "talk-off" => { talk(false); st.mic = Some(true); None }
                "mic-on" => Some(Flash::Mic(Some(false))),
                "mic-off" => Some(Flash::Mic(Some(true))),
                "mic-none" => Some(Flash::Mic(None)),
                "battery" => Some(Flash::Battery(battery(true, 64))),
                "low" => Some(Flash::Battery(battery(false, 10))),
                "device" => Some(came("Headphones", false, true, Some(80))),
                "stick" => Some(came("USB DISK 3.0 of Ada Nowak", true, false, None)),
                "caps" => Some(Flash::Lock(true, true)),
                "quiet" => Some(Flash::Quiet(true)),
                "copied" => Some(Flash::Copied("Meet at the north entrance, 13:00".into())),
                "loaded" => Some(Flash::Loaded(r"C:\Windows\notepad.exe".into())),
                _ => None,
            };
            st.flash = flash.map(|f| (f, soon));
            let load = |name: &str| styled_core::isle::Fetch { name: name.into(), size: 734 << 20, speed: 12.4e6 };
            st.in_use = Default::default();
            match &n[5..] {
                "signs" | "signs-music" | "signs-off" | "signs-open" => {
                    st.in_use.microphone = vec!["MSEdge".into()];
                    st.in_use.camera = if n == "isle-signs-music" { vec!["MSEdge".into()] } else { vec![] };
                    st.mic = Some(n == "isle-signs-off");
                    st.isle_open = n == "isle-signs-open";
                    if n != "isle-signs-music" {
                        st.track = None;
                    }
                }
                "load" => (st.loads, st.track) = (vec![load("Holiday.zip")], None),
                "words" | "words-open" => {
                    st.cfg.island.lyrics = true;
                    st.words = Some(vec![(0.0, "A line that is sung right now".into()), (900.0, "And the one after it".into())]);
                    st.isle_open = n == "isle-words-open";
                }
                "calm" | "calm-plain" => {
                    (st.track, st.timer, st.cfg.island.always) = (None, None, true);
                    if n == "isle-calm-plain" {
                        st.weather = None;
                    }
                }
                "paused" => {
                    (st.timer, st.cfg.island.always) = (None, true);
                    if let Some(t) = &mut st.track {
                        t.playing = false;
                    }
                }
                "main" => st.isle_open = true,
                "speech" | "speech-start" => {
                    st.speech.mood = crate::dictate::Mood::Listen;
                    if n == "isle-speech" {
                        st.speech.heard = "আমি আজকে একটু দেরি করে আসব, তোমরা শুরু করে দাও".into();
                        st.speech.english = "I will come a little late today, you all go ahead and start.".into();
                    }
                }
                "weather" => (st.isle_open, st.leaf) = (true, Leaf::Weather),
                "computer" => (st.isle_open, st.leaf) = (true, Leaf::Computer),
                "devices" => (st.isle_open, st.leaf) = (true, Leaf::Devices),
                "clips" => (st.isle_open, st.leaf) = (true, Leaf::Clips),
                "downloads" => {
                    (st.isle_open, st.leaf) = (true, Leaf::Downloads);
                    (st.loads, st.loaded) = (vec![load("Holiday.zip")], vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]);
                }
                "calendar" => (st.isle_open, st.leaf) = (true, Leaf::Calendar),
                _ => {}
            }
            What::Dynamic
        }
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true, title: String::new(), artist: String::new() });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, maximized: false, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-panel" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                "tray-panel" => What::Widget(Island::Tray),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-icon" => What::Menu(Menu::Start),
        "menu-mark" => What::Menu(Menu::Mark),
        "menu-power" => What::Menu(Menu::Power),
        // Those of this computer.
        "menu-desk" | "menu-desk-view" | "menu-desk-new" => {
            for (n, v) in os::context::look() {
                st.desk.parts.insert(n, v.into_iter().map(|e| (e.pic.as_ref().and_then(|p| p.pixels()).map(|p| Bitmap::new(p.w, p.h, p.bgra)), e)).map(|(p, e)| (e, p)).collect());
            }
            let new = st.desk.parts.get(&0).and_then(|v| v.iter().filter_map(|e| e.0.more).find(|m| *m < 0x8000));
            What::Menu(match name {
                "menu-desk" => Menu::Desk(0),
                "menu-desk-view" => Menu::DeskPart(0, 0x8000, None),
                _ => Menu::DeskPart(0, new?, None),
            })
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "volume" => What::Volume,
        "app-volume" | "app-silent" => {
            st.volume_of = Some(os::audio::Heard { id: r"C:\Windows\explorer.exe".into(), volume: (name == "app-volume").then_some(0.45) });
            What::Volume
        }
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        "topbar" => What::TopBar,
        _ => match name.split_once('-') {
            Some(("settings", "languages")) => {
                st.speech.choose = true;
                st.speech.has_key = true;
                st.cfg.speech.language = "bn".into();
                What::Settings(Page::Speech)
            }
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("card", rest)) => {
                use styled_core::config::{Extent, Gadget};
                let (k, e) = rest.split_once('-')?;
                let kind = Gadget::ALL.iter().find(|x| format!("{x:?}").to_lowercase() == k)?;
                st.now += 37;
                if kind == &Gadget::Focus && e != "small" {
                    st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
                }
                st.cfg.widgets.photos = ["img21", "img20", "img22"].map(|n| format!(r"C:\Windows\Web\Wallpaper\ThemeA\{n}.jpg")).to_vec();
                What::Card(*kind, *Extent::ALL.iter().find(|x| format!("{x:?}").to_lowercase() == e)?)
            }
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&st, &what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "waves": out.waves.iter().map(|(_, r, c)| serde_json::json!({ "at": four(*r), "colour": hex(*c) })).collect::<Vec<_>>(),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Styled updates with one click: Check for updates, then Update."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)), ..Default::default() }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, st.pal.shadow.alpha(st.pal.shadow.a * if st.pal.dark { 0.018 } else { 0.0127 }));
    }
    p.fill_gradient(r, radius, &st.pal.stops(), false);
    let (edge, slant) = st.pal.edge();
    p.edge(r, radius, &edge, slant);
}

/// One moment of what keeps moving.
fn busy(p: &Painter, o: &Out) {
    for (k, r, c) in &o.loaders {
        match k {
            Busy::Ring => p.arc(r.cx(), r.cy(), r.w / 2.0 - 1.0, 2.0, 0.1, 0.4, *c),
            Busy::Dots => (0..3).for_each(|i| p.circle(r.x + r.w / 3.0 * (i as f32 + 0.5), r.y + r.h * [0.3, 0.5, 0.62][i], r.w * 0.1, *c)),
        }
    }
}
/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        ui.out.still = true;
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q, c)) = out.here {
            p.fill(r, q, c);
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        for (_, r, c) in out.waves.iter().copied() {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        busy(p, &out);
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            let down = SCROLL.load(std::sync::atomic::Ordering::Relaxed) as f32;
            p.inner(rect(r.x, r.y - down.min((h - r.h).max(0.0)), r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                busy(p, &o);
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    // Together with the bar, to see whether they belong together.
    let scene = list.first() == Some(&What::Files);
    if scene {
        (ctx.w, ctx.h) = (1360.0, 780.0);
    }
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(_) if scene => (ctx.w, ctx.h),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        if scene {
            let s = views::size(st, sh, ctx, &What::Files);
            let r = rect((w - s.0) / 2.0, 40.0, s.0, s.1);
            glass(p, st, r, views::radius(st, &What::Files, r.h));
            view(p, st, ctx, &What::Files, r);
            {
            let (bw, bh) = views::size(st, sh, ctx, &What::FileBar);
            let q = rect((r.x + views::files::NAV + (r.w - views::files::NAV - bw) / 2.0).round(), r.bottom() - bh - 14.0, bw, bh);
            glass(p, st, q, views::radius(st, &What::FileBar, q.h));
            view(p, st, ctx, &What::FileBar, q);
            }
        }
        match list.first().filter(|_| !scene) {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(st, &what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(st, x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Notifications, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false, accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = styled_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint).finish(st.cfg.look.finish);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, maximized: *w == 21 || *w == 41, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = styled_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
        key: 1,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
        call: None,
        back: Default::default(),
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        sun: Some((290, 1215)),
        uv: Some(5.4),
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { antigravity: Default::default(), t3: Some(2), own: vec![], claude: Access::Open, codex: Access::Open };
    st.cfg.ai.claude = true;
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
