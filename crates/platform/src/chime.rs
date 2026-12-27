//! The sound of a notification: a few of our own or a file of the user, and silence where Windows would play its own.
//!
//! As with the taskbar, what was there is written down before anything is changed, and whoever finds that file can
//! put it back: we at the end, the guard, or the next start.
use crate::util::{data_dir, reg_delete, reg_set_text, thread};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::*;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlayer, MediaPlayerAudioCategory};
use windows::Storage::StorageFile;
use windows::Win32::System::Registry::*;

/// Our own ones.
pub const TUNES: [&str; 11] = ["chime", "drop", "glass", "marimba", "pulse", "bell", "ripple", "sparkle", "knock", "bubble", "harp"];
/// What the island itself does: it opens, closes, takes in a screenshot, and tells that a timer is over.
pub const MOVES: [&str; 4] = ["open", "close", "shot", "done"];
/// No sound goes on for longer, whatever file it is.
const LONGEST: Duration = Duration::from_secs(12);
const RATE: f32 = 44100.0;

/// When it begins, how high it is, how fast it fades, how loud it is, and by how much the height glides.
type Note = (f32, f32, f32, f32, f32);

fn wave(tune: &str) -> Vec<f32> {
    // The notes, and the overtones each of them has: how much higher, how loud, how much faster they fade.
    let (notes, over): (&[Note], &[(f32, f32, f32)]) = match tune {
        "drop" => (&[(0.0, 620.0, 16.0, 0.9, 1.1), (0.11, 930.0, 14.0, 0.7, 1.1)], &[(1.0, 1.0, 1.0)]),
        "glass" => (&[(0.0, 2093.0, 6.0, 0.5, 0.0), (0.07, 2637.0, 5.0, 0.45, 0.0)], &[(1.0, 1.0, 1.0), (2.76, 0.35, 1.8), (5.4, 0.12, 3.0)]),
        "marimba" => (&[(0.0, 523.3, 9.0, 0.8, 0.0), (0.1, 659.3, 9.0, 0.8, 0.0), (0.2, 784.0, 7.0, 0.8, 0.0)], &[(1.0, 1.0, 1.0), (3.93, 0.3, 3.5)]),
        "pulse" => (&[(0.0, 740.0, 22.0, 0.8, 0.0), (0.14, 740.0, 22.0, 0.8, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.25, 1.4)]),
        "bell" => (&[(0.0, 880.0, 3.6, 0.8, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.5, 1.5), (2.4, 0.35, 1.9), (3.0, 0.22, 2.5), (4.5, 0.12, 3.5)]),
        "ripple" => (&[(0.0, 587.3, 8.0, 0.8, 0.0), (0.08, 740.0, 8.0, 0.65, 0.0), (0.16, 880.0, 7.0, 0.5, 0.0), (0.24, 1174.7, 5.0, 0.4, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.15, 1.6)]),
        "sparkle" => (&[(0.0, 2349.3, 12.0, 0.5, 0.0), (0.06, 3136.0, 12.0, 0.5, 0.0), (0.12, 2793.8, 11.0, 0.45, 0.0), (0.18, 3520.0, 7.0, 0.4, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.1, 2.0)]),
        "knock" => (&[(0.0, 210.0, 34.0, 0.9, -0.4), (0.15, 235.0, 34.0, 0.9, -0.4)], &[(1.0, 1.0, 1.0), (2.3, 0.5, 1.6), (4.1, 0.25, 2.4)]),
        "bubble" => (&[(0.0, 380.0, 20.0, 0.8, 4.0), (0.09, 520.0, 20.0, 0.8, 4.0), (0.2, 700.0, 18.0, 0.7, 4.0)], &[(1.0, 1.0, 1.0)]),
        "open" => (&[(0.0, 520.0, 34.0, 0.5, 5.0)], &[(1.0, 1.0, 1.0)]),
        "close" => (&[(0.0, 640.0, 38.0, 0.5, -4.0)], &[(1.0, 1.0, 1.0)]),
        "shot" => (&[(0.0, 1500.0, 70.0, 0.7, 0.0), (0.07, 900.0, 60.0, 0.7, 0.0)], &[(1.0, 1.0, 1.0), (1.7, 0.7, 1.2), (2.9, 0.5, 1.4)]),
        "done" => (&[(0.0, 784.0, 7.0, 0.7, 0.0), (0.18, 784.0, 7.0, 0.7, 0.0), (0.36, 1046.5, 4.0, 0.8, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.3, 1.6), (3.0, 0.1, 2.4)]),
        "harp" => (&[(0.0, 392.0, 4.5, 0.6, 0.0), (0.07, 493.9, 4.5, 0.6, 0.0), (0.14, 587.3, 4.5, 0.6, 0.0), (0.21, 784.0, 4.0, 0.7, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.45, 1.6), (3.0, 0.2, 2.2), (4.0, 0.1, 3.0)]),
        _ => (&[(0.0, 1318.5, 6.0, 0.7, 0.0), (0.13, 1975.5, 4.5, 0.6, 0.0)], &[(1.0, 1.0, 1.0), (2.0, 0.22, 1.7), (3.0, 0.08, 2.4)]),
    };
    let long = if tune == "bell" { 1.5 } else { 1.1 };
    let mut out: Vec<f32> = (0..(long * RATE) as usize)
        .map(|i| {
            let mut v = 0.0;
            for (from, high, fade, loud, glide) in notes {
                let t = i as f32 / RATE - from;
                if t < 0.0 {
                    continue;
                }
                // A soft start, so that it does not crack.
                let start = (t / 0.004).min(1.0);
                for (o, part, faster) in over {
                    let turns = high * o * (t + glide * t * t);
                    v += (TAU * turns.fract()).sin() * part * loud * start * (-fade * faster * t).exp();
                }
            }
            // And the end is silent for certain.
            v * ((long - i as f32 / RATE) / 0.05).min(1.0)
        })
        .collect();
    let most = out.iter().fold(0f32, |m, v| m.max(v.abs())).max(0.001);
    // Opening and closing happens often, so it is hardly heard. The rest is as loud as a file can be: the peaks are
    // pressed down a little, so that what lies between them comes up.
    let (loud, press) = if matches!(tune, "open" | "close") { (0.3, 1.0) } else { (0.97, 2.2f32) };
    out.iter_mut().for_each(|v| *v = (*v / most * press).tanh() / press.tanh() * loud);
    out
}
fn wav(tune: &str) -> Vec<u8> {
    let v = wave(tune);
    let bytes = v.len() as u32 * 2;
    let mut b = vec![];
    b.extend(b"RIFF");
    b.extend((36 + bytes).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1u16, 1].map(u16::to_le_bytes).concat());
    b.extend([RATE as u32, RATE as u32 * 2].map(u32::to_le_bytes).concat());
    b.extend([2u16, 16].map(u16::to_le_bytes).concat());
    b.extend(b"data");
    b.extend(bytes.to_le_bytes());
    b.extend(v.iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()));
    b
}
/// Where the sound is: a tune of ours, or the file of the user if it still exists.
fn file(tune: &str, own: &str) -> Option<PathBuf> {
    if tune == "own" && Path::new(own).is_file() {
        return Some(own.into());
    }
    let tune = TUNES.into_iter().chain(MOVES).find(|t| *t == tune).unwrap_or(TUNES[0]);
    let p = data_dir().join("sounds").join(format!("{tune}-2.wav"));
    if !p.is_file() {
        // From before they were louder.
        let _ = std::fs::remove_file(p.with_file_name(format!("{tune}.wav")));
        std::fs::create_dir_all(p.parent()?).ok()?;
        styled_core::store::write_atomic(&p, &wav(tune)).ok()?;
    }
    Some(p)
}
fn begin(p: &Path, volume: f32) -> Result<MediaPlayer> {
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(p))?.join()?;
    let m = MediaPlayer::new()?;
    // It is no music: neither the keys for music nor our own island are to take it for that.
    m.CommandManager()?.SetIsEnabled(false)?;
    m.SetAudioCategory(MediaPlayerAudioCategory::SoundEffects)?;
    // It sounds about half as loud where the slider is in the middle.
    m.SetVolume((volume as f64).powf(1.7))?;
    m.SetSource(&MediaSource::CreateFromStorageFile(&f)?)?;
    m.Play()?;
    Ok(m)
}
/// `tune`: one of ours, or "own" for the file `own`. `volume`: 0 to 1.
pub fn play(tune: &str, own: &str, volume: f32) {
    if volume <= 0.0 {
        return;
    }
    static PLAYER: OnceLock<Sender<(String, String, f32)>> = OnceLock::new();
    let tx = PLAYER.get_or_init(|| {
        let (tx, rx) = channel::<(String, String, f32)>();
        thread("chime", move || {
            let mut now: Option<MediaPlayer> = None;
            let mut undimmed = false;
            loop {
                let next = if now.is_some() { rx.recv_timeout(LONGEST) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                // The old one makes room, and one that is over keeps nothing in memory.
                if let Some(m) = now.take() {
                    let _ = m.Pause();
                    let _ = m.Close();
                }
                match next {
                    Ok((tune, own, volume)) => {
                        now = file(&tune, &own).and_then(|p| begin(&p, volume).ok());
                        // Windows turns everything down to a fifth while one talks to somebody.
                        for _ in 0..6 {
                            if undimmed || now.is_none() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(40));
                            undimmed = crate::audio::never_dim_us();
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        tx
    });
    let _ = tx.send((tune.into(), own.into(), volume));
}

// Silence for Windows.

const SCHEME: &str = r"AppEvents\Schemes\Apps\.Default";
const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
/// Not the ones that go on and on: those are alarms and calls.
const EVENTS: [&str; 5] = ["Notification.Default", "Notification.IM", "Notification.Mail", "Notification.SMS", "Notification.Reminder"];
static ON: AtomicBool = AtomicBool::new(false);
static BUSY: Mutex<()> = Mutex::new(());

/// A value that was changed, and what it was. `None`: there was none.
#[derive(Clone, Debug, PartialEq)]
struct Was {
    key: String,
    name: String,
    value: Option<String>,
}
fn notes() -> PathBuf {
    data_dir().join("windows-sounds.txt")
}
fn load(p: &Path) -> Vec<Was> {
    let line = |l: &str| {
        let mut v = l.split('\t').map(str::to_string);
        Some(Was { key: v.next()?, name: v.next()?, value: v.next() })
    };
    std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(line).collect()
}
fn save(p: &Path, all: &[Was]) -> bool {
    if all.is_empty() {
        return std::fs::remove_file(p).is_ok() || !p.exists();
    }
    let t: String = all.iter().map(|w| format!("{}\t{}{}\n", w.key, w.name, w.value.as_ref().map(|v| format!("\t{v}")).unwrap_or_default())).collect();
    styled_core::store::write_atomic(p, t.as_bytes()).is_ok()
}
/// As it is written there: with `%SystemRoot%`, if that is how it is.
fn value(key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let how = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), how, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) }.ok().ok()?;
    Some(crate::util::text(&b))
}
fn put(key: &str, name: &str, v: &str) {
    if v.contains('%') {
        let w: Vec<u16> = v.encode_utf16().chain([0]).collect();
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_EXPAND_SZ.0, Some(w.as_ptr().cast()), w.len() as u32 * 2) };
    } else {
        let _ = reg_set_text(HKEY_CURRENT_USER, key, name, v);
    }
}
/// `false` when it cannot be written down, and then nothing is changed.
fn silence(p: &Path, key: &str, name: &str) -> bool {
    let (now, mut all) = (value(key, name), load(p));
    let known = all.iter().position(|w| w.key == key && w.name == name);
    if now.as_deref() == Some("") {
        return true;
    }
    match known {
        // Somebody has chosen another one meanwhile. That is what comes back later.
        Some(i) => all[i].value = now,
        None => all.push(Was { key: key.into(), name: name.into(), value: now }),
    }
    let ok = save(p, &all);
    if ok {
        put(key, name, "");
    }
    ok
}
fn give_back(p: &Path, which: impl Fn(&Was) -> bool) {
    let all = load(p);
    let (back, stay): (Vec<_>, Vec<_>) = all.into_iter().partition(which);
    if back.is_empty() {
        return;
    }
    for w in &back {
        // Not over what somebody has chosen since.
        if value(&w.key, &w.name).as_deref() == Some("") {
            match &w.value {
                Some(v) => put(&w.key, &w.name, v),
                None => reg_delete(HKEY_CURRENT_USER, &w.key, &w.name),
            }
        }
    }
    save(p, &stay);
}
/// Whether Windows is to be silent, and also the apps that bring a sound along.
pub fn hush(windows: bool, apps: bool) {
    let _one = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    ON.store(windows || apps, Relaxed);
    let p = notes();
    if windows {
        for e in EVENTS {
            let key = format!(r"{SCHEME}\{e}\.Current");
            // One that Windows does not have is not to be made up.
            if value(&key, "").is_some() {
                silence(&p, &key, "");
            }
        }
    }
    give_back(&p, |w| if w.key.starts_with(APPS) { !apps } else { !windows });
}
/// Silence for a single app, which does without the sounds of Windows. `true` when it was silent before.
pub fn hush_app(aumid: &str) -> bool {
    let _one = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let key = format!(r"{APPS}\{aumid}");
    let before = value(&key, "SoundFile").as_deref() == Some("");
    if !before && !aumid.is_empty() {
        silence(&notes(), &key, "SoundFile");
    }
    before
}
/// Put everything back, from any process, unless this one still wants it silent.
pub fn restore() {
    if !ON.load(Relaxed) {
        let _one = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        give_back(&notes(), |_| true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tune_is_a_sound_of_its_own() {
        let names: Vec<_> = TUNES.into_iter().chain(MOVES).collect();
        let all: Vec<_> = names.iter().map(|t| wave(t)).collect();
        for (t, v) in names.iter().zip(&all) {
            assert!(v.iter().all(|x| x.is_finite() && x.abs() < 0.98), "{t}");
            assert!(v.iter().any(|x| x.abs() > 0.15) && v[v.len() - 1].abs() < 0.01 && v[0].abs() < 0.01, "{t}");
            assert_eq!(all.iter().filter(|o| *o == v).count(), 1, "{t}");
        }
        let b = wav("bell");
        assert_eq!((&b[..4], u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize + 8), (&b"RIFF"[..], b.len()));
    }
    #[test]
    fn what_was_there_comes_back() {
        const KEY: &str = r"Software\Styled test sounds";
        let p = std::env::temp_dir().join(format!("styled-sounds-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, KEY);
        put(KEY, "", r"%SystemRoot%\media\a b.wav");
        put(KEY, "x", r"C:\mine.wav");
        for name in ["", "x", "none"] {
            assert!(silence(&p, KEY, name) && silence(&p, KEY, name));
            assert_eq!(value(KEY, name).as_deref(), Some(""));
        }
        assert_eq!(load(&p).len(), 3);
        // Another one was chosen, and silenced again.
        put(KEY, "x", r"C:\other.wav");
        silence(&p, KEY, "x");
        give_back(&p, |w| w.name != "none");
        assert_eq!((value(KEY, "").unwrap().as_str(), value(KEY, "x").unwrap().as_str(), load(&p).len()), (r"%SystemRoot%\media\a b.wav", r"C:\other.wav", 1));
        give_back(&p, |_| true);
        assert_eq!((value(KEY, "none"), p.exists()), (None, false));
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, KEY);
    }
    /// Quietly plays one of ours and a file: `cargo test -p styled-platform plays_a -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn plays_a_tune_and_a_file() {
        for (tune, own) in [("chime", String::new()), ("own", std::env::var("SOUND").unwrap_or_default())] {
            let m = begin(&file(tune, &own).unwrap(), 0.3).unwrap();
            assert!((0.1..0.2).contains(&m.Volume().unwrap()));
            std::thread::sleep(Duration::from_millis(900));
            let s = m.PlaybackSession().unwrap();
            println!("{tune}: at {:?} of {:?}", s.Position().unwrap().Duration / 10_000, s.NaturalDuration().unwrap().Duration / 10_000);
            assert!(s.Position().unwrap().Duration > 1_000_000);
        }
    }
}
