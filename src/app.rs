use crate::{
    config::{self, Config, Favorite, TabState},
    icons::Icons,
    mark,
    model::{Column, Filter, Search, title},
    scan::{Scan, Snapshot},
    shell::{self, Job},
    theme,
};
use eframe::egui::*;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

pub struct Tab {
    pub id: u64,
    pub state: TabState,
    pub previous: Vec<PathBuf>,
    pub next: Vec<PathBuf>,
    pub search: Search,
    pub filters: bool,
    pub selected: HashSet<PathBuf>,
    pub cursor: Option<usize>,
    pub anchor: Option<usize>,
    pub snapshot: Snapshot,
    pub scan: Option<Scan>,
    pub animate: f64,
    pub scroll: Option<f32>,
    pub cancelled: bool,
    pub columns: usize,
}

impl Tab {
    fn new(id: u64, state: TabState) -> Self {
        Self {
            id,
            state,
            previous: Vec::new(),
            next: Vec::new(),
            search: Search::default(),
            filters: false,
            selected: HashSet::new(),
            cursor: None,
            anchor: None,
            snapshot: Snapshot::default(),
            scan: None,
            animate: 0.,
            scroll: None,
            cancelled: false,
            columns: 1,
        }
    }

    pub fn select(&mut self, index: usize, ctrl: bool, shift: bool) {
        let Some(entry) = self.snapshot.rows.get(index) else {
            return;
        };
        if !ctrl {
            self.selected.clear();
        }
        if shift {
            let start = self.anchor.unwrap_or(0).min(self.snapshot.rows.len() - 1);
            for e in &self.snapshot.rows[start.min(index)..=start.max(index)] {
                self.selected.insert(e.path.clone());
            }
        } else {
            self.anchor = Some(index);
            if !self.selected.remove(&entry.path) {
                self.selected.insert(entry.path.clone());
            }
        }
        self.cursor = Some(index);
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
    }

    fn path(&mut self, path: PathBuf) {
        self.state.path = path;
        self.search = Search::default();
        self.filters = false;
        self.invalidate();
    }

    fn invalidate(&mut self) {
        self.scan = None;
        self.snapshot = Snapshot::default();
        self.clear_selection();
        self.cancelled = false;
        self.scroll = Some(0.);
    }

    fn start(&mut self, ctx: &Context, hidden: bool) {
        let recursive = self.search.active();
        let root = if recursive && self.search.drive {
            self.state
                .path
                .ancestors()
                .last()
                .unwrap_or(&self.state.path)
                .to_owned()
        } else {
            self.state.path.clone()
        };
        let f = || Filter::new(&self.search, self.state.sort, hidden);
        if let Some(scan) = &mut self.scan
            && scan.recursive == recursive
            && scan.root == root
            && scan.update(f())
        {
            self.clear_selection();
            self.scroll = Some(0.);
            self.snapshot.done = false;
            return;
        }
        self.invalidate();
        match Scan::start(
            ctx.clone(),
            root,
            recursive,
            Filter::new(&self.search, self.state.sort, hidden),
        ) {
            Ok(scan) => self.scan = Some(scan),
            Err(message) => {
                self.snapshot.error = Some(message);
                self.snapshot.done = true;
                self.cancelled = true;
            }
        }
    }

    fn poll(&mut self, now: f64) {
        if let Some(s) = self.scan.as_ref().and_then(Scan::take) {
            if self.snapshot.rows.is_empty() {
                self.animate = now;
            }
            if let Some(i) = self.cursor
                && let Some(old) = self.snapshot.rows.get(i)
            {
                self.cursor = s.rows.iter().position(|e| e.path == old.path);
                self.anchor = self.cursor;
            }
            if s.done && !self.selected.is_empty() {
                if self.selected.len() == 1 {
                    if self.cursor.is_none_or(|i| {
                        s.rows
                            .get(i)
                            .is_none_or(|e| !self.selected.contains(&e.path))
                    }) {
                        self.selected.clear();
                    }
                } else {
                    self.selected = s
                        .rows
                        .iter()
                        .filter(|e| self.selected.contains(&e.path))
                        .map(|e| e.path.clone())
                        .collect();
                }
            }
            self.snapshot = s;
        }
    }
}

pub enum Action {
    Go(PathBuf),
    Back,
    Forward,
    Up,
    Open,
    Refresh,
    Cancel,
    Clear,
    Refilter,
    Sort(Column),
    Grid(bool),
    NewTab(PathBuf),
    Duplicate(usize),
    Switch(usize),
    Close(usize),
    Reorder(usize, usize),
    Add(PathBuf),
    Edit(usize),
    Remove(usize),
    Move(usize, usize),
    Settings,
    Copy(bool),
    Paste,
    Delete,
    Rename,
    Create,
    Properties,
    Transfer(Vec<PathBuf>, PathBuf, bool),
    DragOut,
    Address,
    FocusSearch,
}

pub enum Dialog {
    Folder(PathBuf),
    Rename(PathBuf),
    Favorite(Option<usize>, PathBuf),
    Recycle(Vec<PathBuf>),
    Settings,
}

pub struct Prompt {
    pub dialog: Dialog,
    pub input: String,
    pub error: String,
    pub first: bool,
}

struct Pending {
    rx: Receiver<Result<String, String>>,
    cut: Option<u32>,
}

pub struct Explorer {
    pub prefs: Config,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub drives: Vec<PathBuf>,
    pub icons: Icons,
    pub logo: TextureHandle,
    pub action: Option<Action>,
    pub prompt: Option<Prompt>,
    pub address: Option<String>,
    pub focus_address: bool,
    pub focus_search: bool,
    pub toast: Option<(String, f64)>,
    pub now: f64,
    pub motion_time: f32,
    pub dirty: bool,
    pub reveal_tab: bool,
    pub drop_target: Option<PathBuf>,
    pub cut: Option<(u32, HashSet<PathBuf>)>,
    pending: Option<Pending>,
    serial: u64,
    last_save: f64,
    last_drives: f64,
    close_after_job: bool,
    paste_down: bool,
    next_frame: f64,
}

impl Explorer {
    pub fn new(ctx: &Context) -> Self {
        theme::setup(ctx);
        let (mut prefs, error) = Config::load();
        let mut tabs = prefs
            .tabs
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, state)| Tab::new(i as u64, state))
            .collect::<Vec<_>>();
        let mut active = prefs.active;
        if let Some(arg) = std::env::args_os().nth(1) {
            let arg = PathBuf::from(arg);
            let path = std::path::absolute(&arg).unwrap_or(arg);
            if let Some(i) = tabs.iter().position(|t| t.state.path == path) {
                active = i;
            } else {
                active = tabs.len();
                tabs.push(Tab::new(
                    active as u64,
                    TabState {
                        path,
                        ..TabState::default()
                    },
                ));
            }
        }
        let logo = ctx.load_texture(
            "Caldera",
            ColorImage::from_rgba_unmultiplied([64, 64], &mark::raster(64)),
            TextureOptions::LINEAR,
        );
        let serial = tabs.len() as u64;
        prefs.active = active;
        Self {
            prefs,
            tabs,
            active,
            drives: shell::drives(),
            icons: Icons::new(ctx.clone()),
            logo,
            action: None,
            prompt: None,
            address: None,
            focus_address: false,
            focus_search: false,
            toast: error.map(|e| (e, 8.)),
            now: 0.,
            motion_time: 0.,
            dirty: true,
            reveal_tab: true,
            drop_target: None,
            cut: None,
            pending: None,
            serial,
            last_save: 0.,
            last_drives: 0.,
            close_after_job: false,
            paste_down: false,
            next_frame: 0.,
        }
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn tell(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), self.now + 4.5));
    }

    fn persist(&mut self) {
        if !self.dirty {
            return;
        }
        self.prefs.active = self.active;
        self.prefs.tabs = self.tabs.iter().map(|t| t.state.clone()).collect();
        if let Err(e) = self.prefs.save(&config::location()) {
            self.tell(format!("Could not save preferences · {e}"));
        }
        self.last_save = self.now;
        self.dirty = false;
    }

    fn switch(&mut self, i: usize) {
        self.active = i.min(self.tabs.len() - 1);
        self.address = None;
        self.focus_search = false;
        self.focus_address = false;
        self.tab_mut().animate = self.now;
        self.dirty = true;
        self.reveal_tab = true;
    }

    fn add_tab(&mut self, state: TabState, search: Search, filters: bool) {
        let mut tab = Tab::new(self.serial, state);
        self.serial += 1;
        tab.search = search;
        tab.filters = filters;
        self.tabs.insert(self.active + 1, tab);
        self.switch(self.active + 1);
    }

    pub fn ask(&mut self, dialog: Dialog, input: String) {
        self.prompt = Some(Prompt {
            dialog,
            input,
            error: String::new(),
            first: true,
        });
    }

    pub fn job(&mut self, ctx: &Context, job: Job, cut: Option<u32>) {
        if self.busy() {
            self.tell("Wait for the current file operation to finish");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        match std::thread::Builder::new()
            .name("shell-operation".into())
            .spawn(move || {
                let _ = tx.send(job.run());
                ctx.request_repaint();
            }) {
            Ok(_) => self.pending = Some(Pending { rx, cut }),
            Err(e) => self.tell(e.to_string()),
        }
    }

    fn poll_job(&mut self, ctx: &Context) {
        if let Some(pending) = &self.pending {
            let result = match pending.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err("The operation stopped unexpectedly".into())
                }
            };
            if result.is_ok()
                && let Some(id) = pending.cut
            {
                shell::clear_cut(id);
                self.cut = None;
            }
            self.pending = None;
            self.tell(result.unwrap_or_else(|e| format!("Operation incomplete · {e}")));
            for tab in &mut self.tabs {
                tab.invalidate();
            }
            if self.close_after_job {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn dispatch(&mut self, ctx: &Context, action: Action) {
        use Action::*;
        let paths = || self.tab().selected.iter().cloned().collect::<Vec<_>>();
        let first = || self.tab().selected.iter().next().cloned();
        match action {
            Go(path) => {
                let t = self.tab_mut();
                if path != t.state.path {
                    t.previous.push(t.state.path.clone());
                    t.next.clear();
                }
                t.path(path);
                self.address = None;
                self.dirty = true;
            }
            Back | Forward => {
                let t = self.tab_mut();
                let back = matches!(action, Back);
                if back && t.search.active() {
                    self.dispatch(ctx, Clear);
                    return;
                }
                let (from, to) = if back {
                    (&mut t.previous, &mut t.next)
                } else {
                    (&mut t.next, &mut t.previous)
                };
                if let Some(path) = from.pop() {
                    to.push(t.state.path.clone());
                    t.path(path);
                    self.address = None;
                    self.dirty = true;
                }
            }
            Up => {
                if let Some(parent) = self.tab().state.path.parent() {
                    self.dispatch(ctx, Go(parent.to_owned()));
                }
            }
            Open => {
                if let Some(p) = first() {
                    if self
                        .tab()
                        .snapshot
                        .rows
                        .iter()
                        .any(|e| e.path == p && e.dir)
                    {
                        self.dispatch(ctx, Go(p));
                    } else if let Err(e) = shell::open(&p) {
                        self.tell(e);
                    }
                }
            }
            Refresh => self.tab_mut().invalidate(),
            Cancel => {
                let t = self.tab_mut();
                t.scan = None;
                t.cancelled = true;
                t.snapshot.done = true;
            }
            Clear => {
                let t = self.tab_mut();
                t.search = Search::default();
                t.filters = false;
                t.invalidate();
            }
            Refilter => {
                let hidden = self.prefs.hidden;
                self.tab_mut().start(ctx, hidden);
            }
            Sort(col) => {
                let t = self.tab_mut();
                let s = &mut t.state.sort;
                s.desc = if s.by == col && (!t.search.active() || t.search.ordered) {
                    !s.desc
                } else {
                    col == Column::Modified
                };
                s.by = col;
                t.search.ordered = true;
                self.dirty = true;
                self.dispatch(ctx, Refilter);
            }
            Grid(grid) => {
                self.tab_mut().state.grid = grid;
                self.tab_mut().scroll = Some(0.);
                self.dirty = true;
            }
            NewTab(path) => self.add_tab(
                TabState {
                    path,
                    ..self.tab().state.clone()
                },
                Search::default(),
                false,
            ),
            Duplicate(i) => {
                let t = &self.tabs[i];
                self.add_tab(t.state.clone(), t.search.clone(), t.filters);
            }
            Switch(i) => self.switch(i),
            Close(i) => {
                if self.tabs.len() == 1 {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else {
                    self.tabs.remove(i);
                    self.switch(if i < self.active {
                        self.active - 1
                    } else {
                        self.active
                    });
                }
            }
            Reorder(a, b) => {
                if a >= self.tabs.len() || b >= self.tabs.len() {
                    return;
                }
                let current = self.tab().id;
                let t = self.tabs.remove(a);
                self.tabs.insert(b, t);
                self.switch(self.tabs.iter().position(|t| t.id == current).unwrap_or(0));
            }
            Add(path) => self.ask(Dialog::Favorite(None, path.clone()), title(&path)),
            Edit(i) => {
                let fav = &self.prefs.favorites[i];
                self.ask(
                    Dialog::Favorite(Some(i), fav.path.clone()),
                    fav.name.clone(),
                );
            }
            Remove(i) => {
                self.prefs.favorites.remove(i);
                self.dirty = true;
            }
            Move(a, b) => {
                if a >= self.prefs.favorites.len() || b >= self.prefs.favorites.len() {
                    return;
                }
                let v = self.prefs.favorites.remove(a);
                self.prefs.favorites.insert(b, v);
                self.dirty = true;
            }
            Settings => self.ask(Dialog::Settings, String::new()),
            Copy(cut) => {
                let files = paths();
                if files.is_empty() {
                    return;
                }
                match shell::copy(&files, cut) {
                    Ok(id) => {
                        self.tell(format!(
                            "{} selected for {}",
                            files.len(),
                            if cut { "move" } else { "copy" }
                        ));
                        self.cut = cut.then(|| (id, files.into_iter().collect()));
                    }
                    Err(e) => self.tell(format!("Clipboard unavailable · {e}")),
                }
            }
            Paste => match shell::paste() {
                Ok((items, cut, id)) if !items.is_empty() => self.job(
                    ctx,
                    Job::Transfer(items, self.tab().state.path.clone(), cut),
                    cut.then_some(id),
                ),
                _ => self.tell("No files available to paste"),
            },
            Delete => {
                if !self.tab().selected.is_empty() {
                    self.ask(Dialog::Recycle(paths()), String::new());
                }
            }
            Rename => {
                if let Some(path) = first().filter(|_| self.tab().selected.len() == 1) {
                    self.ask(Dialog::Rename(path.clone()), title(&path));
                }
            }
            Create => self.ask(
                Dialog::Folder(self.tab().state.path.clone()),
                "New folder".into(),
            ),
            Properties => {
                if let Err(e) =
                    shell::properties(&first().unwrap_or_else(|| self.tab().state.path.clone()))
                {
                    self.tell(e);
                }
            }
            Transfer(items, dest, moving) => {
                self.job(ctx, Job::Transfer(items, dest, moving), None)
            }
            DragOut => {
                let files = paths();
                if !files.is_empty() {
                    if let Err(e) = shell::drag_out(&files) {
                        self.tell(e.to_string());
                    }
                    self.tab_mut().invalidate();
                }
            }
            Address => {
                self.address = Some(self.tab().state.path.to_string_lossy().into_owned());
                self.focus_address = true;
            }
            FocusSearch => {
                self.address = None;
                self.focus_search = true;
            }
        }
    }

    pub fn submit(&mut self, ctx: &Context, p: &Prompt) -> Result<(), String> {
        let value = p.input.trim_start();
        match &p.dialog {
            Dialog::Folder(parent) => {
                crate::model::valid_name(value)?;
                self.job(ctx, Job::Folder(parent.join(value)), None);
            }
            Dialog::Rename(path) => {
                crate::model::valid_name(value)?;
                if title(path) != value {
                    self.job(
                        ctx,
                        Job::Rename(path.clone(), path.with_file_name(value)),
                        None,
                    );
                }
            }
            Dialog::Recycle(paths) => self.job(ctx, Job::Recycle(paths.clone()), None),
            Dialog::Favorite(index, path) => {
                if value.trim().is_empty() {
                    return Err("Enter a name".into());
                }
                let fav = Favorite {
                    name: value.trim().into(),
                    path: path.clone(),
                };
                match index {
                    Some(i) => self.prefs.favorites[*i] = fav,
                    None => self.prefs.favorites.push(fav),
                }
                self.dirty = true;
            }
            Dialog::Settings => {}
        }
        Ok(())
    }

    fn shortcuts(&mut self, ctx: &Context) {
        use Action::*;
        if self.prompt.is_some() {
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let down = ctx.input(|i| i.focused && i.modifiers.ctrl) && shell::paste_key();
        let paste = down && !self.paste_down;
        self.paste_down = down;
        let mut select_all = false;
        let mut movement = None;
        let cmd = ctx.input(|i| {
            let key = |k| i.key_pressed(k);
            let ctrl = i.modifiers.ctrl;
            let shift = i.modifiers.shift;
            if ctrl && key(Key::F) {
                return Some(FocusSearch);
            }
            if ctrl && key(Key::L) {
                return Some(Address);
            }
            if ctrl && key(Key::Tab) {
                let n = self.tabs.len();
                return Some(Switch((self.active + if shift { n - 1 } else { 1 }) % n));
            }
            if ctrl && key(Key::T) {
                return Some(NewTab(self.tab().state.path.clone()));
            }
            if ctrl && key(Key::W) {
                return Some(Close(self.active));
            }
            if typing {
                return None;
            }
            if key(Key::F5) {
                return Some(Refresh);
            }
            if key(Key::Escape) {
                if self.tab().search.active() {
                    return Some(Clear);
                }
                if !self.tab().snapshot.done {
                    return Some(Cancel);
                }
                self.tab_mut().clear_selection();
            }
            if key(Key::Backspace)
                || i.pointer.button_clicked(PointerButton::Extra1)
                || i.modifiers.alt && key(Key::ArrowLeft)
            {
                return Some(Back);
            }
            if i.pointer.button_clicked(PointerButton::Extra2)
                || i.modifiers.alt && key(Key::ArrowRight)
            {
                return Some(Forward);
            }
            if i.modifiers.alt && key(Key::ArrowUp) {
                return Some(Up);
            }
            if i.modifiers.alt && key(Key::Enter) {
                return Some(Properties);
            }
            if key(Key::Enter) {
                return Some(Open);
            }
            if key(Key::F2) {
                return Some(Rename);
            }
            if key(Key::Delete) {
                return Some(Delete);
            }
            if ctrl && shift && key(Key::N) {
                return Some(Create);
            }
            if ctrl && key(Key::D) {
                return Some(Duplicate(self.active));
            }
            if ctrl && key(Key::Num1) {
                return Some(Grid(false));
            }
            if ctrl && key(Key::Num2) {
                return Some(Grid(true));
            }
            if ctrl && key(Key::A) {
                select_all = true;
            }
            if ctrl && key(Key::C) || i.events.contains(&Event::Copy) {
                return Some(Copy(false));
            }
            if ctrl && key(Key::X) || i.events.contains(&Event::Cut) {
                return Some(Copy(true));
            }
            if paste || ctrl && key(Key::V) || i.events.iter().any(|e| matches!(e, Event::Paste(_)))
            {
                return Some(Paste);
            }
            let t = self.tab();
            let n = t.snapshot.rows.len();
            if n > 0 {
                let col = t.columns;
                let idx = t.cursor.unwrap_or(0);
                let to = if key(Key::Home) {
                    Some(0)
                } else if key(Key::End) {
                    Some(n - 1)
                } else if key(Key::ArrowDown) {
                    Some(t.cursor.map_or(0, |c| c + col))
                } else if key(Key::ArrowUp) {
                    Some(idx.saturating_sub(col))
                } else if key(Key::ArrowRight) {
                    Some(idx + 1)
                } else if key(Key::ArrowLeft) {
                    Some(idx.saturating_sub(1))
                } else {
                    None
                };
                if let Some(to) = to {
                    movement = Some((to.min(n - 1), shift));
                }
            }
            None
        });
        if select_all {
            let t = self.tab_mut();
            t.selected = t.snapshot.rows.iter().map(|e| e.path.clone()).collect();
        }
        if let Some((to, shift)) = movement {
            let t = self.tab_mut();
            t.select(to, false, shift);
            let y = (to / t.columns) as f32 * if t.state.grid { 116. } else { 42. };
            t.scroll = Some((y - 126.).max(0.));
        }
        if let Some(cmd) = cmd {
            self.dispatch(ctx, cmd);
        }
    }
}

impl eframe::App for Explorer {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);
        if self.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.close_after_job = true;
            self.tell("Caldera will close when the file operation finishes");
        }
        self.poll_job(ctx);
        if self.now - self.last_drives > 8. {
            self.drives = shell::drives();
            self.last_drives = self.now;
        }
        if let Some((id, _)) = &self.cut
            && *id != shell::current_sequence()
        {
            self.cut = None;
        }
        self.shortcuts(ctx);
        let hidden = self.prefs.hidden;
        let now = self.now;
        let t = self.tab_mut();
        if t.scan.is_none() && !t.cancelled {
            t.start(ctx, hidden);
        }
        t.poll(now);
        self.icons.collect(ctx);
        let moving = self.prefs.motion
            && ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        if moving {
            let (dt, predicted) =
                ctx.input(|i| (i.unstable_dt.min(0.05), f64::from(i.predicted_dt)));
            self.motion_time += dt;
            let frame = 1. / 60.;
            if self.next_frame <= self.now + 0.0005 {
                self.next_frame += frame;
                if self.next_frame <= self.now {
                    self.next_frame = self.now + frame;
                }
            }
            ctx.request_repaint_after(Duration::from_secs_f64(
                predicted + self.next_frame - self.now,
            ));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|(_, until)| *until < self.now)
        {
            self.toast = None;
        }
        self.drop_target = None;
        self.draw(ctx);
        if self.prompt.is_none() {
            let files = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !files.is_empty() {
                let dest = self
                    .drop_target
                    .take()
                    .unwrap_or_else(|| self.tab().state.path.clone());
                self.action = Some(Action::Transfer(files, dest, false));
            }
        }
        if let Some(action) = self.action.take() {
            self.dispatch(ctx, action);
            ctx.request_repaint();
        }
        if self.dirty && self.now - self.last_save > 0.6 {
            self.persist();
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn load(ctx: &Context) -> Explorer {
        let mut app = Explorer::new(ctx);
        let state = TabState {
            path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
            ..Default::default()
        };
        app.tabs = vec![Tab::new(0, state)];
        app.active = 0;
        app.prefs.motion = false;
        app.tab_mut().start(ctx, true);
        let start = Instant::now();
        while !app.tab().snapshot.done {
            app.tab_mut().poll(0.);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
        app
    }

    fn frame(ctx: &Context, app: &mut Explorer, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180., 754.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw(ctx));
        if let Some(action) = app.action.take() {
            app.dispatch(ctx, action);
        }
    }

    fn click(ctx: &Context, app: &mut Explorer, pos: Pos2) {
        frame(ctx, app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }

    #[test]
    fn pointer_selection_and_view_switch() {
        let ctx = Context::default();
        let mut app = load(&ctx);
        frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(355., 245.));
        assert_eq!(app.tab().selected.len(), 1);
        assert!(
            app.tab()
                .selected
                .contains(&app.tab().snapshot.rows[0].path)
        );
        click(&ctx, &mut app, pos2(1100., 149.));
        assert!(app.tab().state.grid);
        click(&ctx, &mut app, pos2(836., 90.));
        assert!(app.address.is_some());
    }

    #[test]
    fn history_tabs_and_sort() {
        use Action::*;
        let ctx = Context::default();
        let mut app = load(&ctx);
        let initial = app.tab().state.path.clone();
        app.dispatch(&ctx, Sort(Column::Size));
        app.dispatch(&ctx, Duplicate(0));
        assert_eq!(app.active, 1);
        assert_eq!(app.tab().state.sort.by, Column::Size);
        app.dispatch(&ctx, Up);
        assert_eq!(app.tab().state.path, initial.parent().expect("parent"));
        app.dispatch(&ctx, Back);
        assert_eq!(app.tab().state.path, initial);
        app.dispatch(&ctx, Forward);
        app.dispatch(&ctx, Reorder(0, 1));
        assert_eq!(app.active, 0);
        app.dispatch(&ctx, Close(0));
        assert_eq!(app.tab().state.path, initial);
    }
}
