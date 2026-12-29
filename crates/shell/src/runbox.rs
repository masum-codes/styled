//! The Run window: a line that is typed and started, as with Win + R.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use styled_core::edit::TextBox;
use styled_core::i18n::tr;
use styled_core::Rect;
use styled_platform::{caught, run, util};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

impl App {
    /// Windows has shown its own.
    pub fn run_instead(&mut self, h: isize) {
        util::thread("run", move || caught::close(h));
        self.show_run();
    }
    pub fn show_run(&mut self) {
        self.open(What::Run, None, None);
    }
    /// In the corner where Windows has it, until it is moved.
    pub fn run_place(&self, monitor: isize) -> Option<Rect> {
        let s = self.screen(monitor)?;
        Some(crate::layout::corner(&self.st, s.ctx, crate::views::size(&self.st, &self.gfx.shared, s.ctx, &What::Run)))
    }
    pub fn run_ready(&mut self) {
        let list = run::before();
        // What was typed and not started yet is still there. Else it is the last one, as in Windows.
        if self.st.draft(Field::Run).trim().is_empty() {
            self.run_write(list.first().cloned().unwrap_or_default());
        } else if let Some(t) = self.st.drafts.get_mut(&Field::Run) {
            t.select_all();
        }
        self.st.run = RunBox { list, ..Default::default() };
        self.set_field(Some(Field::Run));
    }
    fn run_write(&mut self, text: String) {
        let mut t = TextBox::new(&text);
        t.select_all();
        self.st.drafts.insert(Field::Run, t);
        self.dirty |= topic::EDIT;
    }
    pub fn run_edited(&mut self) {
        self.st.run.at = None;
        if !std::mem::take(&mut self.st.run.failed).is_empty() {
            self.dirty |= topic::VIEW;
        }
    }
    pub fn run_list(&mut self) {
        self.st.run.open ^= !self.st.run.list.is_empty() || self.st.run.open;
        self.set_field(Some(Field::Run));
        self.dirty |= topic::VIEW;
    }
    pub fn run_pick(&mut self, i: usize) {
        let Some(t) = self.st.run.list.get(i).cloned() else { return };
        self.run_write(t);
        self.run_edited();
        (self.st.run.at, self.st.run.open) = (Some(i), false);
        self.set_field(Some(Field::Run));
        self.dirty |= topic::VIEW;
    }
    /// Whether the key was for it.
    pub fn run_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.panel() != Some(&What::Run) || self.focus.is_some() || self.shown.menu.is_some() {
            return false;
        }
        match k {
            VK_ESCAPE if self.st.run.open => self.run_list(),
            VK_F4 => self.run_list(),
            VK_UP | VK_DOWN => {
                let n = self.st.run.list.len();
                if n > 0 {
                    // The one that is there from the beginning is the first.
                    let first = self.st.draft(Field::Run) == self.st.run.list[0];
                    let i = match (self.st.run.at.or(first.then_some(0)), k == VK_DOWN) {
                        (None, _) => 0,
                        (Some(i), true) => (i + 1).min(n - 1),
                        (Some(i), false) => i.saturating_sub(1),
                    };
                    let open = self.st.run.open;
                    self.run_pick(i);
                    self.st.run.open = open;
                }
            }
            VK_RETURN => self.run_go(ctrl && shift),
            _ => return false,
        }
        true
    }
    pub fn run_go(&mut self, admin: bool) {
        let line = self.st.draft(Field::Run).trim().to_string();
        if line.is_empty() {
            return;
        }
        let (link, keep) = (self.link.clone(), !self.run.trial);
        self.close(false);
        util::thread("run", move || {
            let (target, args) = run::read(&line);
            let folder = !admin && args.is_empty() && std::path::Path::new(&target).is_dir() && crate::explorer::ours();
            let r = if folder && crate::explorer::open(Some(&target)) { Ok(true) } else { run::start(&target, &args, admin) };
            if r == Ok(true) && keep {
                run::remember(&line);
            }
            link.send(Msg::Ran(match r {
                Ok(_) => None,
                Err(e) => Some(e.unwrap_or_else(|| tr("Windows cannot find “{}”. Is it written correctly?").replace("{}", &target))),
            }));
        });
    }
    /// It has been started, or this went wrong. Then it is there again to be corrected.
    pub fn ran(&mut self, failed: Option<String>) {
        match failed {
            None => drop(self.st.drafts.remove(&Field::Run)),
            Some(e) => {
                self.show_run();
                self.st.run.failed = e;
                self.dirty |= topic::VIEW;
            }
        }
    }
    pub fn run_browse(&mut self) {
        let link = self.link.clone();
        self.close(false);
        util::thread("browse", move || link.send(Msg::RunFile(crate::explorer::choose_one(""))));
    }
    pub fn run_file(&mut self, path: Option<String>) {
        if let Some(p) = path {
            self.run_write(if p.contains(' ') { format!("\"{p}\"") } else { p });
        }
        self.show_run();
    }
}
