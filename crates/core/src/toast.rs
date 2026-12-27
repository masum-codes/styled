//! What a notification says and shows, taken from its original text (XML).

/// The words in it, one entry for each piece of text that is not empty.
pub fn lines(xml: &str) -> Vec<String> {
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<text") {
        rest = &rest[i + 5..];
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(n) = after.find("</text") else { break };
        let words = match after[..n].trim().strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")) {
            Some(t) => t.trim().to_string(),
            None => plain(&after[..n]).trim().to_string(),
        };
        rest = &after[n..];
        if !words.is_empty() {
            // However a file ends its lines, XML has only one way.
            out.push(words.replace("\r\n", "\n"));
        }
    }
    out
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..rest.find('>')?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// Somebody is calling: what the buttons say.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub accept: String,
    pub decline: Option<String>,
}

/// Whether a button with those words answers a call or refuses it.
pub fn says(words: &str) -> Option<bool> {
    const YES: [&str; 5] = ["accept", "answer", "odbierz", "akceptuj", "join"];
    const NO: [&str; 5] = ["decline", "reject", "ignore", "odrzu", "hang"];
    let words = words.to_lowercase();
    let any = |l: [&str; 5]| l.iter().any(|w| words.contains(w));
    if any(NO) { Some(false) } else { any(YES).then_some(true) }
}
/// The buttons of a call. `ours`: the sender is known for calls, so the words are enough where it does not say it is one.
pub fn call(xml: &str, ours: bool) -> Option<Call> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let said = attr(&rest[..end_of_tag(rest)?], "scenario").is_some_and(|s| s.eq_ignore_ascii_case("incomingCall"));
    if !said && !ours {
        return None;
    }
    let (mut yes, mut no) = (None, None);
    let mut rest = &xml[xml.find("<actions")? + 8..];
    while let Some(i) = rest.find("<action") {
        rest = &rest[i + 7..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let Some(name) = attr(tag, "content").map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) else { continue };
        let style = attr(tag, "hint-buttonStyle").unwrap_or_default();
        let told = format!("{} {}", name, attr(tag, "arguments").unwrap_or_default()).to_lowercase();
        // A refusal first: "do not answer" is one.
        if style.eq_ignore_ascii_case("Critical") || says(&told) == Some(false) {
            no = no.or(Some(name));
        } else if style.eq_ignore_ascii_case("Success") || says(&told) == Some(true) {
            yes = yes.or(Some(name));
        }
    }
    // Without its saying so, only both together make a call.
    yes.filter(|_| said || no.is_some()).map(|accept| Call { accept, decline: no })
}

/// A program may tell of a call in words alone; it is answered in its window then. Only for programs one is called in.
pub fn calls_in_words(from: &str, lines: &[&str]) -> bool {
    const SAYS: [&str; 5] = ["incoming call", "incoming voice call", "incoming video call", "is calling you", "started a call"];
    from.to_lowercase().contains("discord")
        && lines.iter().any(|l| {
            let l = l.trim().trim_end_matches(['.', '…', '!']).to_lowercase();
            // Somebody may write the same words in a message, but hardly nothing else.
            !l.contains("missed") && (SAYS[..3].iter().any(|s| l.starts_with(s)) && l.len() < 90 || l.ends_with("is calling") || SAYS[3..].iter().any(|s| l.ends_with(s)))
        })
}

/// How the program is told, and how it sounds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Back {
    /// What the program is told when the notification is clicked.
    pub open: Option<String>,
    /// An alarm or a reminder: it goes on until a button is pressed that only the pop-up of Windows has.
    pub insists: bool,
    pub sound: Sound,
}
/// What Windows plays when it comes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sound {
    /// One of its own.
    #[default]
    Usual,
    /// It says it is silent; the program may play something itself.
    Silent,
    /// A sound the program brings along.
    Own,
    /// An alarm or a call that goes on.
    Long,
}
fn sound(xml: &str) -> Sound {
    let Some(rest) = xml.find("<audio").map(|i| &xml[i + 6..]) else { return Sound::Usual };
    let Some(end) = end_of_tag(rest) else { return Sound::Usual };
    let t = &rest[..end];
    let src = attr(t, "src").unwrap_or_default().to_lowercase();
    if attr(t, "silent").is_some_and(|s| s.eq_ignore_ascii_case("true")) {
        Sound::Silent
    } else if src.contains("notification.looping") || attr(t, "loop").is_some_and(|s| s.eq_ignore_ascii_case("true")) {
        Sound::Long
    } else if src.is_empty() || src.starts_with("ms-winsoundevent:") {
        Sound::Usual
    } else {
        Sound::Own
    }
}
pub fn back(xml: &str) -> Back {
    let Some(rest) = xml.find("<toast").map(|i| &xml[i + 6..]) else { return Back::default() };
    let Some(end) = end_of_tag(rest) else { return Back::default() };
    let kind = attr(&rest[..end], "activationType").unwrap_or_default().to_lowercase();
    let open = attr(&rest[..end], "launch").filter(|l| !l.is_empty() && matches!(kind.as_str(), "" | "foreground" | "background"));
    let insists = attr(&rest[..end], "scenario").is_some_and(|s| ["alarm", "reminder"].iter().any(|k| s.eq_ignore_ascii_case(k)));
    Back { open, insists, sound: sound(xml) }
}
/// Whether a player is one for music; a browser or a video player may play anything.
pub fn plays_music(app: &str) -> bool {
    const MUSIC: [&str; 16] = ["spotify", "music", "itunes", "tidal", "deezer", "foobar", "aimp", "winamp", "musicbee", "qobuz", "soundcloud", "amazonmobilellc", "cider", "dopamine", "mediamonkey", "plexamp"];
    let app = app.to_lowercase();
    MUSIC.iter().any(|m| app.contains(m))
}

/// Where a click on it leads, if that is an address anybody can open. Everything else in `launch` is
/// for the program that sent it.
pub fn link(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let tag = &rest[..end_of_tag(rest)?];
    if !tag.starts_with(char::is_whitespace) || !attr(tag, "activationType")?.eq_ignore_ascii_case("protocol") {
        return None;
    }
    attr(tag, "launch").filter(|l| is_link(l))
}
/// `ms-settings:…` or `https://…`, but no file and nothing that starts a program by its path.
fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    let named = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named && !["file", "shell"].iter().any(|n| scheme.eq_ignore_ascii_case(n))
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_a_call() {
        let actions = r#"<visual><binding><text>Ola</text></binding></visual><actions><input id="t" type="text"/><action content="Decline" arguments="no" hint-buttonStyle="Critical"/><action arguments="a>b" content="Accept" activationType="background"/></actions></toast>"#;
        let both = Some(Call { accept: "Accept".into(), decline: Some("Decline".into()) });
        assert_eq!(call(&format!(r#"<toast scenario="incomingCall">{actions}"#), false), both);
        assert_eq!(call(&format!("<toast>{actions}"), true), both);
        assert_eq!(call(&format!("<toast>{actions}"), false), None, "an invitation has such buttons too");
        assert_eq!(call(r#"<toast><actions><action content="Reply" arguments="answer"/></actions></toast>"#, true), None, "a message");
        assert_eq!(call(r#"<toast scenario="incomingCall"><visual/></toast>"#, true), None);
        assert_eq!(call("", true), None);
    }
    #[test]
    fn knows_a_call_by_its_words() {
        let d = "com.squirrel.Discord.Discord";
        for l in ["Incoming call", "Incoming Call…", "Incoming video call from Ola", "Ola is calling", "Ola is calling you", "Ola started a call."] {
            assert!(calls_in_words(d, &["Ola", l]), "{l}");
        }
        for l in ["", "You missed a call from Ola", "Missed: incoming call", "Shall we call?", "He started a call yesterday and left"] {
            assert!(!calls_in_words(d, &["Ola", l]), "{l}");
        }
        assert!(!calls_in_words("Mail", &["Ola", "Incoming call"]));
    }
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x).iter().all(|l| l == "&"), "{x}");
        }
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
    }
    #[test]
    fn finds_where_a_click_leads() {
        let to = |l: &str| Some(l.to_string());
        assert_eq!(link(r#"<toast activationType="protocol" launch="ms-settings:printers"><visual/></toast>"#), to("ms-settings:printers"));
        assert_eq!(link("<?xml version='1.0'?><toast launch='https://example.com/?a=1&amp;b=>' scenario='reminder' activationType = 'Protocol'/>"), to("https://example.com/?a=1&b=>"));
        for x in [
            "",
            "<toast",
            "<toast>",
            "<toasts activationType=\"protocol\" launch=\"a-b:c\"/>",
            // Only the program itself knows what this means.
            r#"<toast launch="ms-settings:printers"/>"#,
            r#"<toast activationType="foreground" launch="ms-settings:printers"/>"#,
            r#"<toast activationType="protocol"/>"#,
            // A button leads somewhere else than the notification.
            r#"<toast><actions><action activationType="protocol" launch="ms-settings:printers"/></actions></toast>"#,
            // Nothing that would start a program or open a file.
            r#"<toast activationType="protocol" launch=""/>"#,
            r#"<toast activationType="protocol" launch="calc.exe"/>"#,
            r#"<toast activationType="protocol" launch="C:\Windows\notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="\\server\a.exe"/>"#,
            r#"<toast activationType="protocol" launch="File:///C:/Windows/notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="shell:AppsFolder\x"/>"#,
            r#"<toast activationType="protocol" launch=" ms-settings:printers"/>"#,
            r#"<toast activationType="protocol" launch="1a:b"/>"#,
        ] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }

    #[test]
    fn finds_what_a_click_tells() {
        assert_eq!(back(r#"<toast launch="chat=7&amp;x=1"><visual/></toast>"#).open.as_deref(), Some("chat=7&x=1"));
        assert_eq!(back(r#"<toast activationType="protocol" launch="https://a.b"><visual/></toast>"#), Back::default());
    }
    #[test]
    fn knows_players_for_music() {
        assert!(plays_music("Spotify.exe") && plays_music("AppleInc.AppleMusicWin_x!App") && !plays_music("MSEdge") && !plays_music("Brave"));
    }
    #[test]
    fn alarms_insist() {
        for (xml, on) in [(r#"<toast scenario="alarm">"#, true), (r#"<toast launch="a" scenario='Reminder'>"#, true), (r#"<toast scenario="incomingCall">"#, false), ("<toast>", false)] {
            assert_eq!(back(xml).insists, on, "{xml}");
        }
    }
    #[test]
    fn whose_sound_it_is() {
        for (audio, want) in [
            ("", Sound::Usual),
            (r#"<audio src="ms-winsoundevent:Notification.IM"/>"#, Sound::Usual),
            (r#"<audio silent="true"/>"#, Sound::Silent),
            (r#"<audio src="ms-appx:///Sounds/new.m4a" />"#, Sound::Own),
            (r#"<audio src="ms-winsoundevent:Notification.Looping.Call" loop="true"/>"#, Sound::Long),
        ] {
            assert_eq!(back(&format!("<toast><visual/>{audio}</toast>")).sound, want, "{audio}");
        }
    }
}