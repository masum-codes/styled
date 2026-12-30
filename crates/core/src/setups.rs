//! Whole looks that are put on with one click: the wallpaper, the colours, the bars and the widgets.
use crate::config::*;
use serde::{Deserialize, Serialize};
use styled_shapes::color::Finish;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setups {
    /// Those the user kept.
    pub list: Vec<Setup>,
}
/// One of the user.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub name: String,
    /// A code as it is made in `share`.
    pub look: String,
    /// The picture or video of the user, if that was the wallpaper.
    pub file: String,
    /// The picture Windows had, if it was that.
    pub desk: String,
}
impl Setups {
    pub const MOST: usize = 24;
    pub fn repair(&mut self) {
        self.list.retain(|s| !s.name.trim().is_empty() && !s.look.is_empty());
        self.list.truncate(Self::MOST);
    }
    /// Keep one; another of this name is replaced.
    pub fn keep(&mut self, s: Setup) {
        match self.list.iter().position(|o| o.name == s.name) {
            Some(i) => self.list[i] = s,
            None if self.list.len() < Self::MOST => self.list.push(s),
            None => {}
        }
    }
    /// A name that is still free: “My setup 3”.
    pub fn free(&self, base: &str) -> String {
        (1..).map(|n| format!("{base} {n}")).find(|n| self.list.iter().all(|s| s.name != *n)).unwrap_or_default()
    }
}

/// One of ours. It changes what is to be seen and nothing about how things work.
pub struct Ready {
    pub name: &'static str,
    pub finish: Finish,
    pub wall: &'static str,
    pub dark: bool,
    corners: f32,
    tint: f32,
    accent: &'static str,
    /// The second bar at the top.
    top: bool,
    icons: f32,
    widgets: &'static [(Gadget, Extent)],
}
use Extent::*;
use Gadget::*;
pub const READY: [Ready; 6] = [
    Ready { name: "After hours", finish: Finish::Flipside, wall: "eclipse", dark: true, corners: 26.0, tint: 0.5, accent: "", top: true, icons: 28.0, widgets: &[(Clock, Medium), (Music, Medium), (Focus, Small), (World, Small)] },
    Ready { name: "Clear morning", finish: Finish::IosGlass, wall: "dawn", dark: false, corners: 28.0, tint: 0.45, accent: "", top: true, icons: 28.0, widgets: &[(Weather, Medium), (Calendar, Small), (Dial, Small)] },
    Ready { name: "Desk", finish: Finish::Smooth, wall: "graphite", dark: true, corners: 18.0, tint: 0.7, accent: "", top: false, icons: 24.0, widgets: &[(Calendar, Large), (World, Medium), (Computer, Small), (Focus, Small)] },
    Ready { name: "Arcade", finish: Finish::Neon, wall: "neon", dark: true, corners: 14.0, tint: 0.6, accent: "", top: false, icons: 30.0, widgets: &[(Clock, Small), (Computer, Medium), (Music, Small)] },
    Ready { name: "Ruby", finish: Finish::Ruby, wall: "ember", dark: true, corners: 22.0, tint: 0.55, accent: "", top: true, icons: 26.0, widgets: &[(Dial, Small), (Music, Medium), (Weather, Small)] },
    Ready { name: "Only the essentials", finish: Finish::Smooth, wall: "", dark: true, corners: 12.0, tint: 0.8, accent: "", top: false, icons: 24.0, widgets: &[] },
];
impl Ready {
    pub fn put(&self, c: &mut Config) {
        (c.look.finish, c.look.corners, c.look.tint, c.look.accent, c.look.volume_corners) = (self.finish, self.corners, self.tint, self.accent.into(), None);
        c.look.theme = if self.dark { Theme::Dark } else { Theme::Light };
        (c.top.on, c.bar.icon_size) = (self.top, self.icons);
        if self.top {
            // It needs the other bar out of its way.
            c.bar.edge = Edge::Bottom;
        }
        c.widgets.on = !self.widgets.is_empty();
        if c.widgets.on {
            c.widgets.list.clear();
            self.widgets.iter().for_each(|(k, e)| c.widgets.add(*k, *e));
        }
        if !self.wall.is_empty() {
            c.wall.picture = self.wall.into();
        }
        c.repair();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn those_of_ours_change_only_what_is_seen() {
        for r in &READY {
            assert!(r.wall.is_empty() || crate::scene::find(r.wall).is_some(), "{}: {}", r.name, r.wall);
            let mut c = Config::default();
            (c.general.name, c.bar.pins, c.mate.on, c.general.menus) = ("Me".into(), Some(vec!["a".into()]), true, false);
            r.put(&mut c);
            assert_eq!((c.general.name.as_str(), c.bar.pins.as_deref(), c.mate.on, c.general.menus), ("Me", Some(&["a".to_string()][..]), true, false));
            assert_eq!((c.look.finish, c.look.corners, c.widgets.list.len()), (r.finish, r.corners, if r.widgets.is_empty() { Widgets::default().list.len() } else { r.widgets.len() }));
        }
    }
    #[test]
    fn names_stay_different() {
        let mut s = Setups::default();
        for _ in 0..3 {
            let name = s.free("My setup");
            s.keep(Setup { name, look: "x".into(), ..Default::default() });
        }
        assert_eq!(s.list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["My setup 1", "My setup 2", "My setup 3"]);
        s.keep(Setup { name: "My setup 2".into(), look: "y".into(), ..Default::default() });
        assert_eq!((s.list.len(), s.list[1].look.as_str()), (3, "y"));
        s.list[0].name.clear();
        s.repair();
        assert_eq!(s.list.len(), 2);
    }
}
