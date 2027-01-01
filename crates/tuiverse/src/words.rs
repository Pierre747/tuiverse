//! Texts of the program, in American English. All of them are here, so that
//! wording stays consistent.

use tuiverse_core::{
    catalog::Category,
    model::{Confidence, Evidence, Interface},
};

macro_rules! texts {
    ($($key:ident: $text:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Text { $($key),* }

        pub fn t(text: Text) -> &'static str {
            match text {
                $(Text::$key => $text,)*
            }
        }
    };
}

texts! {
    About: "Find and start the terminal applications installed on this machine. Without a command, opens the interface";
    CmdScan: "Analyze the system and print a summary";
    CmdList: "List detected applications";
    CmdInfo: "Show everything known about an application";
    CmdLaunch: "Start an application";
    ArgArgs: "Arguments given to the application";
    CmdFavorite: "Add an application to favorites";
    CmdUnfavorite: "Remove an application from favorites";
    CmdMenu: "Add TUIverse to the applications menu, with its icon, when no package did";
    ArgMenuRemove: "Take it out, and delete the copy in ~/.local/bin";
    MenuAdded: "TUIverse is in your applications menu. Files written:";
    MenuRemoved: "TUIverse is no longer in your applications menu. Files deleted:";
    MenuTitle: "Add TUIverse to your applications menu?";
    MenuExplained: "You will open it like any other app, with its icon. No password needed.";
    MenuCopies: "This copies the program to ~/.local/bin, so you can delete the file you downloaded.";
    MenuReplaces: "It replaces the version already there.";
    MenuDone: "TUIverse is now in your applications menu";
    DoAdd: "Add it";
    DoNotNow: "Not now";
    CmdDoctor: "Check the environment";
    CmdClassify: "Correct the classification of an application";
    CmdHide: "Hide an application from lists";
    CmdUnhide: "Show a hidden application again";
    CmdAdd: "Add a program by its path";
    ArgJson: "Print JSON";
    ArgFull: "Ignore cached analyses";
    ArgAll: "Include every program, whatever its type";
    ArgHidden: "Include hidden applications";
    ArgApp: "Name, command or identifier";
    ArgKind: "tui, hybrid, cli, gui, or auto to cancel a correction";
    ArgPath: "Path of the program";

    HeadCommands: "Commands";
    HeadOptions: "Options";
    Usage: "Usage";
    ArgHelp: "Print help";
    ArgVersion: "Print version";

    ColName: "NAME";
    ColType: "TYPE";
    ColConfidence: "CONFIDENCE";
    ColVersion: "VERSION";
    ColOrigin: "ORIGIN";

    Applications: "Terminal applications";
    Examined: "Programs examined";
    NoneFound: "No terminal application found.";
    NotFound: "No such application";
    Ambiguous: "Several applications match; use one of these identifiers:";
    NotExecutable: "Not an executable file";
    Saved: "Saved";
    Warning: "warning";
    Error: "error";

    Identifier: "Identifier";
    Type: "Type";
    Why: "Evidence";
    NoEvidence: "none";
    Description: "Description";
    Categories: "Categories";
    Homepage: "Homepage";
    Hidden: "Hidden";
    Yes: "yes";
    Installation: "Installation";
    Package: "Package";
    Version: "Version";
    Repository: "Repository";
    Architecture: "Architecture";
    License: "License";
    Size: "Size";
    InstalledOn: "Installed on";
    Dependencies: "Dependencies";
    Commands: "Commands";
    Unknown: "unknown";
    Unmanaged: "no known package";
    Foreign: "none (AUR, local package, other source)";
    ForeignShort: "foreign";
    Shadowed: "hidden by";
    OutsidePath: "not in PATH";
    LinkTo: "link to";

    System: "System";
    Managers: "Package managers";
    Supported: "supported";
    NotSupported: "detected, not used here";
    Directories: "Directories searched";
    Catalog: "Catalog";
    Entries: "entries";
    Files: "Files";
    Issues: "Issues";
    NoIssue: "none";
    PathRelative: "relative PATH entry, ignored";
    PathMissing: "directory does not exist";
    PathUnreadable: "directory cannot be read";
    PathWritable: "anyone can write to this directory";
    MissingDatabases: "repository databases never downloaded, so package origins are unknown; a full system upgrade downloads them";
    RepositoriesUnavailable: "repository list unavailable";
    UnreadableEntry: "unreadable package entry";
    CacheNotSaved: "analysis cache not saved";
    NeedsTerminal: "the interface needs a terminal; see `tuiverse --help` for commands";

    FilterApps: "My apps";
    CmdSearch: "Search packages in everything the package managers offer";
    ArgTerms: "Words to find in names and descriptions";
    CmdUpdates: "Check for updates, without changing the system";
    ArgAllUpdates: "Also list packages that are not terminal applications";
    ColInstalled: "INSTALLED";
    ColAvailable: "AVAILABLE";
    ColDescription: "DESCRIPTION";
    Update: "Update";
    UpdatesFound: "Updates";
    OfWhichApps: "of which terminal applications";
    UpToDate: "none";
    CheckedOn: "checked on";
    NeverChecked: "Updates were never checked. This asks your package managers, on the network.";
    NoUpdateKnown: "Your apps are up to date.";
    Ignored: "held back by the package manager or its settings";
    NotRefreshed: "the databases of the system may be old, so updates may be missing; for a full check, install";
    NoHelper: "packages from outside the repositories were not checked: neither paru nor yay is available";
    InstalledMark: "installed";
    OutOfDate: "flagged out of date";
    Votes: "Votes";
    TypeUnknown: "Not in the catalog";
    Checking: "Checking for updates…";
    SearchingOnline: "Searching online…";
    CmdCatalog: "List the applications of the catalog, installed or not";
    ArgRefresh: "Download the latest catalog first (network), and only say what changed";
    CatalogTitle: "Keep the catalog up to date?";
    CatalogExplained: "Once a day, TUIverse can download the latest list of apps from GitHub. The file is the same for everyone: nothing about you or your apps is sent. Nothing is installed.";
    CatalogLater: "You can change your mind: press r in the catalog, or set catalog_updates in config.toml.";
    CatalogUpdated: "Catalog updated";
    NewApps: "New";
    CatalogSame: "The catalog is up to date";
    CatalogNotUpdated: "The catalog could not be updated";
    CatalogRefreshing: "Updating the catalog…";
    NoDownloadTool: "neither curl nor wget in /usr/bin";
    OwnTitle: "Update TUIverse?";
    OwnNewer: "A new version of TUIverse is ready";
    OwnCommand: "`tuiverse upgrade tuiverse` installs it";
    OwnUpToDate: "TUIverse is up to date";
    OwnFrom: "This TUIverse was not installed by a file of the project. Update it with";
    OwnElsewhere: "TUIverse cannot replace this file. Update it the way you installed it";
    OwnNoFile: "this version has no such file";
    OwnDownloads: "Downloads from GitHub, then checks:";
    OwnReplaces: "Then replaces this file, without a password:";
    OwnRuns: "Then runs:";
    OwnRestarts: "TUIverse then starts again.";
    OwnDownloading: "Downloading";
    OwnDamaged: "the file is not the published one, nothing was changed";
    OwnFailed: "TUIverse was not updated";
    CopiesTitle: "An old TUIverse is still here";
    CopiesExplained: "There are two copies of TUIverse on this computer:";
    CopiesFirst: "Your terminal opens the old one.";
    CopiesDelete: "Delete the old copy? Your favorites, notes and settings stay.";
    CopiesBelong: "TUIverse cannot delete the old one. Uninstall it the way you installed it.";
    CopiesDeleted: "Old copy deleted. If a terminal no longer finds `tuiverse`, open a new one";
    CopiesMenu: "Old copy deleted, but the applications menu could not be changed";
    CopiesChanged: "This file is not the same any more, nothing was deleted";
    CopiesOld: "old copy of TUIverse, the newest is";
    DoDelete: "Delete it";
    DoKeep: "Keep both";
    OwnDone: "TUIverse is now at version";
    SudoHome: "Not with sudo: TUIverse would write files of root in your home directory";
    DoKeepUpdated: "Yes, every day";
    CmdUpstream: "Ask a project for its latest version (network)";
    CmdDraft: "Write the start of a catalog entry for an installed program";
    CmdCheckEntry: "Check catalog entries before contributing them";
    ArgWords: "Only entries with all these words";
    ArgFiles: "Files named <identifier>.toml";
    ColId: "IDENTIFIER";
    ColCategory: "CATEGORY";
    Language: "Language";
    Packages: "Packages";
    NotInstalled: "not installed";
    UpstreamVersion: "Latest version of the project";
    NoRepository: "the catalog knows no repository for this application";
    NoGit: "git is needed to ask a project for its version";
    TooSlow: "no answer in time";
    AlreadyInCatalog: "Already in the catalog";
    EntryValid: "valid";
    Asking: "Asking the project…";
    CmdNote: "Show or write a note about an application; an empty text deletes it";
    CmdTag: "Put an application in a collection";
    CmdUntag: "Take an application out of a collection";
    CmdExport: "Write the list of installed applications, to install them elsewhere";
    CmdImport: "Install what an exported list contains and is missing here, after confirmation";
    ArgNote: "Text of the note";
    ArgCollection: "Name of the collection";
    ArgOnlyCollection: "Only the applications of this collection";
    ArgOnlyFavorites: "Only favorites";
    ArgWithNotes: "Include your notes";
    ArgProfile: "Launch profile to use";
    ArgSelection: "Exported file";
    Note: "Note";
    Collections: "Collections";
    Profiles: "Launch profiles";
    Profile: "Profile";
    NoProfile: "none";
    ProfileNotFound: "No such profile";
    Variables: "Variables";
    SaveAs: "Save as";
    BadVariable: "variables are written NAME=value";
    NameNeeded: "give the profile a name first";
    ProfileSaved: "profile saved";
    ProfileDeleted: "profile deleted";
    LeftOut: "Left out, not from a package";
    AllHere: "Everything on this list is already installed.";
    OneLine: "a note is a single line";
    NowhereFound: "Nothing here offers";
    ChoicesAdded: "Favorites, collections and notes added";
    UnknownCommand: "Unknown command in [keys]";
    BadKey: "Not a usable key in [keys]";
    KeyTwice: "Two commands on the same key in [keys]";
    BadColor: "Not a color in [theme]";
    BadRole: "Unknown role in [theme]";
    Dashboard: "Dashboard";
    DashUpToDate: "Up to date";
    DashNotKnown: "Status unknown";
    LastScan: "Last scan";
    LastLaunches: "Last launches";
    LastOperations: "Last operations";
    KeySave: "Save";
    KeySaveProfile: "Save profile";
    KeyDeleteProfile: "Delete profile";
    CmdInstall: "Install a package, after confirmation";
    CmdUpgrade: "Update the whole system, or one application, after confirmation";
    CmdRemove: "Remove the package of an application, after confirmation";
    CmdLog: "Show the operations done with TUIverse";
    ArgPackage: "Name, repository/name, or manager:name";
    ArgUpgradeApp: "Only this application; not for the repositories of Arch. `tuiverse`: TUIverse itself";
    ArgManager: "Everything from this manager, instead of the system";
    ArgNoAur: "Leave packages of the AUR as they are";
    ArgUnneeded: "Also remove dependencies nothing else needs";
    ArgDryRun: "Only show what would be done";
    ArgPlanJson: "Write JSON, with --dry-run";
    Install: "Install";
    Upgrade: "Update the whole system";
    UpgradeNoAur: "Update the system, without the AUR";
    UpgradeOne: "Update";
    UpgradeAllOf: "Update everything from";
    Remove: "Uninstall";
    CommandLine: "Command";
    Changes: "Packages changed";
    NoteFullUpgrade: "Updates are waiting: the whole system is updated at the same time. Arch does not support anything else.";
    NoteAur: "Recipes of the AUR are written by users. Read what the tool shows you before you accept; it may add dependencies. Tool";
    NotePending: "Updates of the repositories are waiting. Update the system first, or the build may fail. Number";
    NoteOldDatabases: "This list may be incomplete: updates could not be checked";
    NoteIncomplete: "This list is not complete: the package manager will show the rest";
    NoteOpen: "Anyone can publish there, and installing may run code of the author. Check that it is the right project. Source";
    NoteCommands: "Commands that disappear";
    NoteDataKept: "Your personal files and settings stay in place.";
    PlanRefused: "Refused by the package manager";
    PlanLocked: "Another operation is running, or was interrupted. Lock";
    AlreadyInstalled: "Already installed";
    NothingToDo: "Everything is up to date.";
    NotInstalledHere: "Not installed";
    NeededBy: "Refused: these packages need it";
    OneByOne: "This package manager works on one package at a time: name it.";
    Pinned: "Kept at its version by your own settings";
    NotWritable: "npm installs into a directory of the system, which TUIverse never changes as root. Choose one of yours with `npm config set prefix`. Now";
    NotAsRoot: "Homebrew does not run as root";
    MissingTool: "Program not found";
    ChooseManager: "For another source, write manager:name, such as cargo:name.";
    NoPrivilege: "sudo or doas is needed";
    NoAurHelper: "Paru or Yay is needed for the AUR";
    AurAsRoot: "Packages of the AUR are not built as root";
    InvalidName: "Not a package name";
    NoManager: "No supported package manager";
    NotFromPackage: "Not installed by a known package manager";
    PackageNotFound: "Package not found";
    Continue: "Continue? [y/N]";
    Cancelled: "Cancelled: nothing was changed.";
    AskTerminal: "Confirmation needs a terminal. Use --dry-run to only see the plan";
    OperationFailed: "The operation did not succeed";
    LogEmpty: "No operation yet.";
    LogDone: "done";
    LogFailed: "failed";
    Preparing: "Preparing…";
    KeyCancel: "Cancel";
    KeyWithAur: "With the AUR";
    KeyWithoutAur: "Without the AUR";
    KeyUnneeded: "Also unneeded dependencies";
    KeyKeepDependencies: "Keep dependencies";
    UpgradeInstead: "Arch updates its packages all at once: `u`, or `tuiverse upgrade`.";
    FilterFavorites: "Favorites";
    FilterRecent: "Recently opened";
    FilterHidden: "Hidden";
    FilterAll: "Every program on this computer";
    SortName: "name";
    SortRecent: "last launch";
    SortSize: "package size";
    SortCategory: "category";
    SortInstalled: "install date";
    SortedBy: "sorted by";
    Scanning: "Looking for apps…";
    EmptyFavorites: "No favorite yet. Press f on an app.";
    EmptyRecent: "Nothing opened yet.";
    EmptySearch: "No match.";
    KeySearch: "search";
    KeyHelp: "help";
    KeyQuit: "quit";
    KeyBack: "back";
    KeyMove: "move";
    KeySort: "sort";
    KeyNextField: "Next field";
    KeyChoose: "Choose";
    Program: "Program";
    Arguments: "Arguments";
    Directory: "Directory";
    UnclosedQuote: "a quote is not closed";
    NotDirectory: "not a directory";
    Automatic: "automatic";
    Exited: "exit code";
    Killed: "ended by signal";
    LaunchFailed: "launch failed";
    PressEnter: "Press Enter to go back to TUIverse.";
    TooSmall: "Terminal too small";
    NoHome: "HOME is not set to an absolute path";
    TabInstalled: "Installed";
    TabCatalog: "Catalog";
    TabUpdates: "Updates";
    MarkInstalled: "Installed";
    NeedsArguments: "Write what to open in Arguments: a file, an address";
    MarkUpdate: "Update";
    MarkAvailable: "Available";
    DoOpen: "Open";
    DoInstall: "Install";
    DoUninstall: "Uninstall";
    DoUpdate: "Update";
    DoUpdateAll: "Update everything";
    DoCheck: "Check for updates";
    DoSearch: "Search online";
    SearchHint: "Search any app";
    SearchEverywhere: "Installed apps, then the catalog";
    CatalogIntro: "Terminal apps you can install";
    CheckedOnTitle: "Checked on";
    EveryPackage: "Updates for the whole computer";
    AskOnline: "Not here? Press Enter to search your package managers online";
    FoundOnline: "Found online by your package managers:";
    AskTitle: "Search online";
    AskExplained: "Asks the package managers of this computer for more programs. The words of your search are sent to them. Nothing gets installed.";
    AlreadyThere: "Already installed.";
    NotInstalledYet: "Not installed yet. Press Enter to install it.";
    NoUpdateForThis: "No update known for this app. Press v to check.";
    KnownApp: "Terminal app";
    Blank: "";
    From: "From";
    Website: "Website";
    LastOpened: "Opened on";
    Latest: "up to date";
    Copy: "Copy";
    ProfilesShort: "Profiles";
    UpstreamShort: "Project";
    KeyTabs: "tabs";
    KeyView: "view";
    KeyScroll: "scroll";
    KeyClose: "Close";
    KeyStopTyping: "stop typing";
    KeyEditSearch: "edit search";
    KeyClearSearch: "clear search";
    HelpTitle: "Help";
    ViewTitle: "What to show";
    ClassifyTitle: "What kind of program is it?";
    LaunchTitle: "Open with options";
    CollectionsHelp: "Names separated by commas. Search #name to find them.";
    KnownNames: "Already used";
    HelpEnter: "open the app, or install it if it is not here yet";
    HelpSearch: "search installed apps, the catalog, then online";
    HelpRemove: "uninstall, after confirmation";
    HelpInstall: "install, after confirmation";
    HelpUpdate: "update this app (on Arch, the whole system)";
    HelpUpdateAll: "update everything";
    HelpCheck: "check for updates (network)";
    HelpMove: "move";
    HelpTabs: "change tab";
    HelpPage: "previous, next page";
    HelpEnds: "first, last";
    HelpDetails: "read the details, back to the list";
    HelpView: "favorites, recent, hidden, every program";
    HelpSort: "change the order";
    HelpLaunchWith: "open with arguments, in a directory, with a profile";
    HelpFavorite: "add to favorites, or take out";
    HelpHide: "hide, or show again";
    HelpNote: "write a note";
    HelpCollections: "put in collections";
    HelpClassify: "correct the kind of program: TUI adds it to your apps";
    HelpUpstream: "ask the project for its latest version (network)";
    HelpDashboard: "dashboard";
    HelpRefresh: "scan again; in the catalog, download the latest one";
    HelpSuspend: "suspend TUIverse";
    HelpQuit: "quit";
    DoneInstall: "Installed";
    DoneUpdate: "Updated";
    DoneRemove: "Uninstalled";
}

/// `label: value`
pub fn pair(label: &str, value: impl std::fmt::Display) -> String {
    format!("{label}: {value}")
}

pub fn category(c: Category) -> &'static str {
    match c {
        Category::SystemMonitoring => "System monitoring",
        Category::FileManagers => "Files",
        Category::Network => "Network",
        Category::Development => "Development",
        Category::Git => "Git",
        Category::TextEditors => "Text editors",
        Category::Multimedia => "Multimedia",
        Category::Audio => "Audio",
        Category::Productivity => "Productivity",
        Category::Communication => "Communication",
        Category::Internet => "Internet",
        Category::Security => "Security",
        Category::Databases => "Databases",
        Category::WebBrowsing => "Web browsing",
        Category::RadioSdr => "Radio",
        Category::Games => "Games",
        Category::Utilities => "Utilities",
        Category::Other => "Other",
    }
}

pub fn interface(i: Interface) -> &'static str {
    match i {
        Interface::Tui => "TUI",
        Interface::Hybrid => "CLI/TUI",
        Interface::Cli => "CLI",
        Interface::Gui => "graphical",
        Interface::Unknown => t(Text::Unknown),
    }
}

pub fn confidence(c: Confidence) -> &'static str {
    match c {
        Confidence::Manual => "manual",
        Confidence::Confirmed => "confirmed",
        Confidence::Probable => "probable",
        Confidence::Unknown => "unknown",
    }
}

pub fn evidence(e: &Evidence) -> String {
    match e {
        Evidence::UserOverride => "your own choice".into(),
        Evidence::CatalogMatch(id) => format!("package and command match catalog entry `{id}`"),
        Evidence::CatalogCommandName(id) => {
            format!("same command name as catalog entry `{id}`, no package to prove it")
        }
        Evidence::KnownNotApp(c) => format!("`{c}` is known not to be an application"),
        Evidence::DesktopTerminal(p) => format!("{} asks for a terminal", p.display()),
        Evidence::DesktopGraphical(p) => format!("{} does not ask for a terminal", p.display()),
        Evidence::CursesFunction(f) => format!("calls the full-screen function `{f}`"),
        Evidence::TuiFramework(f) => format!("contains the TUI library `{f}`"),
        Evidence::TuiDependency(d) => format!("script whose package depends on `{d}`"),
        Evidence::AlternateScreen => "contains the alternate screen sequence".into(),
        Evidence::TerminfoOnly => "uses terminal capabilities (not conclusive)".into(),
        Evidence::Script(i) => format!("`{i}` script (not conclusive)"),
        Evidence::Unreadable => "file cannot be read".into(),
    }
}
