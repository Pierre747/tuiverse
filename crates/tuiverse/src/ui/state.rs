//! State of the interface and reaction to keys. No terminal access.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap},
    path::PathBuf,
};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tuiverse_core::{
    adapter::{Checked, Operation, Plan},
    catalog::{Category, Entry},
    model::{AppId, Application, Confidence, Interface, ManagerId, Repository},
    store::{Announced, AppChoices, Launch, Profile, Updates, Upstream, collection_names},
};

use super::{input::Input, keys::Keymap};
use crate::{
    engine::{Engine, Hit},
    lang::{Lang, Text, category, pair, t},
    launch::Request,
    report,
};

pub struct Item {
    pub app: Application,
    /// Last known answer about the package of the first copy.
    pub update: Option<Checked>,
    pub description: String,
    /// Commands and packages: fuzzy search, in each one separately.
    names: Vec<String>,
    /// Everything else, in lowercase: search by whole words or parts of them.
    details: String,
    pub last_launch: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Apps,
    Favorites,
    Updates,
    /// Not a filter on the inventory: applications of the catalog.
    Catalog,
    /// Not a filter on the inventory: packages found in the repositories.
    Online,
    Recent,
    Outside,
    Hidden,
    All,
}

impl Filter {
    pub const LIST: [Self; 9] = [
        Self::Apps,
        Self::Favorites,
        Self::Updates,
        Self::Catalog,
        Self::Online,
        Self::Recent,
        Self::Outside,
        Self::Hidden,
        Self::All,
    ];

    pub fn label(self) -> Text {
        match self {
            Self::Apps => Text::FilterApps,
            Self::Favorites => Text::FilterFavorites,
            Self::Updates => Text::FilterUpdates,
            Self::Catalog => Text::FilterCatalog,
            Self::Online => Text::FilterOnline,
            Self::Recent => Text::FilterRecent,
            Self::Outside => Text::FilterOutside,
            Self::Hidden => Text::FilterHidden,
            Self::All => Text::FilterAll,
        }
    }

    pub fn accepts(self, i: &Item) -> bool {
        let terminal = i.app.classification.interface.is_terminal_ui();
        match self {
            Self::Hidden => i.app.hidden,
            Self::All => true,
            Self::Catalog | Self::Online => false,
            _ if i.app.hidden => false,
            Self::Apps => terminal,
            Self::Favorites => i.app.favorite,
            Self::Updates => i.update.as_ref().is_some_and(|c| c.available.is_some()),
            Self::Recent => i.last_launch.is_some(),
            Self::Outside => terminal && !matches!(i.app.id, AppId::Catalog(_)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Recent,
    Category,
    Installed,
    Size,
}

impl Sort {
    const LIST: [Self; 5] = [
        Self::Name,
        Self::Recent,
        Self::Category,
        Self::Installed,
        Self::Size,
    ];

    pub fn label(self) -> Text {
        match self {
            Self::Name => Text::SortName,
            Self::Recent => Text::SortRecent,
            Self::Category => Text::SortCategory,
            Self::Installed => Text::SortInstalled,
            Self::Size => Text::SortSize,
        }
    }
}

/// Launch with choices: which copy, which arguments, where.
#[derive(Debug, Clone)]
pub struct Form {
    pub id: AppId,
    pub programs: Vec<PathBuf>,
    pub program: usize,
    pub profiles: Vec<Profile>,
    /// 0: none, else index in `profiles` plus one.
    pub profile: usize,
    pub args: Input,
    pub dir: Input,
    pub env: Input,
    /// Name to save the profile under.
    pub name: Input,
    /// Profile, program, arguments, directory, variables, name.
    pub field: usize,
    /// Or good news about a profile.
    pub error: Option<Text>,
}

#[derive(Debug, Clone)]
pub enum Popup {
    /// First line shown.
    Help(u16),
    Classify(AppId, usize),
    Launch(Form),
    /// Text of a note, or names of collections.
    Edit(AppId, Edited, Input),
    /// Label and value.
    Dashboard(Vec<(String, String)>),
    /// `None`: which package is not known yet.
    Preparing(Option<Operation>),
    /// First line shown.
    Confirm(Box<Plan>, u16),
}

pub const TYPES: [Option<Interface>; 5] = [
    None,
    Some(Interface::Tui),
    Some(Interface::Hybrid),
    Some(Interface::Cli),
    Some(Interface::Gui),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edited {
    Note,
    Collections,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Favorite(bool),
    Hidden(bool),
    Interface(Option<Interface>),
    Note(String),
    Collections(BTreeSet<String>),
    SaveProfile(Profile),
    DeleteProfile(String),
}

impl Change {
    pub fn apply(&self, c: &mut AppChoices) {
        match self {
            Self::Favorite(on) => c.favorite = *on,
            Self::Hidden(on) => c.hidden = *on,
            Self::Interface(i) => c.interface = *i,
            Self::Note(text) => c.note.clone_from(text),
            Self::Collections(names) => c.collections.clone_from(names),
            Self::SaveProfile(p) => c.save_profile(p.clone()),
            Self::DeleteProfile(name) => c.profiles.retain(|p| p.name != *name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    Suspend,
    Rescan,
    Change(AppId, Change),
    Run(AppId, Request),
    /// Asks the repositories, on the network.
    Search(String),
    CheckUpdates,
    Dashboard,
    Plan(Operation),
    /// Prepares the installation of an application of the catalog.
    PlanEntry(String),
    /// Asks a project for its latest version, on the network.
    Upstream(String),
    Perform(Box<Plan>),
}

/// An application of the catalog, installed or not.
pub struct Listed {
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub symbol: Category,
    pub description: String,
    /// Shown when it is not installed.
    pub fields: Vec<(String, String)>,
    names: Vec<String>,
    details: String,
}

/// Search in the repositories.
#[derive(Default)]
pub struct Online {
    pub query: Input,
    /// Query that `hits` answers.
    pub asked: Option<String>,
    pub hits: Vec<Hit>,
    pub running: bool,
}

pub struct State {
    pub lang: Lang,
    /// Manager that updates the whole system. Empty: there is none.
    pub system: ManagerId,
    pub items: Vec<Item>,
    history: HashMap<String, u64>,
    /// Indexes in `items`, in display order.
    pub visible: Vec<usize>,
    /// Index in `visible`.
    pub cursor: usize,
    pub filter: Filter,
    pub sort: Sort,
    pub query: Input,
    /// Keys go to the search field.
    pub searching: bool,
    /// Keys scroll the details; on a narrow terminal, they replace the list.
    pub reading: bool,
    pub detail_scroll: u16,
    pub popup: Option<Popup>,
    pub message: Option<String>,
    pub scanning: bool,
    pub checking: bool,
    /// A project was asked for its version.
    pub asking: bool,
    pub updates: Updates,
    /// What the user chose, by application id.
    pub choices: BTreeMap<String, AppChoices>,
    pub keys: Keymap,
    pub online: Online,
    pub catalog: Vec<Listed>,
    /// Indexes in `catalog`, in display order.
    pub listed: Vec<usize>,
    pub upstream: Upstream,
    /// Height of the list, set by the view.
    pub page: usize,
}

impl State {
    pub fn new(lang: Lang, history: Vec<Launch>, updates: Updates) -> Self {
        Self {
            lang,
            system: ManagerId(String::new()),
            items: Vec::new(),
            history: history.into_iter().map(|l| (l.id, l.at)).collect(),
            visible: Vec::new(),
            cursor: 0,
            filter: Filter::Apps,
            sort: Sort::Name,
            query: Input::default(),
            searching: false,
            reading: false,
            detail_scroll: 0,
            popup: None,
            message: None,
            scanning: false,
            checking: false,
            asking: false,
            updates,
            choices: BTreeMap::new(),
            keys: Keymap::default(),
            online: Online::default(),
            catalog: Vec::new(),
            listed: Vec::new(),
            upstream: Upstream::default(),
            page: 10,
        }
    }

    pub fn set_catalog(&mut self, engine: &Engine) {
        let listed = |e: &Entry| Listed {
            id: e.id.clone(),
            name: e.name.clone(),
            category: category(engine.lang, e.categories[0]),
            symbol: e.categories[0],
            description: engine.entry_description(e).to_owned(),
            fields: report::entry(engine, e, None).0,
            names: e.commands.clone(),
            details: engine.search_text(e),
        };
        self.catalog = engine.catalog.entries().iter().map(listed).collect();
        self.catalog.sort_by_key(|l| l.name.to_lowercase());
        self.upstream = Upstream::load(&engine.dirs);
    }

    pub fn answered(&mut self, id: String, answer: Result<Announced, String>) {
        match answer {
            Ok(a) => {
                self.message = Some(pair(
                    self.lang,
                    t(self.lang, Text::UpstreamVersion),
                    report::announced(self.lang, &a),
                ));
                self.upstream.0.insert(id, a);
            }
            Err(e) => self.message = Some(e.replace('\n', " ")),
        }
    }

    pub fn set_apps(&mut self, apps: Vec<Application>, engine: &Engine) {
        let selected = self.selected_id();
        self.items = apps
            .into_iter()
            .map(|app| {
                let description = engine.description(&app).unwrap_or_default().to_owned();
                let extra = match &app.id {
                    AppId::Catalog(id) => engine.catalog.get(id),
                    _ => None,
                };
                let extra = extra
                    .into_iter()
                    .flat_map(|e| e.tags.iter().cloned().chain(e.language.clone()));
                Item::new(app, description, extra, &self.history, &self.updates)
            })
            .collect();
        self.refresh(selected);
    }

    pub fn set_updates(&mut self, updates: Updates) {
        for i in &mut self.items {
            i.update = i.app.package().and_then(|p| updates.of(p)).cloned();
        }
        self.updates = updates;
        self.refresh_same();
    }

    pub fn set_hits(&mut self, hits: Vec<Hit>) {
        self.online.hits = hits;
        self.online.running = false;
        if self.filter == Filter::Online {
            self.go(0);
        }
    }

    pub fn selected_hit(&self) -> Option<&Hit> {
        self.online
            .hits
            .get(self.cursor)
            .filter(|_| self.filter == Filter::Online)
    }

    /// Lines in the current view.
    pub fn count(&self) -> usize {
        match self.filter {
            Filter::Online => self.online.hits.len(),
            Filter::Catalog => self.listed.len(),
            _ => self.visible.len(),
        }
    }

    pub fn query(&self) -> &Input {
        match self.filter {
            Filter::Online => &self.online.query,
            _ => &self.query,
        }
    }

    /// Installed application under the cursor.
    pub fn selected(&self) -> Option<&Item> {
        match self.filter {
            Filter::Online => None,
            Filter::Catalog => self.installed(self.selected_entry()?),
            _ => self.visible.get(self.cursor).map(|&i| &self.items[i]),
        }
    }

    pub fn selected_entry(&self) -> Option<&Listed> {
        let i = self.listed.get(self.cursor);
        i.filter(|_| self.filter == Filter::Catalog)
            .map(|&i| &self.catalog[i])
    }

    pub fn installed(&self, l: &Listed) -> Option<&Item> {
        let same = |i: &&Item| matches!(&i.app.id, AppId::Catalog(id) if *id == l.id);
        self.items.iter().find(same)
    }

    /// Of the line under the cursor, installed or not.
    pub fn selected_id(&self) -> Option<AppId> {
        match self.selected_entry() {
            Some(l) => Some(AppId::Catalog(l.id.clone())),
            None => self.selected().map(|i| i.app.id.clone()),
        }
    }

    /// A choice was saved: show it without waiting for a scan.
    pub fn apply(&mut self, id: &AppId, change: Change) {
        change.apply(self.choices.entry(id.to_string()).or_default());
        if let Some(i) = self.items.iter_mut().find(|i| i.app.id == *id) {
            match change {
                Change::Favorite(on) => i.app.favorite = on,
                Change::Hidden(on) => i.app.hidden = on,
                Change::Interface(Some(interface)) => {
                    i.app.classification.interface = interface;
                    i.app.classification.confidence = Confidence::Manual;
                }
                _ => {}
            }
        }
        self.refresh(Some(id.clone()));
    }

    pub fn launched(&mut self, launch: &Launch) {
        self.history.insert(launch.id.clone(), launch.at);
        let item = self
            .items
            .iter_mut()
            .find(|i| i.app.id.to_string() == launch.id);
        if let Some(i) = item {
            i.last_launch = Some(launch.at);
            let id = i.app.id.clone();
            self.refresh(Some(id));
        }
    }

    pub fn paste(&mut self, text: &str) -> Action {
        match &mut self.popup {
            Some(Popup::Launch(f)) => {
                if let Some(input) = f.input() {
                    input.paste(text);
                }
            }
            Some(Popup::Edit(_, _, input)) => input.paste(text),
            None if self.searching && self.filter == Filter::Online => {
                self.online.query.paste(text);
            }
            None if self.searching => {
                self.query.paste(text);
                self.refresh(None);
            }
            // Elsewhere, every character would be a command.
            _ => {}
        }
        Action::None
    }

    pub fn key(&mut self, key: KeyEvent) -> Action {
        self.message = None;
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') => return Action::Quit,
                KeyCode::Char('z') => return Action::Suspend,
                _ => {}
            }
        }
        match self.popup.take() {
            Some(popup) => self.popup_key(popup, key),
            None if self.searching => self.search_key(key),
            None => self.list_key(key),
        }
    }

    fn list_key(&mut self, mut key: KeyEvent) -> Action {
        if let KeyCode::Char(c) = key.code {
            match self.keys.command(c) {
                Some(usual) => key.code = KeyCode::Char(usual),
                None => return Action::None,
            }
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Action::None;
        }
        match key.code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Char('?') => self.popup = Some(Popup::Help(0)),
            KeyCode::Char('/') => {
                self.searching = true;
                self.reading = false;
            }
            KeyCode::Char('j') | KeyCode::Down if self.reading => self.detail_scroll += 1,
            KeyCode::Char('k') | KeyCode::Up if self.reading => {
                self.detail_scroll = self.detail_scroll.saturating_sub(1);
            }
            KeyCode::Char('g') => self.go(0),
            KeyCode::Char('G') => self.go(usize::MAX),
            KeyCode::Char('l') | KeyCode::Right => self.reading = self.count() > 0,
            KeyCode::Char('h') | KeyCode::Left => self.reading = false,
            KeyCode::Esc => {
                if self.reading {
                    self.reading = false;
                } else if !self.query.0.is_empty() {
                    self.query.0.clear();
                    self.refresh_same();
                }
            }
            KeyCode::Char('s') => {
                // Two of them make sense for what may not be installed.
                let list = match self.filter {
                    Filter::Catalog => &[Sort::Name, Sort::Category][..],
                    _ => &Sort::LIST[..],
                };
                let i = list.iter().position(|s| *s == self.sort);
                self.sort = list[i.map_or(0, |i| i + 1) % list.len()];
                self.refresh_same();
            }
            KeyCode::Char('r') => return Action::Rescan,
            KeyCode::Char('v') => return Action::CheckUpdates,
            KeyCode::Char('i') => return self.install(),
            KeyCode::Char('u') => return self.prepare(self.upgrade(true)),
            KeyCode::Char('d') => return self.remove(),
            KeyCode::Char('U') => {
                if let Some(AppId::Catalog(id)) = self.selected_id() {
                    return Action::Upstream(id);
                }
                self.message = Some(t(self.lang, Text::NoRepository).into());
            }
            KeyCode::Char('f') => {
                return self.change(|a| Change::Favorite(!a.favorite));
            }
            KeyCode::Char('x') => return self.change(|a| Change::Hidden(!a.hidden)),
            KeyCode::Char('c') => {
                self.popup = self
                    .selected()
                    .map(|i| Popup::Classify(i.app.id.clone(), 0));
            }
            KeyCode::Char('a') => {
                self.popup = self
                    .selected()
                    .map(|i| Form::popup(i, self.chosen(&i.app.id)));
            }
            KeyCode::Char('n') => self.edit(Edited::Note),
            KeyCode::Char('t') => self.edit(Edited::Collections),
            KeyCode::Char('D') => return Action::Dashboard,
            KeyCode::Enter if self.filter == Filter::Online => {
                self.reading = self.count() > 0;
            }
            KeyCode::Enter => return self.launch(),
            _ => self.move_key(key),
        }
        Action::None
    }

    fn search_key(&mut self, key: KeyEvent) -> Action {
        if self.filter == Filter::Online {
            match key.code {
                KeyCode::Esc => self.searching = false,
                KeyCode::Enter => {
                    let text = self.online.query.0.trim().to_owned();
                    if !text.is_empty() {
                        self.searching = false;
                        return Action::Search(text);
                    }
                }
                _ if self.online.query.key(key) => {}
                _ => self.move_key(key),
            }
            return Action::None;
        }
        match key.code {
            // First keep the results, then forget them.
            KeyCode::Esc => self.searching = false,
            KeyCode::Enter => {
                self.searching = false;
                return self.launch();
            }
            _ if self.query.key(key) => self.refresh(None),
            _ => self.move_key(key),
        }
        Action::None
    }

    fn move_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => self.go(self.cursor + 1),
            KeyCode::Char('k') | KeyCode::Up => self.go(self.cursor.saturating_sub(1)),
            KeyCode::PageDown => self.go(self.cursor + self.page),
            KeyCode::PageUp => self.go(self.cursor.saturating_sub(self.page)),
            KeyCode::Home => self.go(0),
            KeyCode::End => self.go(usize::MAX),
            KeyCode::Tab => self.turn(1),
            KeyCode::BackTab => self.turn(Filter::LIST.len() - 1),
            _ => {}
        }
    }

    fn popup_key(&mut self, popup: Popup, key: KeyEvent) -> Action {
        // `self.popup` was emptied: closing is the default.
        match popup {
            Popup::Dashboard(_) => Action::None,
            Popup::Help(scroll) => {
                let scroll = match key.code {
                    KeyCode::Char('j') | KeyCode::Down => scroll.saturating_add(1),
                    KeyCode::Char('k') | KeyCode::Up => scroll.saturating_sub(1),
                    KeyCode::PageDown => scroll.saturating_add(10),
                    KeyCode::PageUp => scroll.saturating_sub(10),
                    _ => return Action::None,
                };
                self.popup = Some(Popup::Help(scroll));
                Action::None
            }
            Popup::Edit(id, what, mut input) => {
                match key.code {
                    KeyCode::Esc => return Action::None,
                    KeyCode::Enter => {
                        let change = match what {
                            Edited::Note => Change::Note(input.0.trim().to_owned()),
                            Edited::Collections => Change::Collections(collection_names(&input.0)),
                        };
                        return Action::Change(id, change);
                    }
                    _ => input.key(key),
                };
                self.popup = Some(Popup::Edit(id, what, input));
                Action::None
            }
            // Other keys wait, so that none answers the question to come.
            Popup::Preparing(operation) => {
                if key.code != KeyCode::Esc {
                    self.popup = Some(Popup::Preparing(operation));
                }
                Action::None
            }
            Popup::Confirm(plan, scroll) => {
                let scroll = match key.code {
                    KeyCode::Char('y' | 'o') => return Action::Perform(plan),
                    KeyCode::Esc | KeyCode::Char('n' | 'q') => return Action::None,
                    KeyCode::Tab => match &plan.alternative {
                        Some(other) => return self.prepare(other.clone()),
                        None => scroll,
                    },
                    KeyCode::Char('j') | KeyCode::Down => scroll.saturating_add(1),
                    KeyCode::Char('k') | KeyCode::Up => scroll.saturating_sub(1),
                    KeyCode::PageDown => scroll.saturating_add(10),
                    KeyCode::PageUp => scroll.saturating_sub(10),
                    _ => scroll,
                };
                self.popup = Some(Popup::Confirm(plan, scroll));
                Action::None
            }
            Popup::Classify(id, i) => {
                let n = TYPES.len();
                let i = match key.code {
                    KeyCode::Char('j') | KeyCode::Down | KeyCode::Tab => (i + 1) % n,
                    KeyCode::Char('k') | KeyCode::Up | KeyCode::BackTab => (i + n - 1) % n,
                    KeyCode::Enter => return Action::Change(id, Change::Interface(TYPES[i])),
                    KeyCode::Esc | KeyCode::Char('q') => return Action::None,
                    _ => i,
                };
                self.popup = Some(Popup::Classify(id, i));
                Action::None
            }
            Popup::Launch(mut form) => {
                form.error = None;
                let n = form.programs.len();
                match key.code {
                    KeyCode::Esc => return Action::None,
                    KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        return self.save_profile(form);
                    }
                    KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        return self.delete_profile(form);
                    }
                    KeyCode::Tab | KeyCode::Down => form.field = (form.field + 1) % Form::FIELDS,
                    KeyCode::BackTab | KeyCode::Up => {
                        form.field = (form.field + Form::FIELDS - 1) % Form::FIELDS;
                    }
                    KeyCode::Right | KeyCode::Char('l') if form.field == 0 => form.turn(1),
                    KeyCode::Left | KeyCode::Char('h') if form.field == 0 => {
                        form.turn(form.profiles.len());
                    }
                    KeyCode::Right | KeyCode::Char('l') if form.field == 1 => {
                        form.program = (form.program + 1) % n;
                    }
                    KeyCode::Left | KeyCode::Char('h') if form.field == 1 => {
                        form.program = (form.program + n - 1) % n;
                    }
                    KeyCode::Enter => match form.request() {
                        Ok(request) => return Action::Run(form.id, request),
                        Err(e) => form.error = Some(e),
                    },
                    _ => {
                        if let Some(input) = form.input() {
                            input.key(key);
                        }
                    }
                }
                self.popup = Some(Popup::Launch(form));
                Action::None
            }
        }
    }

    pub fn chosen(&self, id: &AppId) -> Option<&AppChoices> {
        self.choices.get(&id.to_string())
    }

    fn edit(&mut self, what: Edited) {
        let Some(item) = self.selected() else { return };
        let id = item.app.id.clone();
        let old = self.chosen(&id).map(|c| match what {
            Edited::Note => c.note.clone(),
            Edited::Collections => {
                let names: Vec<&str> = c.collections.iter().map(String::as_str).collect();
                names.join(", ")
            }
        });
        self.popup = Some(Popup::Edit(id, what, Input(old.unwrap_or_default())));
    }

    /// The form stays open: the profile can be launched right away.
    fn save_profile(&mut self, mut form: Form) -> Action {
        let name = form.name.0.trim().to_owned();
        form.error = match form.request() {
            _ if name.is_empty() => Some(Text::NameNeeded),
            Err(e) => Some(e),
            Ok(_) => None,
        };
        if form.error.is_some() {
            self.popup = Some(Popup::Launch(form));
            return Action::None;
        }
        let profile = Profile {
            name: name.clone(),
            args: form.args.0.clone(),
            dir: form.dir.0.trim().to_owned(),
            env: form.env.0.clone(),
        };
        form.profiles.retain(|p| p.name != name);
        form.profiles.push(profile.clone());
        form.profile = form.profiles.len();
        form.error = Some(Text::ProfileSaved);
        let id = form.id.clone();
        self.popup = Some(Popup::Launch(form));
        Action::Change(id, Change::SaveProfile(profile))
    }

    fn delete_profile(&mut self, mut form: Form) -> Action {
        let action = match form.profile.checked_sub(1) {
            Some(i) => {
                let gone = form.profiles.remove(i);
                form.profile = 0;
                form.name.0.clear();
                form.error = Some(Text::ProfileDeleted);
                Action::Change(form.id.clone(), Change::DeleteProfile(gone.name))
            }
            None => Action::None,
        };
        self.popup = Some(Popup::Launch(form));
        action
    }

    fn prepare(&mut self, operation: Operation) -> Action {
        self.popup = Some(Popup::Preparing(Some(operation.clone())));
        Action::Plan(operation)
    }

    /// Answer to [`Action::Plan`], ignored if it was given up meanwhile.
    pub fn planned(&mut self, result: Result<Plan, String>) {
        if !matches!(self.popup, Some(Popup::Preparing(_))) {
            return;
        }
        self.popup = None;
        match result {
            Ok(plan) => self.popup = Some(Popup::Confirm(Box::new(plan), 0)),
            Err(e) => self.message = Some(e.replace('\n', " ")),
        }
    }

    /// Keeps the search results right without asking the network again.
    pub fn performed(&mut self, plan: &Plan) {
        for h in &mut self.online.hits {
            if h.found.manager != *plan.operation.manager() {
                continue;
            }
            if let Some(c) = plan.changes.iter().find(|c| c.name == h.found.name) {
                h.found.installed = c.to.clone();
            }
        }
    }

    fn install(&mut self) -> Action {
        if let Some(h) = self.selected_hit() {
            let f = &h.found;
            return self.prepare(Operation::install(&f.manager, &f.repository, &f.name));
        }
        if let (None, Some(l)) = (self.selected(), self.selected_entry()) {
            let id = l.id.clone();
            self.popup = Some(Popup::Preparing(None));
            return Action::PlanEntry(id);
        }
        let Some(p) = self.selected().and_then(|i| i.app.package()) else {
            return Action::None;
        };
        let arch = p.manager.0 == "pacman";
        if arch && p.repository != Repository::Foreign {
            self.message = Some(t(self.lang, Text::UpgradeInstead).into());
            return Action::None;
        }
        // The AUR would build the same version again.
        if arch && !self.updates.has_update(p) {
            self.message = Some(t(self.lang, Text::NoUpdateKnown).into());
            return Action::None;
        }
        self.prepare(Operation::Upgrade {
            manager: p.manager.clone(),
            name: Some(p.name.clone()),
            aur: true,
        })
    }

    fn upgrade(&self, aur: bool) -> Operation {
        Operation::Upgrade {
            manager: self.system.clone(),
            name: None,
            aur,
        }
    }

    fn remove(&mut self) -> Action {
        let package = match (self.selected_hit(), self.selected()) {
            (Some(h), _) if h.found.installed.is_some() => {
                Some((h.found.manager.clone(), h.found.name.clone()))
            }
            (None, Some(i)) if self.filter != Filter::Online => {
                i.app.package().map(|p| (p.manager.clone(), p.name.clone()))
            }
            _ if self.count() == 0 || self.selected_entry().is_some() => return Action::None,
            _ => None,
        };
        match package {
            Some((manager, name)) => self.prepare(Operation::Remove {
                manager,
                name,
                unneeded: false,
            }),
            None => {
                self.message = Some(t(self.lang, Text::NotFromPackage).into());
                Action::None
            }
        }
    }

    fn launch(&mut self) -> Action {
        let Some(item) = self.selected() else {
            // Not installed: there is only something to read.
            self.reading = self.selected_entry().is_some();
            return Action::None;
        };
        if !item.app.classification.interface.is_terminal_ui() {
            // The list of all programs also holds `reboot`: never on a single key.
            self.popup = Some(Form::popup(item, self.chosen(&item.app.id)));
            return Action::None;
        }
        let request = Request::new(item.app.default_executable.clone());
        Action::Run(item.app.id.clone(), request)
    }

    fn change(&self, f: impl Fn(&Application) -> Change) -> Action {
        self.selected().map_or(Action::None, |i| {
            Action::Change(i.app.id.clone(), f(&i.app))
        })
    }

    fn turn(&mut self, by: usize) {
        let list = Filter::LIST;
        let i = list.iter().position(|f| *f == self.filter).unwrap_or(0);
        let old = self.filter;
        // Kept where both views have it.
        let id = self.selected_id();
        self.filter = list[(i + by) % list.len()];
        self.reading = false;
        if [old, self.filter].contains(&Filter::Online) {
            // Its query is another one, and means network access.
            self.searching = false;
            self.go(0);
        }
        self.refresh(id);
    }

    fn go(&mut self, to: usize) {
        self.cursor = to.min(self.count().saturating_sub(1));
        self.detail_scroll = 0;
    }

    fn refresh_same(&mut self) {
        self.refresh(self.selected_id());
    }

    /// Computes the visible list, then selects `id` if it is there. Without
    /// `id`, the best result is selected. An entry that has just left the list
    /// hands the cursor to its neighbour.
    fn refresh(&mut self, id: Option<AppId>) {
        if self.filter == Filter::Online {
            return;
        }
        if self.filter == Filter::Catalog {
            return self.refresh_catalog(id);
        }
        let kept = self.items.iter().enumerate();
        let (query, wanted) = split_collections(&self.query.0);
        let query = query.as_str();
        let kept = kept.filter(|(_, i)| self.filter.accepts(i));
        let kept = kept.filter(|(_, i)| self.is_in(&i.app.id.to_string(), &wanted));
        self.visible = if query.is_empty() {
            let mut v: Vec<usize> = kept.map(|(n, _)| n).collect();
            let sort = match self.filter {
                Filter::Recent => Sort::Recent,
                _ => self.sort,
            };
            // `items` is sorted by name and these sorts keep that order for ties.
            let items = &self.items;
            match sort {
                Sort::Name => {}
                Sort::Recent => v.sort_by_key(|&n| Reverse(items[n].last_launch)),
                Sort::Category => v.sort_by_key(|&n| {
                    let c = items[n].app.categories.first();
                    (c.is_none(), c)
                }),
                Sort::Installed => {
                    v.sort_by_key(|&n| {
                        Reverse(items[n].app.package().and_then(|p| p.installed_at))
                    });
                }
                Sort::Size => v.sort_by_key(|&n| {
                    Reverse(items[n].app.package().and_then(|p| p.installed_size))
                }),
            }
            v
        } else {
            let mut search = Search::new(query);
            let mut scored: Vec<(u32, usize)> = kept
                .filter_map(|(n, i)| {
                    let note = self.chosen(&i.app.id).map(|c| c.note.to_lowercase());
                    let details = format!("{} {}", i.details, note.unwrap_or_default());
                    Some((search.score(&i.app.name, &i.names, &details)?, n))
                })
                .collect();
            scored.sort_by_key(|&(score, n)| (Reverse(score), n));
            scored.into_iter().map(|(_, n)| n).collect()
        };
        let place = |id| {
            let mut all = self.visible.iter();
            all.position(|&n| self.items[n].app.id == id)
        };
        let found = id.map(place);
        self.settle(found);
    }

    fn refresh_catalog(&mut self, id: Option<AppId>) {
        let (query, wanted) = split_collections(&self.query.0);
        let query = query.as_str();
        let all = self.catalog.iter().enumerate();
        let all = all.filter(|(_, l)| self.is_in(&l.id, &wanted));
        self.listed = if query.is_empty() {
            let mut v: Vec<usize> = all.map(|(n, _)| n).collect();
            if self.sort == Sort::Category {
                v.sort_by_key(|&n| self.catalog[n].category);
            }
            v
        } else {
            let mut search = Search::new(query);
            let mut scored: Vec<(u32, usize)> = all
                .filter_map(|(n, l)| Some((search.score(&l.name, &l.names, &l.details)?, n)))
                .collect();
            scored.sort_by_key(|&(score, n)| (Reverse(score), n));
            scored.into_iter().map(|(_, n)| n).collect()
        };
        let place = |id| {
            let mut all = self.listed.iter();
            all.position(|&n| matches!(&id, AppId::Catalog(id) if self.catalog[n].id == *id))
        };
        let found = id.map(place);
        self.settle(found);
    }

    /// Whether an application is in a collection starting like each of `wanted`.
    fn is_in(&self, id: &str, wanted: &[String]) -> bool {
        wanted.iter().all(|w| {
            let mut names = self
                .choices
                .get(id)
                .into_iter()
                .flat_map(|c| &c.collections);
            names.any(|n| n.to_lowercase().starts_with(w.as_str()))
        })
    }

    /// Cursor after the list changed: where the selection went, if there was
    /// one and it is still there.
    fn settle(&mut self, selection: Option<Option<usize>>) {
        match selection {
            None => self.go(0),
            Some(found) => {
                let same = found == Some(self.cursor);
                let scroll = self.detail_scroll;
                self.go(found.unwrap_or(self.cursor));
                if same {
                    self.detail_scroll = scroll;
                }
            }
        }
        self.reading &= self.count() > 0;
    }

    pub fn empty_text(&self) -> &'static str {
        let text = match self.filter {
            Filter::Online if self.online.running => Text::SearchingOnline,
            Filter::Online if self.online.asked.is_none() => Text::EmptyOnline,
            Filter::Online => Text::EmptySearch,
            _ if !self.query.0.trim().is_empty() => Text::EmptySearch,
            _ if self.scanning && self.items.is_empty() => Text::Scanning,
            Filter::Favorites => Text::EmptyFavorites,
            Filter::Recent => Text::EmptyRecent,
            Filter::Updates if self.checking => Text::Checking,
            Filter::Updates if self.updates.checked_at.is_empty() => Text::NeverChecked,
            Filter::Updates => Text::NoUpdateKnown,
            _ => Text::NoneFound,
        };
        t(self.lang, text)
    }
}

impl Item {
    fn new(
        app: Application,
        description: String,
        extra: impl Iterator<Item = String>,
        history: &HashMap<String, u64>,
        updates: &Updates,
    ) -> Self {
        let mut names: Vec<String> = app.executables().map(|e| e.command.clone()).collect();
        let mut details = vec![description.clone()];
        for p in app.installations.iter().filter_map(|i| i.package.as_ref()) {
            names.push(p.name.clone());
            details.push(p.manager.0.clone());
            details.extend(p.description.clone());
        }
        names.sort();
        names.dedup();
        details.extend(app.categories.iter().cloned());
        details.extend(extra);
        Self {
            update: app.package().and_then(|p| updates.of(p)).cloned(),
            last_launch: history.get(&app.id.to_string()).copied(),
            names,
            details: details.join(" ").to_lowercase(),
            description,
            app,
        }
    }
}

/// `#work git`: the text to search, then the collections.
fn split_collections(query: &str) -> (String, Vec<String>) {
    let (tags, words): (Vec<&str>, Vec<&str>) =
        query.split_whitespace().partition(|w| w.starts_with('#'));
    let tags = tags.iter().map(|t| t[1..].to_lowercase()).collect();
    (words.join(" "), tags)
}

struct Search {
    matcher: Matcher,
    pattern: Pattern,
    words: Vec<String>,
    buffer: Vec<char>,
}

impl Search {
    fn new(query: &str) -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            pattern: Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart),
            words: query
                .to_lowercase()
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            buffer: Vec::new(),
        }
    }

    /// Names first. Fuzzy search in a sentence would match nearly anything.
    fn score(&mut self, name: &str, names: &[String], details: &str) -> Option<u32> {
        let mut fuzzy = |text: &str| {
            let text = Utf32Str::new(text, &mut self.buffer);
            self.pattern.score(text, &mut self.matcher)
        };
        // Among equals, the shortest name is the closest one.
        let short = 100u32.saturating_sub(name.len() as u32);
        if let Some(s) = fuzzy(name) {
            return Some(1_000_000 + s * 100 + short);
        }
        if let Some(s) = names.iter().filter_map(|n| fuzzy(n)).max() {
            return Some(100_000 + s * 10 + short);
        }
        self.words
            .iter()
            .all(|w| details.contains(w))
            .then_some(short)
    }
}

impl Form {
    pub const FIELDS: usize = 6;

    fn popup(item: &Item, choices: Option<&AppChoices>) -> Popup {
        let mut programs = vec![item.app.default_executable.clone()];
        for e in item.app.executables() {
            if !programs.contains(&e.path) {
                programs.push(e.path.clone());
            }
        }
        let dir = std::env::current_dir().unwrap_or_default();
        Popup::Launch(Self {
            id: item.app.id.clone(),
            programs,
            program: 0,
            profiles: choices.map(|c| c.profiles.clone()).unwrap_or_default(),
            profile: 0,
            args: Input::default(),
            dir: Input(dir.to_string_lossy().into_owned()),
            env: Input::default(),
            name: Input::default(),
            field: 2,
            error: None,
        })
    }

    /// Shows another profile. The first position is "none", and leaves the
    /// fields as they are.
    fn turn(&mut self, by: usize) {
        self.profile = (self.profile + by) % (self.profiles.len() + 1);
        if let Some(p) = self.profile.checked_sub(1).map(|i| &self.profiles[i]) {
            self.args.0.clone_from(&p.args);
            self.dir.0.clone_from(&p.dir);
            self.env.0.clone_from(&p.env);
            self.name.0.clone_from(&p.name);
        }
    }

    pub fn input(&mut self) -> Option<&mut Input> {
        match self.field {
            2 => Some(&mut self.args),
            3 => Some(&mut self.dir),
            4 => Some(&mut self.env),
            5 => Some(&mut self.name),
            _ => None,
        }
    }

    fn request(&self) -> Result<Request, Text> {
        let program = self.programs[self.program].clone();
        Request::new(program).with(&self.args.0, &self.dir.0, &self.env.0)
    }
}

#[cfg(test)]
pub mod tests {
    use tuiverse_core::model::*;

    use super::*;

    fn app(id: AppId, name: &str, interface: Interface) -> Application {
        let path = PathBuf::from("/usr/bin").join(name);
        Application {
            id,
            name: name.into(),
            description: None,
            categories: vec![],
            homepage: None,
            classification: Classification {
                interface,
                confidence: Confidence::Probable,
                evidence: vec![Evidence::AlternateScreen],
            },
            hidden: false,
            favorite: false,
            default_executable: path.clone(),
            installations: vec![Installation {
                package: None,
                executables: vec![Executable {
                    command: name.into(),
                    canonical: path.clone(),
                    path,
                    in_path: true,
                    shadowed_by: None,
                }],
            }],
        }
    }

    pub fn state() -> State {
        let mut s = State::new(
            Lang::Fr,
            vec![Launch {
                at: 1_700_000_000,
                id: "lazygit".into(),
                program: "/usr/bin/lazygit".into(),
            }],
            Updates::default(),
        );
        let catalog = |n: &str| AppId::Catalog(n.into());
        let path = |n: &str| AppId::Path(format!("/usr/bin/{n}").into());
        for (id, name, interface, description) in [
            (
                catalog("btop"),
                "btop",
                Interface::Tui,
                "Moniteur de ressources",
            ),
            (
                catalog("gitui"),
                "gitui",
                Interface::Tui,
                "Interface Git rapide",
            ),
            (
                catalog("lazygit"),
                "lazygit",
                Interface::Tui,
                "Interface simple pour Git",
            ),
            (path("reboot"), "reboot", Interface::Unknown, ""),
            (
                path("watch"),
                "watch",
                Interface::Tui,
                "Répète une commande",
            ),
        ] {
            s.items.push(Item::new(
                app(id, name, interface),
                description.into(),
                std::iter::empty(),
                &s.history,
                &s.updates,
            ));
        }
        for (id, category) in [
            ("btop", "Surveillance"),
            ("zellij", "Utilitaires"),
            ("aerc", "Z"),
        ] {
            s.catalog.push(Listed {
                id: id.into(),
                name: id.into(),
                category,
                symbol: Category::Other,
                description: "Texte".into(),
                fields: vec![("Site".into(), "https://example.org".into())],
                names: vec![],
                details: format!("{id} {category}").to_lowercase(),
            });
        }
        s.catalog.sort_by(|a, b| a.name.cmp(&b.name));
        s.refresh(None);
        s
    }

    pub fn press(s: &mut State, keys: &str) -> Action {
        let mut last = Action::None;
        for c in keys.chars() {
            let code = match c {
                '\n' => KeyCode::Enter,
                '\t' => KeyCode::Tab,
                '\x1b' => KeyCode::Esc,
                '\x08' => KeyCode::Backspace,
                c => KeyCode::Char(c),
            };
            last = s.key(KeyEvent::from(code));
        }
        last
    }

    fn names(s: &State) -> Vec<&str> {
        s.visible
            .iter()
            .map(|&i| s.items[i].app.name.as_str())
            .collect()
    }

    fn program(a: Action) -> String {
        match a {
            Action::Run(_, r) => r.program.display().to_string(),
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn type_a_name_and_press_enter() {
        let mut s = state();
        assert_eq!(names(&s), ["btop", "gitui", "lazygit", "watch"]);
        assert_eq!(program(press(&mut s, "/lzg\n")), "/usr/bin/lazygit");
        // Keys that are commands elsewhere are plain letters here.
        let mut s = state();
        press(&mut s, "/q");
        assert_eq!(s.query.0, "q");
        // Names before descriptions.
        press(&mut s, "\x08git");
        assert_eq!(names(&s), ["gitui", "lazygit"]);
        press(&mut s, "\x08\x08\x08moniteur");
        assert_eq!(names(&s), ["btop"]);
        press(&mut s, "\x1b");
        assert_eq!(names(&s), ["btop"], "first Esc keeps the results");
        press(&mut s, "\x1b");
        assert_eq!(names(&s).len(), 4);
    }

    #[test]
    fn a_match_never_spans_two_names() {
        let mut s = state();
        let names = ["pinentry-gtk", "pinentry"].map(str::to_owned);
        s.items[0].names = names.into();
        press(&mut s, "/git");
        assert_eq!(super::tests::names(&s), ["gitui", "lazygit"]);
    }

    #[test]
    fn an_operation_needs_its_own_confirmation() {
        let mut s = state();
        let Action::Plan(operation) = press(&mut s, "u") else {
            panic!("no plan");
        };
        // Typed before the question appears: not an answer to it.
        assert_eq!(press(&mut s, "yo\n"), Action::None);
        let plan = Plan {
            alternative: Some(s.upgrade(false)),
            operation,
            first: None,
            command: vec!["/usr/bin/pacman".into(), "-Syu".into()],
            changes: vec![],
            notes: vec![],
        };
        s.planned(Ok(plan.clone()));
        assert_eq!(press(&mut s, "\n"), Action::None, "Enter does not confirm");
        assert!(matches!(s.popup, Some(Popup::Confirm(..))));
        assert_eq!(press(&mut s, "y"), Action::Perform(Box::new(plan.clone())));
        // Given up while it was being prepared.
        press(&mut s, "u\x1b");
        s.planned(Ok(plan.clone()));
        assert!(s.popup.is_none());
        press(&mut s, "u");
        s.planned(Ok(plan));
        let other = s.upgrade(false);
        assert_eq!(press(&mut s, "\t"), Action::Plan(other));
        s.planned(Err("no\nway".into()));
        assert_eq!(s.message.as_deref(), Some("no way"));
    }

    #[test]
    fn catalog_view() {
        let mut s = state();
        press(&mut s, "\t\t\t");
        assert_eq!(s.filter, Filter::Catalog);
        let listed = |s: &State| -> Vec<String> {
            let all = s.listed.iter().map(|&i| s.catalog[i].name.clone());
            all.collect()
        };
        assert_eq!(listed(&s), ["aerc", "btop", "zellij"]);
        // Not installed: nothing to launch, hide or remove, but to install.
        assert_eq!(press(&mut s, "k\nhfxd"), Action::None);
        assert!(s.popup.is_none());
        assert_eq!(press(&mut s, "i"), Action::PlanEntry("aerc".into()));
        press(&mut s, "\x1b");
        assert_eq!(press(&mut s, "U"), Action::Upstream("aerc".into()));
        // Installed: the same keys as everywhere.
        assert_eq!(program(press(&mut s, "j\n")), "/usr/bin/btop");
        assert!(matches!(press(&mut s, "d"), Action::None | Action::Plan(_)));
        s.popup = None;
        press(&mut s, "s");
        assert_eq!(s.sort, Sort::Category);
        assert_eq!(listed(&s), ["btop", "zellij", "aerc"]);
        assert_eq!(s.selected_entry().unwrap().name, "btop", "kept");
        press(&mut s, "/util");
        assert_eq!(listed(&s), ["zellij"]);
    }

    #[test]
    fn repositories_never_act_on_the_inventory() {
        let mut s = state();
        press(&mut s, "j\t\t\t\t");
        assert_eq!(s.filter, Filter::Online);
        for key in ["f", "x", "c", "a", "d", "i", "U", "\n"] {
            assert_eq!(press(&mut s, key), Action::None, "{key}");
            assert!(s.popup.is_none(), "{key}");
        }
    }

    #[test]
    fn views() {
        let mut s = state();
        press(&mut s, "\t");
        assert!(names(&s).is_empty());
        press(&mut s, "\t\t\t\t");
        assert_eq!(names(&s), ["lazygit"]);
        press(&mut s, "\t");
        assert_eq!(names(&s), ["watch"]);
        press(&mut s, "\t\t");
        assert_eq!(s.filter, Filter::All);
        assert_eq!(names(&s).len(), 5);
    }

    pub fn hit(name: &str, application: bool) -> Hit {
        Hit {
            found: tuiverse_core::adapter::Found {
                manager: ManagerId("pacman".into()),
                repository: "extra".into(),
                name: name.into(),
                version: "1.0-1".into(),
                description: "Outil".into(),
                installed: None,
                votes: None,
                out_of_date: false,
            },
            application: application.then(|| name.into()),
        }
    }

    #[test]
    fn repositories_are_only_asked_on_enter() {
        let mut s = state();
        press(&mut s, "jj\t\t\t\t");
        assert_eq!((s.filter, s.cursor), (Filter::Online, 0));
        for k in ["f", "x", "c", "a", "\n"] {
            assert_eq!(press(&mut s, k), Action::None, "{k}");
            assert!(s.popup.is_none());
        }
        assert_eq!(press(&mut s, "/\n"), Action::None, "empty query");
        assert_eq!(press(&mut s, "q r"), Action::None, "letters, not commands");
        assert_eq!(press(&mut s, "\n"), Action::Search("q r".into()));
        s.set_hits(vec![hit("a", true), hit("b", false)]);
        press(&mut s, "j");
        assert_eq!(s.selected_hit().unwrap().found.name, "b");
        // A scan that ends does not move the cursor.
        s.refresh(None);
        assert_eq!(s.cursor, 1);
        press(&mut s, "/\t");
        assert!(!s.searching && s.selected_hit().is_none());
        assert_eq!(s.query.0, "", "the two searches are separate");
    }

    #[test]
    fn choices_are_applied_and_the_cursor_stays_close() {
        let mut s = state();
        press(&mut s, "j");
        let Action::Change(id, change) = press(&mut s, "x") else {
            panic!()
        };
        assert_eq!(
            (id.to_string().as_str(), change.clone()),
            ("gitui", Change::Hidden(true))
        );
        s.apply(&id, change);
        assert_eq!(s.selected().unwrap().app.name, "lazygit");
        let Action::Change(id, change) = press(&mut s, "f") else {
            panic!()
        };
        s.apply(&id, change);
        press(&mut s, "\t");
        assert_eq!(names(&s), ["lazygit"]);
        assert_eq!(
            press(&mut s, "cj\n"),
            Action::Change(id, Change::Interface(Some(Interface::Tui)))
        );
    }

    #[test]
    fn a_program_that_is_not_a_tui_asks_first() {
        let mut s = state();
        s.filter = Filter::All;
        s.refresh(None);
        assert_eq!(press(&mut s, "/reboot\n"), Action::None);
        assert!(matches!(s.popup, Some(Popup::Launch(_))));
        press(&mut s, "\x1b");
        assert!(s.popup.is_none());
    }

    #[test]
    fn launch_form() {
        let mut s = state();
        press(&mut s, "a-x 'a b");
        assert_eq!(press(&mut s, "\n"), Action::None);
        let Some(Popup::Launch(f)) = &s.popup else {
            panic!()
        };
        assert!(matches!(f.error, Some(Text::UnclosedQuote)));
        press(&mut s, "'\t");
        s.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        press(&mut s, "/nonexistent");
        assert_eq!(press(&mut s, "\n"), Action::None);
        s.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        let Action::Run(_, r) = press(&mut s, "/\n") else {
            panic!()
        };
        assert_eq!(r.args, ["-x", "a b"]);
        assert_eq!(r.dir, Some("/".into()));
    }

    #[test]
    fn pasted_text_is_never_a_command() {
        let mut s = state();
        assert_eq!(s.paste("q\nx"), Action::None);
        assert_eq!(names(&s).len(), 4);
        press(&mut s, "/");
        s.paste("btop\nq\x1b");
        assert_eq!(s.query.0, "btop");
    }

    #[test]
    fn nothing_selected_is_not_a_crash() {
        let mut s = State::new(Lang::En, vec![], Updates::default());
        for k in [
            "\n", "f", "x", "c", "a", "l", "j", "k", "G", "s", "\t", "/z\n",
        ] {
            assert_eq!(press(&mut s, k), Action::None);
        }
    }
}
