//! The Settings app of Windows in the colours of Styled. The style is in `styler/settings.txt`, what puts it on is made of
//! `styler/settings.cpp`; both go in through `styled_platform::setstyle`.
use crate::app::App;
use styled_core::color::{Color, Palette};
use styled_core::config::Glass;
use styled_platform::{setstyle, util};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const SETTINGS: &str = include_str!("../styler/settings.txt");
#[cfg(target_arch = "x86_64")]
const LIB: &[u8] = include_bytes!("../styler/settings.dll");
#[cfg(not(target_arch = "x86_64"))]
const LIB: &[u8] = &[];

/// As XAML has it: `#aarrggbb`.
fn argb(c: Color) -> String {
    format!("#{:02x}{}", (c.a.clamp(0.0, 1.0) * 255.0).round() as u8, &c.hex()[1..])
}
/// `corners`: of a panel, in pixels.
fn style(text: &str, p: &Palette, corners: f32, solid: bool) -> String {
    let (tint, strength) = if solid { (p.solid, 1.0) } else { (p.tint.0, p.tint.0.a) };
    let put = [
        ("{accent}", p.accent.hex()),
        ("{tint}", tint.hex()),
        ("{solid}", p.solid.hex()),
        ("{strength}", format!("{strength:.2}")),
        ("{large}", format!("{:.0}", corners.min(24.0))),
        ("{small}", format!("{:.0}", (corners * 0.75).min(18.0))),
        ("{tiny}", format!("{:.0}", (corners * 0.3).min(7.0))),
        ("{field}", argb(p.well)),
        ("{bright}", argb(p.well.alpha((p.well.a * 1.5).min(1.0)))),
        ("{glow}", argb(p.glow)),
        ("{raised}", argb(p.raised)),
        ("{line}", argb(p.line)),
    ];
    let mut text = text.to_string();
    for (name, value) in put {
        text = text.replace(name, &value);
    }
    // Of the highlight that glides through the side menu, and of what Windows paints in its accent.
    format!("accent={}\non={}\nplate={}\ncorners={:.0}\n{}", p.accent.hex(), p.on_accent.hex(), argb(p.raised), (corners * 0.75).min(18.0), lines(&text))
}

/// The file as the styler asks for it: a name and a value on every line.
fn lines(text: &str) -> String {
    let (mut out, mut part) = (String::new(), "");
    let (mut target, mut n) = (0, 0);
    let mut add = |name: String, value: &str| {
        out.push_str(&name);
        out.push('=');
        out.push_str(&letters(value));
        out.push('\n');
    };
    for l in text.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if l.starts_with('[') {
            (part, target, n) = (l, 0, 0);
            continue;
        }
        match part {
            "[constants]" => add(format!("styleConstants[{n}]"), l),
            "[resources]" => add(format!("themeResourceVariables[{n}]"), l),
            _ => {
                if let Some(s) = l.strip_prefix("  ") {
                    add(format!("controlStyles[{}].styles[{n}]", target - 1), s);
                } else {
                    add(format!("controlStyles[{target}].target"), l);
                    (target, n) = (target + 1, 0);
                    continue;
                }
            }
        }
        n += 1;
    }
    out
}
/// Icons are written as `\uE80F`.
fn letters(s: &str) -> String {
    let mut parts = s.split("\\u");
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        match p.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
            Some(c) => {
                out.push(c);
                out.push_str(&p[4..]);
            }
            None => {
                out += "\\u";
                out += p;
            }
        }
    }
    out
}

impl App {
    /// As the settings say, in the colours of now.
    pub fn style_windows(&self) {
        let test = std::env::var("STYLED_TEST").unwrap_or_default();
        let c = &self.st.cfg;
        let may = |name: &str| (!self.run.trial && !self.run.hands_off || test.starts_with(name)) && c.general.on && util::win11() && !LIB.is_empty();
        // Its words are dark or light as Windows says, whatever Styled is.
        let dark = util::reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0);
        let pal = Palette::new(dark, self.st.pal.accent, c.look.tint).finish(c.look.finish);
        let settings = (may("settings") && c.general.settings).then(|| style(SETTINGS, &pal, c.look.corners, c.look.glass == Glass::Solid || !self.st.look.transparency));
        setstyle::SETTINGS.set(settings, LIB);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use styled_core::color::rgb;

    #[test]
    fn everything_is_filled_in() {
        for dark in [true, false] {
            let p = Palette::new(dark, rgb(0x6ea0ff), 0.3);
            let a = style(SETTINGS, &p, 14.0, false);
            for l in a.lines() {
                let (name, value) = l.split_once('=').unwrap();
                assert!(!value.is_empty(), "{name}");
                let left = ["{accent}", "{tint}", "{solid}", "{strength}", "{large}", "{small}", "{tiny}", "{field}", "{bright}", "{glow}", "{raised}", "{line}", "\\u"];
                assert!(!left.iter().any(|p| value.contains(p)), "{l}");
                // The targets have a value after the name, the styles a property.
                assert!(name.ends_with(".target") || !name.contains('[') || value.contains('='), "{l}");
            }
            assert!(a.contains("styleConstants[0]=OutRadius=14\n"));
            assert!(a.contains("styleConstants[1]=InRadius=1"));
        }
    }
    /// Puts one colour after the other on the Settings window that is open. Somebody has to look at it meanwhile.
    #[test]
    #[ignore = "changes the Settings window that is open"]
    fn one_look_follows_the_other() {
        let look = |accent, tint| Some(style(SETTINGS, &Palette::new(true, rgb(accent), tint), 14.0, false));
        let say = |what: &str| std::fs::write(util::data_dir().join("now.txt"), what).unwrap();
        styled_platform::still::layer(0, [0, 0, 1920, 1080], 0, vec![]);
        for (accent, tint) in [(0x415bff, 0.3), (0xffb040, 0.6), (0x50d080, 0.3)] {
            setstyle::SETTINGS.set(look(accent, tint), LIB);
            say(&format!("{accent:x}"));
            std::thread::sleep(std::time::Duration::from_millis(2500));
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
        setstyle::end();
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    #[test]
    fn targets_and_styles_are_counted() {
        let s = lines("# no\n[constants]\nA=1\nB=2\n\n[styles]\nGrid\n  X=1\n  Y:=\\uE80F\n\nBorder\n  Z=3\n");
        assert_eq!(
            s,
            "styleConstants[0]=A=1\nstyleConstants[1]=B=2\ncontrolStyles[0].target=Grid\ncontrolStyles[0].styles[0]=X=1\ncontrolStyles[0].styles[1]=Y:=\u{e80f}\ncontrolStyles[1].target=Border\ncontrolStyles[1].styles[0]=Z=3\n"
        );
    }
    #[test]
    fn every_constant_is_there() {
        let s = style(SETTINGS, &Palette::new(true, rgb(0x6ea0ff), 0.3), 14.0, false);
        let names: Vec<&str> = s.lines().filter(|l| l.starts_with("styleConstants")).filter_map(|l| l.split('=').nth(1)).collect();
        for part in s.lines().filter(|l| !l.starts_with("styleConstants")).flat_map(|l| l.split('$').skip(1)) {
            assert!(names.iter().any(|n| part.starts_with(n)), "{part}");
        }
    }
}
