//! State of the interface and reaction to keys. No terminal access.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::{Position, Rect},
};
use tuiverse_core::{
    adapter::{Checked, Operation, Plan},
    catalog::{Category, Entry},
    model::{AppId, Application, Confidence, Evidence, Interface, ManagerId, Package, Repository},
    store::{Announced, AppChoices, Launch, Profile, Updates, Upstream, collection_names},
};

use super::{input::Input, keys::Keymap, motion::Motion};
use crate::{
    copies::Copies,
    engine::{Engine, Hit, Waiting},
    launch::Request,
    own::{self, Own},
    report,
    words::{Text, category, pair, t},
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
pub enum Tab {
    Installed,
    Catalog,
    Updates,
}

impl Tab {
    pub const LIST: [Self; 3] = [Self::Installed, Self::Catalog, Self::Updates];

    pub fn label(self) -> Text {
        match self {
            Self::Installed => Text::TabInstalled,
            Self::Catalog => Text::TabCatalog,
            Self::Updates => Text::TabUpdates,
        }
    }
}

/// Which installed programs the first tab shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Apps,
    Favorites,
    Recent,
    Hidden,
    All,
}

impl Filter {
    pub const LIST: [Self; 5] = [
        Self::Apps,
        Self::Favorites,
        Self::Recent,
        Self::Hidden,
        Self::All,
    ];

    pub fn label(self) -> Text {
        match self {
            Self::Apps => Text::FilterApps,
            Self::Favorites => Text::FilterFavorites,
            Self::Recent => Text::FilterRecent,
            Self::Hidden => Text::FilterHidden,
            Self::All => Text::FilterAll,
        }
    }

    pub fn accepts(self, i: &Item) -> bool {
        match self {
            Self::Hidden => i.app.hidden,
            Self::All => true,
            _ if i.app.hidden => false,
            Self::Apps => i.app.is_certain(),
            Self::Favorites => i.app.favorite,
            Self::Recent => i.last_launch.is_some() && i.app.is_certain(),
        }
    }
}

/// A line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// TUIverse itself, when it has a newer version.
    Own,
    /// Index in `items`.
    App(usize),
    /// Index in `catalog`.
    Listed(usize),
    /// Offers to search what the package managers have, on the network.
    Ask,
    /// Index in `online.hits`.
    Hit(usize),
}

/// What a click means, by place on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Tab(Tab),
    /// Index in `rows`.
    Row(usize),
    Search,
    /// A button: same as this key, whatever the user's own keys are.
    Key(KeyEvent),
    /// Line of a menu.
    Pick(usize),
    /// Outside of an open window.
    Outside,
    /// Scrolls the details instead of the list.
    Details,
    Nothing,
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
    /// Choice of a [`Filter`].
    Show(usize),
    Launch(Form),
    /// Text of a note, or names of collections.
    Edit(AppId, Edited, Input),
    /// Label and value.
    Dashboard(Vec<(String, String)>),
    /// Offers an entry in the menu of the desktop; whether it replaces one.
    /// Whether it copies the program, and over an older one.
    Menu {
        copies: bool,
        replaces: bool,
    },
    /// Offers to download the catalog every day.
    Catalog,
    /// `None`: which package is not known yet.
    Preparing(Option<Operation>),
    /// First line shown.
    Confirm(Box<Plan>, u16),
    /// The same for TUIverse itself.
    Own(Box<Own>),
    /// Offers to delete an old copy of TUIverse.
    Copies(Box<Copies>),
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
    /// Prepares the update of TUIverse itself.
    PrepareOwn,
    UpdateOwn(Box<Own>),
    /// Deletes the old copy of TUIverse, or never asks again.
    Copies(Box<Copies>, bool),
    /// Adds TUIverse to the menu of the desktop, or not.
    Menu(bool),
    /// Downloads the catalog, if the user agreed to it; else asks.
    RefreshCatalog,
    /// Whether to download it every day from now on.
    CatalogUpdates(bool),
}

/// An application of the catalog, installed or not.
pub struct Listed {
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub symbol: Category,
    pub description: String,
    pub homepage: String,
    pub commands: String,
    /// Names, with who offers them.
    pub packages: Vec<String>,
    pub language: String,
    names: Vec<String>,
    details: String,
}

/// Search in the repositories.
#[derive(Default)]
pub struct Online {
    /// Query that `hits` answers.
    pub asked: Option<String>,
    pub hits: Vec<Hit>,
    pub running: bool,
}

pub struct State {
    /// Manager that updates the whole system. Empty: there is none.
    pub system: ManagerId,
    pub items: Vec<Item>,
    history: HashMap<String, u64>,
    /// Where each catalog application is in `items`.
    known: HashMap<String, usize>,
    pub rows: Vec<Row>,
    /// Index in `rows`.
    pub cursor: usize,
    pub tab: Tab,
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
    /// What just succeeded.
    pub success: Option<String>,
    pub scanning: bool,
    pub checking: bool,
    /// Whose answer about updates is still missing.
    pub waiting: Arc<Waiting>,
    /// A project was asked for its version.
    pub asking: bool,
    /// The catalog is being downloaded.
    pub refreshing: bool,
    pub updates: Updates,
    /// What the user chose, by application id.
    pub choices: BTreeMap<String, AppChoices>,
    pub keys: Keymap,
    pub online: Online,
    pub catalog: Vec<Listed>,
    /// Entries that open nothing alone.
    needs_arguments: HashSet<String>,
    /// Commands that open with one more word.
    subcommands: HashMap<String, String>,
    pub upstream: Upstream,
    /// Height of the list and first line shown, set by the view.
    pub page: usize,
    pub top: usize,
    /// Places that can be clicked, set by the view. The last ones are on top.
    pub places: Vec<(Rect, Click)>,
    pub motion: Motion,
}

impl State {
    pub fn new(history: Vec<Launch>, updates: Updates) -> Self {
        Self {
            system: ManagerId(String::new()),
            items: Vec::new(),
            history: history.into_iter().map(|l| (l.id, l.at)).collect(),
            known: HashMap::new(),
            rows: Vec::new(),
            cursor: 0,
            tab: Tab::Installed,
            filter: Filter::Apps,
            sort: Sort::Name,
            query: Input::default(),
            searching: false,
            reading: false,
            detail_scroll: 0,
            popup: None,
            message: None,
            success: None,
            scanning: false,
            checking: false,
            waiting: Arc::default(),
            asking: false,
            refreshing: false,
            updates,
            choices: BTreeMap::new(),
            keys: Keymap::default(),
            online: Online::default(),
            catalog: Vec::new(),
            needs_arguments: HashSet::new(),
            subcommands: HashMap::new(),
            upstream: Upstream::default(),
            page: 10,
            top: 0,
            places: Vec::new(),
            motion: Motion::new(false),
        }
    }

    pub fn set_catalog(&mut self, engine: &Engine) {
        let listed = |e: &Entry| Listed {
            id: e.id.clone(),
            name: e.name.clone(),
            category: category(e.categories[0]),
            symbol: e.categories[0],
            description: e.description.en.clone(),
            homepage: e.homepage.clone(),
            commands: e.commands.join(", "),
            packages: e
                .packages
                .iter()
                .map(|(manager, names)| format!("{} ({manager})", names.join(", ")))
                .collect(),
            language: e.language.clone().unwrap_or_default(),
            names: e.commands.clone(),
            details: engine.search_text(e),
        };
        // Retired applications too: they still open where they are installed.
        let asking = engine.catalog.entries().iter();
        let asking = asking.filter(|e| e.needs_arguments).map(|e| e.id.clone());
        self.needs_arguments = asking.collect();
        let entries = engine.catalog.entries().iter();
        let commands = entries.flat_map(|e| &e.commands).filter_map(|c| {
            let word = engine.catalog.subcommand(c)?;
            Some((c.clone(), word.to_owned()))
        });
        self.subcommands = commands.collect();
        self.catalog = engine.catalog.offered().map(listed).collect();
        self.catalog.sort_by_key(|l| l.name.to_lowercase());
        self.upstream = Upstream::load(&engine.dirs);
    }

    /// The lines of the list point into the catalog: both change together.
    pub fn renew_catalog(&mut self, engine: &Engine) {
        let same = self.selected_id();
        self.set_catalog(engine);
        self.refresh(same);
    }

    pub fn answered(&mut self, id: String, answer: Result<Announced, String>) {
        match answer {
            Ok(a) => {
                self.message = Some(pair(t(Text::UpstreamVersion), report::announced(&a)));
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
        self.index();
        self.refresh(selected);
    }

    fn index(&mut self) {
        let all = self.items.iter().enumerate();
        self.known = all
            .filter_map(|(n, i)| match &i.app.id {
                AppId::Catalog(id) => Some((id.clone(), n)),
                _ => None,
            })
            .collect();
    }

    pub fn set_updates(&mut self, updates: Updates) {
        for i in &mut self.items {
            i.update = i.app.package().and_then(|p| updates.of(p)).cloned();
        }
        self.updates = updates;
        self.refresh_same();
    }

    pub fn set_hits(&mut self, hits: Vec<Hit>) {
        let asking = self.row() == Some(Row::Ask);
        self.online.hits = hits;
        self.online.running = false;
        self.refresh_same();
        // The answer, instead of the question.
        let first = self.rows.iter().position(|r| matches!(r, Row::Hit(_)));
        if let (true, Some(n)) = (asking, first) {
            self.go(n);
        }
    }

    pub fn row(&self) -> Option<Row> {
        self.rows.get(self.cursor).copied()
    }

    pub fn selected_hit(&self) -> Option<&Hit> {
        match self.row()? {
            Row::Hit(n) => self.online.hits.get(n),
            _ => None,
        }
    }

    /// Lines in the current list.
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// A search shows everything, whatever the tab.
    pub fn finding(&self) -> bool {
        !self.query.0.trim().is_empty()
    }

    /// Installed application under the cursor.
    pub fn selected(&self) -> Option<&Item> {
        match self.row()? {
            Row::App(n) => self.items.get(n),
            Row::Listed(n) => self.installed(&self.catalog[n]),
            Row::Ask | Row::Own => None,
            Row::Hit(n) => self.installed_hit(&self.online.hits[n]),
        }
    }

    pub fn selected_entry(&self) -> Option<&Listed> {
        match self.row()? {
            Row::Listed(n) => self.catalog.get(n),
            _ => None,
        }
    }

    pub fn installed(&self, l: &Listed) -> Option<&Item> {
        self.known.get(&l.id).map(|&n| &self.items[n])
    }

    /// The application a package found online already gave.
    fn installed_hit(&self, h: &Hit) -> Option<&Item> {
        h.found.installed.as_ref()?;
        let same = |p: &Package| p.manager == h.found.manager && p.name == h.found.name;
        let mut all = self.items.iter();
        all.find(|i| i.app.package().is_some_and(same))
    }

    /// Terminal applications with an update that can be installed.
    pub fn updatable(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| Self::has_update(i))
    }

    fn has_update(i: &Item) -> bool {
        Filter::Apps.accepts(i) && i.newer().is_some()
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
        self.success = None;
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
                None if matches!(c, '1'..='3') => {}
                None => return Action::None,
            }
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Action::None;
        }
        self.command(key)
    }

    /// `key` is the usual one, not that of the user.
    fn command(&mut self, key: KeyEvent) -> Action {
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
            KeyCode::Char('l') => self.reading = self.count() > 0,
            KeyCode::Char('h') => self.reading = false,
            KeyCode::Left if self.reading => self.reading = false,
            KeyCode::Right => self.turn(1),
            KeyCode::Left => self.turn(Tab::LIST.len() - 1),
            KeyCode::Char('1') => self.open(Tab::Installed),
            KeyCode::Char('2') => self.open(Tab::Catalog),
            KeyCode::Char('3') => self.open(Tab::Updates),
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
                let list = match self.tab {
                    Tab::Catalog => &[Sort::Name, Sort::Category][..],
                    _ => &Sort::LIST[..],
                };
                let i = list.iter().position(|s| *s == self.sort);
                self.sort = list[i.map_or(0, |i| i + 1) % list.len()];
                self.refresh_same();
            }
            KeyCode::Char('r') if self.tab == Tab::Catalog => return Action::RefreshCatalog,
            KeyCode::Char('r') => return Action::Rescan,
            KeyCode::Char('v') => return Action::CheckUpdates,
            KeyCode::Char('i') => return self.install(),
            KeyCode::Char('u') => return self.update(),
            KeyCode::Char('U') => return self.prepare(self.upgrade(true)),
            KeyCode::Char('d') | KeyCode::Delete => return self.remove(),
            KeyCode::Char('o') => {
                let now = Filter::LIST.iter().position(|f| *f == self.filter);
                self.popup = Some(Popup::Show(now.unwrap_or(0)));
            }
            KeyCode::Char('p') => {
                if let Some(AppId::Catalog(id)) = self.selected_id() {
                    return Action::Upstream(id);
                }
                self.message = Some(t(Text::NoRepository).into());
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
                self.popup = self.selected().map(|i| self.form(i));
            }
            KeyCode::Char('n') => self.edit(Edited::Note),
            KeyCode::Char('t') => self.edit(Edited::Collections),
            KeyCode::Char('D') => return Action::Dashboard,
            KeyCode::Enter => return self.launch(),
            _ => self.move_key(key),
        }
        Action::None
    }

    fn search_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            // First keep the results, then forget them.
            KeyCode::Esc => self.searching = false,
            KeyCode::Enter => {
                self.searching = false;
                return self.launch();
            }
            KeyCode::Delete => return self.remove(),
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
            KeyCode::BackTab => self.turn(Tab::LIST.len() - 1),
            _ => {}
        }
    }

    fn popup_key(&mut self, popup: Popup, key: KeyEvent) -> Action {
        // `self.popup` was emptied: closing is the default.
        match popup {
            Popup::Dashboard(_) => Action::None,
            Popup::Menu { copies, replaces } => match key.code {
                KeyCode::Enter | KeyCode::Char('y') => Action::Menu(true),
                KeyCode::Esc | KeyCode::Char('n' | 'q') => Action::Menu(false),
                _ => {
                    self.popup = Some(Popup::Menu { copies, replaces });
                    Action::None
                }
            },
            Popup::Own(own) => match key.code {
                KeyCode::Enter | KeyCode::Char('y') => Action::UpdateOwn(own),
                KeyCode::Esc | KeyCode::Char('n' | 'q') => Action::None,
                _ => {
                    self.popup = Some(Popup::Own(own));
                    Action::None
                }
            },
            Popup::Copies(c) => match key.code {
                KeyCode::Char('y') if c.deletable => Action::Copies(c, true),
                KeyCode::Enter if !c.deletable => Action::Copies(c, false),
                KeyCode::Esc | KeyCode::Char('n' | 'q') => Action::Copies(c, false),
                _ => {
                    self.popup = Some(Popup::Copies(c));
                    Action::None
                }
            },
            Popup::Catalog => match key.code {
                KeyCode::Enter | KeyCode::Char('y') => Action::CatalogUpdates(true),
                KeyCode::Esc | KeyCode::Char('n' | 'q') => Action::CatalogUpdates(false),
                _ => {
                    self.popup = Some(Popup::Catalog);
                    Action::None
                }
            },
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
                    KeyCode::Char('y') => return Action::Perform(plan),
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
            Popup::Show(i) => {
                let n = Filter::LIST.len();
                let i = match key.code {
                    KeyCode::Char('j') | KeyCode::Down | KeyCode::Tab => (i + 1) % n,
                    KeyCode::Char('k') | KeyCode::Up | KeyCode::BackTab => (i + n - 1) % n,
                    KeyCode::Enter => {
                        self.filter = Filter::LIST[i];
                        self.open(Tab::Installed);
                        return Action::None;
                    }
                    KeyCode::Esc | KeyCode::Char('q' | 'o') => return Action::None,
                    _ => i,
                };
                self.popup = Some(Popup::Show(i));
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

    /// Good news to show, once back from the package manager.
    pub fn succeeded(&mut self, plan: &Plan) {
        self.success = Some(match &plan.operation {
            Operation::Install { packages, .. } => {
                let names: Vec<&str> = packages.iter().map(|p| p.name.as_str()).collect();
                format!("{} {}", t(Text::DoneInstall), names.join(", "))
            }
            Operation::Upgrade { name, .. } => match name {
                Some(name) => format!("{} {name}", t(Text::DoneUpdate)),
                None => t(Text::DoneUpdate).to_owned(),
            },
            Operation::Remove { name, .. } => format!("{} {name}", t(Text::DoneRemove)),
        });
        self.motion.touch();
        self.motion.cheered = Some(self.motion.time);
    }

    fn install(&mut self) -> Action {
        match self.row() {
            Some(Row::Ask) => return self.ask(),
            Some(Row::Own) => return Action::PrepareOwn,
            _ => {}
        }
        let there = self
            .selected_hit()
            .is_some_and(|h| h.found.installed.is_some());
        if there || self.selected().is_some() {
            self.message = Some(t(Text::AlreadyThere).into());
            return Action::None;
        }
        if let Some(h) = self.selected_hit() {
            let f = &h.found;
            return self.prepare(Operation::install(&f.manager, &f.repository, &f.name));
        }
        if let Some(l) = self.selected_entry() {
            let id = l.id.clone();
            self.popup = Some(Popup::Preparing(None));
            return Action::PlanEntry(id);
        }
        Action::None
    }

    /// Asks the package managers, on the network.
    fn ask(&mut self) -> Action {
        let (text, _) = split_collections(&self.query.0);
        if text.is_empty() || self.online.running {
            return Action::None;
        }
        self.online.asked = Some(text.clone());
        self.online.hits.clear();
        self.online.running = true;
        self.refresh_same();
        Action::Search(text)
    }

    /// The selected application alone where that is possible, else the system.
    fn update(&mut self) -> Action {
        if self.row() == Some(Row::Own) {
            return Action::PrepareOwn;
        }
        let Some(item) = self.selected() else {
            if self.count() == 0 {
                return self.prepare(self.upgrade(true));
            }
            self.message = Some(t(Text::NotInstalledYet).into());
            return Action::None;
        };
        let Some(p) = item.app.package() else {
            self.message = Some(t(Text::NotFromPackage).into());
            return Action::None;
        };
        let arch = p.manager.0 == "pacman";
        if arch && p.repository != Repository::Foreign {
            return self.prepare(self.upgrade(true));
        }
        // The AUR would build the same version again.
        if arch && !self.updates.has_update(p) {
            self.message = Some(t(Text::NoUpdateForThis).into());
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
            (_, Some(i)) => i.app.package().map(|p| (p.manager.clone(), p.name.clone())),
            _ if self.count() == 0 => return Action::None,
            _ => {
                self.message = Some(t(Text::NotInstalledYet).into());
                return Action::None;
            }
        };
        match package {
            Some((manager, name)) => self.prepare(Operation::Remove {
                manager,
                name,
                unneeded: false,
            }),
            None => {
                self.message = Some(t(Text::NotFromPackage).into());
                Action::None
            }
        }
    }

    /// Word to add to the default program of an application, to open it.
    fn subcommand(&self, item: &Item) -> Option<&String> {
        let command = item.app.default_executable.file_name()?.to_str()?;
        self.subcommands.get(command)
    }

    fn form(&self, item: &Item) -> Popup {
        let mut popup = Form::popup(item, self.chosen(&item.app.id));
        if let (Popup::Launch(form), Some(word)) = (&mut popup, self.subcommand(item)) {
            form.args = Input(word.clone());
        }
        popup
    }

    fn launch(&mut self) -> Action {
        let Some(item) = self.selected() else {
            // Not here yet: Enter offers to install it.
            return self.install();
        };
        if !item.app.is_certain() {
            // The list of all programs also holds `reboot`: never on a single key.
            self.popup = Some(self.form(item));
            return Action::None;
        }
        let mut evidence = item.app.classification.evidence.iter();
        let known = evidence.find_map(|e| match e {
            Evidence::CatalogMatch(id) | Evidence::CatalogCommandName(id) => Some(id),
            _ => None,
        });
        if known.is_some_and(|id| self.needs_arguments.contains(id)) {
            let mut popup = self.form(item);
            if let Popup::Launch(form) = &mut popup {
                form.field = 2;
                form.error = Some(Text::NeedsArguments);
            }
            self.popup = Some(popup);
            return Action::None;
        }
        let mut request = Request::new(item.app.default_executable.clone());
        request.args.extend(self.subcommand(item).map(Into::into));
        Action::Run(item.app.id.clone(), request)
    }

    fn change(&self, f: impl Fn(&Application) -> Change) -> Action {
        self.selected().map_or(Action::None, |i| {
            Action::Change(i.app.id.clone(), f(&i.app))
        })
    }

    fn turn(&mut self, by: usize) {
        let list = Tab::LIST;
        let i = list.iter().position(|t| *t == self.tab).unwrap_or(0);
        self.open(list[(i + by) % list.len()]);
    }

    /// Shows a tab, without the search.
    fn open(&mut self, tab: Tab) {
        self.tab = tab;
        self.query.0.clear();
        self.searching = false;
        self.reading = false;
        self.motion.entered = self.motion.time;
        self.refresh(None);
    }

    pub fn mouse(&mut self, event: MouseEvent) -> Action {
        let at = Position::new(event.column, event.row);
        let mut places = self.places.iter().rev();
        let place = places.find(|(r, _)| r.contains(at));
        let click = place.map_or(Click::Nothing, |(_, c)| c.clone());
        let wheel = match event.kind {
            MouseEventKind::ScrollDown => KeyCode::Down,
            MouseEventKind::ScrollUp => KeyCode::Up,
            MouseEventKind::Down(MouseButton::Left) => return self.click(click),
            _ => return Action::None,
        };
        if self.popup.is_some() {
            // Fields and menus: a wheel there is most likely an accident.
            if matches!(self.popup, Some(Popup::Help(_) | Popup::Confirm(..))) {
                return self.key(KeyEvent::from(wheel));
            }
            return Action::None;
        }
        match (click, wheel) {
            (Click::Details, KeyCode::Down) => self.detail_scroll += 1,
            (Click::Details, _) => self.detail_scroll = self.detail_scroll.saturating_sub(1),
            (_, key) => self.move_key(KeyEvent::from(key)),
        }
        Action::None
    }

    fn click(&mut self, click: Click) -> Action {
        self.message = None;
        self.success = None;
        match click {
            Click::Tab(tab) => self.open(tab),
            Click::Row(n) => self.go(n),
            Click::Search => {
                self.searching = true;
                self.reading = false;
            }
            Click::Key(key) => {
                return match self.popup.take() {
                    Some(popup) => self.popup_key(popup, key),
                    None => self.command(key),
                };
            }
            Click::Pick(n) => {
                let popup = match self.popup.take() {
                    Some(Popup::Show(_)) => Popup::Show(n),
                    Some(Popup::Classify(id, _)) => Popup::Classify(id, n),
                    other => {
                        self.popup = other;
                        return Action::None;
                    }
                };
                return self.popup_key(popup, KeyEvent::from(KeyCode::Enter));
            }
            // What was typed is not thrown away by a click.
            Click::Outside
                if !matches!(
                    self.popup,
                    Some(
                        Popup::Launch(_)
                            | Popup::Edit(..)
                            | Popup::Menu { .. }
                            | Popup::Catalog
                            | Popup::Copies(_)
                    )
                ) =>
            {
                self.popup = None;
            }
            Click::Outside | Click::Details | Click::Nothing => {}
        }
        Action::None
    }

    fn go(&mut self, to: usize) {
        self.cursor = to.min(self.count().saturating_sub(1));
        self.detail_scroll = 0;
    }

    fn refresh_same(&mut self) {
        self.refresh(self.selected_id());
    }

    /// Computes the list, then selects `id` if it is there. Without `id`, the
    /// best result is selected. An entry that has just left the list hands the
    /// cursor to its neighbor.
    fn refresh(&mut self, id: Option<AppId>) {
        let before = self.row();
        let (query, wanted) = split_collections(&self.query.0);
        self.rows = if self.finding() {
            self.found(&query, &wanted)
        } else if self.tab == Tab::Catalog {
            let mut all: Vec<usize> = (0..self.catalog.len()).collect();
            if self.sort == Sort::Category {
                all.sort_by_key(|&n| self.catalog[n].category);
            }
            all.into_iter().map(Row::Listed).collect()
        } else {
            let own = self.own_update().filter(|_| self.tab == Tab::Updates);
            let own = own.map(|_| Row::Own).into_iter();
            own.chain(self.sorted().into_iter().map(Row::App)).collect()
        };
        let selection = match (before, id) {
            // They have no identifier.
            (Some(row @ (Row::Ask | Row::Hit(_))), None) if self.finding() && !self.searching => {
                Some(self.rows.iter().position(|r| *r == row))
            }
            (_, None) => None,
            (_, Some(id)) => {
                let same = |r: &Row| match (*r, &id) {
                    (Row::App(n), _) => self.items[n].app.id == id,
                    (Row::Listed(n), AppId::Catalog(id)) => self.catalog[n].id == *id,
                    _ => false,
                };
                Some(self.rows.iter().position(same))
            }
        };
        self.settle(selection);
    }

    /// The newer version of TUIverse itself.
    pub fn own_update(&self) -> Option<&str> {
        let release = self.updates.tuiverse.as_ref();
        let release = release.filter(|r| r.is_newer(own::VERSION));
        release.map(|r| r.version.as_str())
    }

    /// From which version to which.
    pub fn own_change(&self) -> String {
        format!(
            "{} → {}",
            own::VERSION,
            self.own_update().unwrap_or_default()
        )
    }

    /// Installed applications of the current tab.
    fn sorted(&self) -> Vec<usize> {
        let updates = self.tab == Tab::Updates;
        let kept = self.items.iter().enumerate();
        let kept = kept.filter(|(_, i)| match updates {
            true => Self::has_update(i),
            false => self.filter.accepts(i),
        });
        let mut v: Vec<usize> = kept.map(|(n, _)| n).collect();
        let sort = match self.filter {
            Filter::Recent if !updates => Sort::Recent,
            _ => self.sort,
        };
        // `items` is sorted by name and these sorts keep that order for ties.
        let items = &self.items;
        let package = |n: usize| items[n].app.package();
        match sort {
            Sort::Name => {}
            Sort::Recent => v.sort_by_key(|&n| Reverse(items[n].last_launch)),
            Sort::Category => v.sort_by_key(|&n| {
                let c = items[n].app.categories.first();
                (c.is_none(), c)
            }),
            Sort::Installed => {
                v.sort_by_key(|&n| Reverse(package(n).and_then(|p| p.installed_at)));
            }
            Sort::Size => {
                v.sort_by_key(|&n| Reverse(package(n).and_then(|p| p.installed_size)));
            }
        }
        v
    }

    /// Everything that matches: what is installed, what the catalog offers, then
    /// what the package managers answered.
    fn found(&self, query: &str, wanted: &[String]) -> Vec<Row> {
        // A narrower list than usual is searched alone.
        let filter = match self.tab {
            Tab::Installed => self.filter,
            _ => Filter::Apps,
        };
        let mut search = Search::new(query);
        let mut scored = Vec::new();
        for (n, i) in self.items.iter().enumerate() {
            let id = i.app.id.to_string();
            if !filter.accepts(i) || !self.is_in(&id, wanted) {
                continue;
            }
            let note = self.choices.get(&id).map(|c| c.note.to_lowercase());
            let details = format!("{} {}", i.details, note.unwrap_or_default());
            if let Some((rank, score)) = search.score(&i.app.name, &i.names, &details) {
                scored.push(((rank, false, Reverse(score)), Row::App(n)));
            }
        }
        let everything = matches!(filter, Filter::Apps | Filter::All);
        for (n, l) in self.catalog.iter().enumerate() {
            if !everything || self.known.contains_key(&l.id) || !self.is_in(&l.id, wanted) {
                continue;
            }
            if let Some((rank, score)) = search.score(&l.name, &l.names, &l.details) {
                scored.push(((rank, true, Reverse(score)), Row::Listed(n)));
            }
        }
        scored.sort_by_key(|(key, _)| *key);
        let mut rows: Vec<Row> = scored.into_iter().map(|(_, row)| row).collect();
        if !query.is_empty() && everything {
            rows.push(Row::Ask);
            if self.online.asked.as_deref() == Some(query) {
                rows.extend((0..self.online.hits.len()).map(Row::Hit));
            }
        }
        rows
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
        t(match (self.tab, self.filter) {
            _ if self.finding() => Text::EmptySearch,
            _ if self.scanning && self.items.is_empty() => Text::Scanning,
            (Tab::Updates, _) if self.checking => Text::Checking,
            (Tab::Updates, _) if self.updates.checked_at.is_empty() => Text::NeverChecked,
            (Tab::Updates, _) => Text::NoUpdateKnown,
            (Tab::Installed, Filter::Favorites) => Text::EmptyFavorites,
            (Tab::Installed, Filter::Recent) => Text::EmptyRecent,
            _ => Text::NoneFound,
        })
    }
}

impl Item {
    /// The version an update would bring.
    pub fn newer(&self) -> Option<&str> {
        let c = self.update.as_ref().filter(|c| !c.ignored)?;
        c.available.as_deref()
    }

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

    /// Where it matches, best first, and how well.
    ///
    /// Names first. Fuzzy search in a sentence would match nearly anything.
    fn score(&mut self, name: &str, names: &[String], details: &str) -> Option<(u8, u32)> {
        let mut fuzzy = |text: &str| {
            let text = Utf32Str::new(text, &mut self.buffer);
            self.pattern.score(text, &mut self.matcher)
        };
        // Among equals, the shortest name is the closest one.
        let short = 100u32.saturating_sub(name.len() as u32);
        if let Some(s) = fuzzy(name) {
            return Some((0, s * 100 + short));
        }
        if let Some(s) = names.iter().filter_map(|n| fuzzy(n)).max() {
            return Some((1, s * 10 + short));
        }
        self.words
            .iter()
            .all(|w| details.contains(w))
            .then_some((2, short))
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
                confidence: Confidence::Confirmed,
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
            (catalog("btop"), "btop", Interface::Tui, "Resource monitor"),
            (
                catalog("gitui"),
                "gitui",
                Interface::Tui,
                "Fast Git interface",
            ),
            (
                catalog("lazygit"),
                "lazygit",
                Interface::Tui,
                "Simple interface for Git",
            ),
            (path("reboot"), "reboot", Interface::Unknown, ""),
            (path("watch"), "watch", Interface::Tui, "Repeats a command"),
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
            ("btop", "Monitoring"),
            ("zellij", "Utilities"),
            ("aerc", "Z"),
        ] {
            s.catalog.push(Listed {
                id: id.into(),
                name: id.into(),
                category,
                symbol: Category::Other,
                description: "Text".into(),
                homepage: "https://example.org".into(),
                commands: id.into(),
                packages: vec![format!("{id} (pacman)")],
                language: String::new(),
                names: vec![],
                details: format!("{id} {category}").to_lowercase(),
            });
        }
        s.catalog.sort_by(|a, b| a.name.cmp(&b.name));
        s.index();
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

    /// Lines of the list; the offer to search online is `?`.
    fn names(s: &State) -> Vec<&str> {
        s.rows
            .iter()
            .map(|r| match *r {
                Row::App(n) => s.items[n].app.name.as_str(),
                Row::Listed(n) => s.catalog[n].name.as_str(),
                Row::Ask => "?",
                Row::Own => "TUIverse",
                Row::Hit(n) => s.online.hits[n].found.name.as_str(),
            })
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
        assert_eq!(names(&s), ["gitui", "lazygit", "?"]);
        press(&mut s, "\x08\x08\x08monitor");
        assert_eq!(names(&s), ["btop", "?"]);
        press(&mut s, "\x1b");
        assert_eq!(names(&s), ["btop", "?"], "first Esc keeps the results");
        press(&mut s, "\x1b");
        assert_eq!(names(&s).len(), 4);
    }

    #[test]
    fn only_what_was_checked_is_an_app() {
        let mut s = state();
        s.items[0].app.classification.confidence = Confidence::Probable;
        s.refresh(None);
        assert_eq!(names(&s), ["gitui", "lazygit", "watch"]);
        press(&mut s, "/btop");
        assert_eq!(names(&s), ["?"], "nor in a search");
        press(&mut s, "\x1b\x1b");
        s.filter = Filter::All;
        s.refresh(None);
        assert_eq!(names(&s)[0], "btop");
        // It may be a command that does something at once: asks first.
        assert!(matches!(press(&mut s, "\n"), Action::None) && s.popup.is_some());
        // The user knows better.
        press(&mut s, "\x1b");
        let id = s.items[0].app.id.clone();
        s.apply(&id, Change::Interface(Some(Interface::Tui)));
        s.filter = Filter::Apps;
        s.refresh(None);
        assert_eq!(names(&s), ["btop", "gitui", "lazygit", "watch"]);
    }

    #[test]
    fn asks_what_to_open_first() {
        let mut s = state();
        let known = Evidence::CatalogMatch("zellij".into());
        s.items[2].app.classification.evidence = vec![known];
        s.needs_arguments.insert("zellij".into());
        press(&mut s, "jj");
        assert!(matches!(press(&mut s, "\n"), Action::None));
        let Action::Run(_, r) = press(&mut s, "a.csv\n") else {
            panic!("not opened");
        };
        assert_eq!(r.args, ["a.csv"]);
    }

    #[test]
    fn opens_with_the_word_it_needs() {
        let mut s = state();
        s.subcommands.insert("btop".into(), "tui".into());
        let Action::Run(_, r) = press(&mut s, "\n") else {
            panic!("not opened");
        };
        assert_eq!(r.args, ["tui"]);
        // It can be seen, and changed.
        press(&mut s, "a");
        let Some(Popup::Launch(form)) = &s.popup else {
            panic!("no form");
        };
        assert_eq!(form.args.0, "tui");
    }

    #[test]
    fn a_match_never_spans_two_names() {
        let mut s = state();
        let names = ["pinentry-gtk", "pinentry"].map(str::to_owned);
        s.items[0].names = names.into();
        press(&mut s, "/git");
        assert_eq!(super::tests::names(&s), ["gitui", "lazygit", "?"]);
    }

    #[test]
    fn an_operation_needs_its_own_confirmation() {
        let mut s = state();
        let Action::Plan(operation) = press(&mut s, "U") else {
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
        press(&mut s, "U\x1b");
        s.planned(Ok(plan.clone()));
        assert!(s.popup.is_none());
        press(&mut s, "U");
        s.planned(Ok(plan));
        let other = s.upgrade(false);
        assert_eq!(press(&mut s, "\t"), Action::Plan(other));
        s.planned(Err("no\nway".into()));
        assert_eq!(s.message.as_deref(), Some("no way"));
    }

    #[test]
    fn catalog_tab() {
        let mut s = state();
        press(&mut s, "2");
        assert_eq!(s.tab, Tab::Catalog);
        assert_eq!(names(&s), ["aerc", "btop", "zellij"]);
        // Not installed: nothing to hide or remove, but to install.
        assert_eq!(press(&mut s, "kfxdu"), Action::None);
        assert!(s.popup.is_none());
        assert_eq!(press(&mut s, "i"), Action::PlanEntry("aerc".into()));
        press(&mut s, "\x1b");
        assert_eq!(press(&mut s, "\n"), Action::PlanEntry("aerc".into()));
        press(&mut s, "\x1b");
        assert_eq!(press(&mut s, "p"), Action::Upstream("aerc".into()));
        // Installed: the same keys as everywhere.
        assert_eq!(program(press(&mut s, "j\n")), "/usr/bin/btop");
        assert_eq!(press(&mut s, "i"), Action::None);
        assert!(s.message.is_some(), "already there");
        press(&mut s, "s");
        assert_eq!(s.sort, Sort::Category);
        assert_eq!(names(&s), ["btop", "zellij", "aerc"]);
        assert_eq!(s.selected_entry().unwrap().name, "btop", "kept");
    }

    #[test]
    fn search_covers_what_is_installed_and_what_is_not() {
        let mut s = state();
        // `btop` is in the catalog too: once is enough.
        press(&mut s, "/t");
        let all = names(&s);
        assert_eq!(all.iter().filter(|n| **n == "btop").count(), 1);
        press(&mut s, "\x08zel");
        assert_eq!(names(&s), ["zellij", "?"]);
        assert_eq!(press(&mut s, "\n"), Action::PlanEntry("zellij".into()));
        press(&mut s, "\x1b\x1b");
        assert_eq!(names(&s).len(), 4, "search is over");
        // Changing tab ends it as well.
        press(&mut s, "/zel\t");
        assert_eq!(
            (s.tab, s.finding(), s.searching),
            (Tab::Catalog, false, false)
        );
    }

    #[test]
    fn tabs_and_views() {
        let mut s = state();
        press(&mut s, "3");
        assert!(names(&s).is_empty());
        s.items[2].update = Some(Checked {
            installed: "1".into(),
            available: Some("2".into()),
            ignored: false,
        });
        press(&mut s, "13");
        assert_eq!(names(&s), ["lazygit"]);
        // Held back by the user: nothing to do about it here.
        s.items[2].update.as_mut().unwrap().ignored = true;
        press(&mut s, "\t");
        assert_eq!(s.tab, Tab::Installed);
        press(&mut s, "3");
        assert!(names(&s).is_empty());
        // The menu goes back to the installed programs.
        press(&mut s, "ojj\n");
        assert_eq!((s.tab, s.filter), (Tab::Installed, Filter::Recent));
        assert_eq!(names(&s), ["lazygit"]);
        press(&mut s, "/btop");
        assert!(names(&s).is_empty(), "searches in the chosen view");
        press(&mut s, "\x1b\x1bojj\n");
        assert_eq!(s.filter, Filter::All);
        assert_eq!(names(&s).len(), 5);
    }

    #[test]
    fn mouse() {
        let mut s = state();
        let at = |kind, column| MouseEvent {
            kind,
            column,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        let click =
            |s: &mut State, column| s.mouse(at(MouseEventKind::Down(MouseButton::Left), column));
        let place = |x| Rect::new(x, 0, 1, 1);
        s.places = vec![
            (place(0), Click::Tab(Tab::Catalog)),
            (place(1), Click::Row(2)),
            (place(2), Click::Key(KeyEvent::from(KeyCode::Char('i')))),
            (place(3), Click::Outside),
            (place(4), Click::Search),
        ];
        // A button works whatever the keys are.
        let keys = [("install".to_owned(), 'I')].into();
        s.keys = Keymap::new(&keys).unwrap();
        assert_eq!(click(&mut s, 0), Action::None);
        click(&mut s, 1);
        assert_eq!(s.selected_entry().unwrap().name, "zellij");
        assert_eq!(click(&mut s, 2), Action::PlanEntry("zellij".into()));
        click(&mut s, 3);
        assert!(s.popup.is_none(), "a click outside gives up");
        s.mouse(at(MouseEventKind::ScrollUp, 9));
        assert_eq!(s.selected_entry().unwrap().name, "btop");
        assert_eq!(click(&mut s, 9), Action::None, "nothing there");
        click(&mut s, 4);
        assert!(s.searching);
        // What was typed is kept.
        press(&mut s, "\x1bn");
        s.click(Click::Outside);
        assert!(matches!(s.popup, Some(Popup::Edit(..))));
    }

    pub fn hit(name: &str, application: bool) -> Hit {
        Hit {
            found: tuiverse_core::adapter::Found {
                manager: ManagerId("pacman".into()),
                repository: "extra".into(),
                name: name.into(),
                version: "1.0-1".into(),
                description: "Tool".into(),
                installed: None,
                votes: None,
                out_of_date: false,
            },
            application: application.then(|| name.into()),
        }
    }

    #[test]
    fn repositories_are_only_asked_on_demand() {
        let mut s = state();
        assert_eq!(press(&mut s, "/q r"), Action::None, "letters, not commands");
        assert_eq!(names(&s), ["?"]);
        assert_eq!(press(&mut s, "\n"), Action::Search("q r".into()));
        assert_eq!(press(&mut s, "\n"), Action::None, "already asked");
        s.set_hits(vec![hit("a", true), hit("b", false)]);
        assert_eq!(names(&s), ["?", "a", "b"]);
        assert_eq!(s.selected_hit().unwrap().found.name, "a");
        press(&mut s, "j");
        // A scan that ends does not move the cursor.
        s.refresh_same();
        assert_eq!(s.selected_hit().unwrap().found.name, "b");
        // Nothing there acts on the inventory.
        for k in ["f", "x", "c", "a", "d", "u", "p"] {
            assert_eq!(press(&mut s, k), Action::None, "{k}");
            assert!(s.popup.is_none(), "{k}");
        }
        assert!(matches!(
            press(&mut s, "\n"),
            Action::Plan(Operation::Install { .. })
        ));
        press(&mut s, "\x1b");
        // Another question: these answers are not about it.
        press(&mut s, "/s");
        assert_eq!(names(&s), ["?"]);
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
        press(&mut s, "oj\n");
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
    fn a_newer_tuiverse_comes_first() {
        let mut s = state();
        let release = |version: &str| {
            let mut updates = Updates::default();
            updates.tuiverse = Some(tuiverse_core::store::Release {
                version: version.into(),
                sums: BTreeMap::new(),
            });
            updates
        };
        s.set_updates(release(own::VERSION));
        press(&mut s, "3");
        assert!(!names(&s).contains(&"TUIverse"));
        s.set_updates(release("999.0.0"));
        assert_eq!(names(&s)[0], "TUIverse");
        s.go(0);
        assert_eq!(press(&mut s, "\n"), Action::PrepareOwn);
        assert_eq!(press(&mut s, "u"), Action::PrepareOwn);
        assert_eq!(press(&mut s, "d"), Action::None);
        press(&mut s, "1");
        assert!(!names(&s).contains(&"TUIverse"));
    }

    #[test]
    fn nothing_selected_is_not_a_crash() {
        let mut s = State::new(vec![], Updates::default());
        for k in ["\n", "f", "x", "c", "a", "l", "j", "k", "G", "s", "\t"] {
            assert_eq!(press(&mut s, k), Action::None);
        }
    }
}
