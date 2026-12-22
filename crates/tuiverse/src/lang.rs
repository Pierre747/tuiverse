//! Interface texts. A missing translation does not compile.
//!
//! To add a language: one variant in [`Lang`], then one text per line below.

use std::env;

use tuiverse_core::{
    catalog::Category,
    model::{Confidence, Evidence, Interface},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    /// The configuration, then the locale, in the order POSIX gives.
    pub fn pick(configured: Option<&str>) -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|k| env::var(k).ok())
            .find(|v| !v.is_empty());
        Self::from_tag(configured.or(locale.as_deref()).unwrap_or_default())
    }

    fn from_tag(tag: &str) -> Self {
        match tag.split(['_', '-', '.']).next() {
            Some("fr") => Self::Fr,
            _ => Self::En,
        }
    }
}

macro_rules! texts {
    ($($key:ident: $en:literal, $fr:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Text { $($key),* }

        pub fn t(lang: Lang, text: Text) -> &'static str {
            match (text, lang) {
                $((Text::$key, Lang::En) => $en, (Text::$key, Lang::Fr) => $fr,)*
            }
        }
    };
}

texts! {
    About: "Find and start the terminal applications installed on this machine. Without a command, opens the interface",
        "Trouve et lance les applications terminal installées sur cette machine. Sans commande, ouvre l'interface";
    CmdScan: "Analyse the system and print a summary", "Analyser le système et afficher un résumé";
    CmdList: "List detected applications", "Lister les applications détectées";
    CmdInfo: "Show everything known about an application", "Afficher tout ce qui est connu d'une application";
    CmdLaunch: "Start an application", "Lancer une application";
    ArgArgs: "Arguments given to the application", "Arguments transmis à l'application";
    CmdFavorite: "Add an application to favorites", "Ajouter une application aux favoris";
    CmdUnfavorite: "Remove an application from favorites", "Retirer une application des favoris";
    CmdDoctor: "Check the environment", "Vérifier l'environnement";
    CmdClassify: "Correct the classification of an application", "Corriger le classement d'une application";
    CmdHide: "Hide an application from lists", "Masquer une application dans les listes";
    CmdUnhide: "Show a hidden application again", "Afficher à nouveau une application masquée";
    CmdAdd: "Add a program by its path", "Ajouter un programme par son chemin";
    ArgJson: "Print JSON", "Afficher en JSON";
    ArgFull: "Ignore cached analyses", "Ignorer les analyses en cache";
    ArgAll: "Include every program, whatever its type", "Inclure tous les programmes, quel que soit leur type";
    ArgHidden: "Include hidden applications", "Inclure les applications masquées";
    ArgApp: "Name, command or identifier", "Nom, commande ou identifiant";
    ArgKind: "tui, hybrid, cli, gui, or auto to cancel a correction", "tui, hybrid, cli, gui, ou auto pour annuler une correction";
    ArgPath: "Path of the program", "Chemin du programme";

    HeadCommands: "Commands", "Commandes";
    HeadOptions: "Options", "Options";
    Usage: "Usage", "Utilisation";
    ArgHelp: "Print help", "Afficher l'aide";
    ArgVersion: "Print version", "Afficher la version";

    ColName: "NAME", "NOM";
    ColType: "TYPE", "TYPE";
    ColConfidence: "CONFIDENCE", "CONFIANCE";
    ColVersion: "VERSION", "VERSION";
    ColOrigin: "ORIGIN", "ORIGINE";

    Applications: "Terminal applications", "Applications terminal";
    Examined: "Programs examined", "Programmes examinés";
    NoneFound: "No terminal application found.", "Aucune application terminal trouvée.";
    NotFound: "No such application", "Application introuvable";
    Ambiguous: "Several applications match; use one of these identifiers:", "Plusieurs applications correspondent ; utilisez un de ces identifiants :";
    NotExecutable: "Not an executable file", "Ce n'est pas un fichier exécutable";
    Saved: "Saved", "Enregistré";
    Warning: "warning", "attention";
    Error: "error", "erreur";

    Identifier: "Identifier", "Identifiant";
    Type: "Type", "Type";
    Why: "Evidence", "Preuves";
    NoEvidence: "none", "aucune";
    Description: "Description", "Description";
    Categories: "Categories", "Catégories";
    Homepage: "Homepage", "Site";
    Hidden: "Hidden", "Masquée";
    Yes: "yes", "oui";
    Installation: "Installation", "Installation";
    Package: "Package", "Paquet";
    Version: "Version", "Version";
    Repository: "Repository", "Dépôt";
    Architecture: "Architecture", "Architecture";
    License: "License", "Licence";
    Size: "Installed size", "Taille installée";
    InstalledOn: "Installed on", "Installée le";
    Dependencies: "Dependencies", "Dépendances";
    Commands: "Commands", "Commandes";
    Unknown: "unknown", "inconnu";
    Unmanaged: "no known package", "aucun paquet connu";
    Foreign: "none (AUR, local package, other source)", "aucun (AUR, paquet local, autre source)";
    ForeignShort: "foreign", "hors dépôt";
    Shadowed: "hidden by", "masqué par";
    OutsidePath: "not in PATH", "hors du PATH";
    LinkTo: "link to", "lien vers";

    System: "System", "Système";
    Managers: "Package managers", "Gestionnaires de paquets";
    Supported: "supported", "pris en charge";
    NotSupported: "detected, not used here", "détecté, non utilisé ici";
    Directories: "Directories searched", "Répertoires analysés";
    Catalog: "Catalog", "Catalogue";
    Entries: "entries", "entrées";
    Files: "Files", "Fichiers";
    Issues: "Issues", "Problèmes";
    NoIssue: "none", "aucun";
    PathRelative: "relative PATH entry, ignored", "entrée relative du PATH, ignorée";
    PathMissing: "directory does not exist", "répertoire inexistant";
    PathUnreadable: "directory cannot be read", "répertoire illisible";
    PathWritable: "anyone can write to this directory", "répertoire modifiable par tous";
    MissingDatabases: "repository databases never downloaded, so package origins are unknown; a full system upgrade downloads them",
        "bases de dépôts jamais téléchargées, l'origine des paquets est donc inconnue ; une mise à jour complète du système les télécharge";
    RepositoriesUnavailable: "repository list unavailable", "liste des dépôts indisponible";
    UnreadableEntry: "unreadable package entry", "entrée de paquet illisible";
    CacheNotSaved: "analysis cache not saved", "cache d'analyse non enregistré";
    NeedsTerminal: "the interface needs a terminal; see `tuiverse --help` for commands", "l'interface a besoin d'un terminal ; voir « tuiverse --help » pour les commandes";

    FilterApps: "Applications", "Applications";
    CmdSearch: "Search packages in everything the package managers offer", "Chercher des paquets dans tout ce qu'offrent les gestionnaires";
    ArgTerms: "Words to find in names and descriptions", "Mots à trouver dans les noms et descriptions";
    CmdUpdates: "Check for updates, without changing the system", "Vérifier les mises à jour, sans modifier le système";
    ArgAllUpdates: "Also list packages that are not terminal applications", "Afficher aussi les paquets qui ne sont pas des applications terminal";
    ColInstalled: "INSTALLED", "INSTALLÉE";
    ColAvailable: "AVAILABLE", "DISPONIBLE";
    ColDescription: "DESCRIPTION", "DESCRIPTION";
    Update: "Update", "Mise à jour";
    UpdatesFound: "Updates", "Mises à jour";
    OfWhichApps: "of which terminal applications", "dont applications terminal";
    UpToDate: "none", "aucune";
    CheckedOn: "checked on", "vérifié le";
    NeverChecked: "Not checked yet. Press v to check.", "Pas encore vérifié. Appuyez sur v pour vérifier.";
    NoUpdateKnown: "No update among these applications.", "Aucune mise à jour parmi ces applications.";
    Ignored: "held back by the package manager or its settings", "retenue par le gestionnaire ou ses réglages";
    NotRefreshed: "the databases of the system may be old, so updates may be missing; for a full check, install", "les bases du système peuvent être anciennes et des mises à jour manquer ; pour une vérification complète, installez";
    NoHelper: "packages from outside the repositories were not checked: neither paru nor yay is available", "paquets hors dépôts non vérifiés : ni paru ni yay n'est disponible";
    InstalledMark: "installed", "installé";
    OutOfDate: "flagged out of date", "signalé comme obsolète";
    Votes: "Votes", "Votes";
    TypeUnknown: "unknown, not in catalog", "inconnu, hors catalogue";
    FilterUpdates: "Updates", "Mises à jour";
    FilterOnline: "Repositories", "Dépôts";
    EmptyOnline: "Press / to search what your package managers offer.", "Appuyez sur / pour chercher dans ce qu'offrent vos gestionnaires.";
    Checking: "checking updates…", "vérification des mises à jour…";
    SearchingOnline: "searching…", "recherche en cours…";
    KeyCheck: "check for updates (network)", "vérifier les mises à jour (réseau)";
    CmdCatalog: "List the applications of the catalog, installed or not", "Lister les applications du catalogue, installées ou non";
    CmdUpstream: "Ask a project for its latest version (network)", "Demander à un projet sa dernière version (réseau)";
    CmdDraft: "Write the start of a catalog entry for an installed program", "Écrire le début d'une entrée de catalogue pour un programme installé";
    CmdCheckEntry: "Check catalog entries before contributing them", "Vérifier des entrées de catalogue avant de les proposer";
    ArgWords: "Only entries with all these words", "Seulement les entrées contenant tous ces mots";
    ArgFiles: "Files named <identifier>.toml", "Fichiers nommés <identifiant>.toml";
    ColId: "IDENTIFIER", "IDENTIFIANT";
    ColCategory: "CATEGORY", "CATÉGORIE";
    FilterCatalog: "Catalog", "Catalogue";
    Language: "Language", "Langage";
    Packages: "Packages", "Paquets";
    NotInstalled: "not installed", "non installé";
    UpstreamVersion: "Latest version of the project", "Dernière version du projet";
    NoRepository: "the catalog knows no repository for this application", "le catalogue ne connaît pas de dépôt pour cette application";
    NoGit: "git is needed to ask a project for its version", "git est nécessaire pour demander sa version à un projet";
    TooSlow: "no answer in time", "pas de réponse à temps";
    AlreadyInCatalog: "Already in the catalog", "Déjà dans le catalogue";
    EntryValid: "valid", "valide";
    Asking: "asking the project…", "question au projet…";
    KeyUpstream: "ask the project for its latest version (network)", "demander au projet sa dernière version (réseau)";
    CmdNote: "Show or write a note about an application; an empty text deletes it", "Afficher ou écrire une note sur une application ; un texte vide l'efface";
    CmdTag: "Put an application in a collection", "Ajouter une application à une collection";
    CmdUntag: "Take an application out of a collection", "Retirer une application d'une collection";
    CmdExport: "Write the list of installed applications, to install them elsewhere", "Écrire la liste des applications installées, pour les installer ailleurs";
    CmdImport: "Install what an exported list contains and is missing here, after confirmation", "Installer ce qu'une liste exportée contient et qui manque ici, après confirmation";
    ArgNote: "Text of the note", "Texte de la note";
    ArgCollection: "Name of the collection", "Nom de la collection";
    ArgOnlyCollection: "Only the applications of this collection", "Seulement les applications de cette collection";
    ArgOnlyFavorites: "Only favorites", "Seulement les favoris";
    ArgWithNotes: "Include your notes", "Inclure vos notes";
    ArgProfile: "Launch profile to use", "Profil de lancement à utiliser";
    ArgSelection: "Exported file", "Fichier exporté";
    Note: "Note", "Note";
    Collections: "Collections", "Collections";
    Profiles: "Launch profiles", "Profils de lancement";
    Profile: "Profile", "Profil";
    NoProfile: "none", "aucun";
    ProfileNotFound: "No such profile", "Profil introuvable";
    Variables: "Variables", "Variables";
    SaveAs: "Save as", "Enregistrer sous";
    BadVariable: "variables are written NAME=value", "une variable s'écrit NOM=valeur";
    NameNeeded: "give the profile a name first", "donnez d'abord un nom au profil";
    ProfileSaved: "profile saved", "profil enregistré";
    ProfileDeleted: "profile deleted", "profil supprimé";
    LeftOut: "Left out, not from a package", "Non exportées, sans paquet";
    AllHere: "Everything on this list is already installed.", "Tout ce que contient cette liste est déjà installé.";
    OneLine: "a note is a single line", "une note tient sur une ligne";
    NowhereFound: "Nothing here offers", "Aucun gestionnaire d'ici ne propose";
    ChoicesAdded: "Favorites, collections and notes added", "Favoris, collections et notes ajoutés";
    UnknownCommand: "Unknown command in [keys]", "Commande inconnue dans [keys]";
    BadKey: "Not a usable key in [keys]", "Touche inutilisable dans [keys]";
    KeyTwice: "Two commands on the same key in [keys]", "Deux commandes sur la même touche dans [keys]";
    BadColor: "Not a color in [theme]", "Pas une couleur dans [theme]";
    BadRole: "Unknown role in [theme]", "Rôle inconnu dans [theme]";
    Dashboard: "Dashboard", "Tableau de bord";
    DashUpToDate: "Up to date", "À jour";
    DashNotKnown: "Status unknown", "Statut inconnu";
    LastScan: "Last scan", "Dernière analyse";
    LastLaunches: "Last launches", "Derniers lancements";
    LastOperations: "Last operations", "Dernières opérations";
    KeyNote: "write a note", "écrire une note";
    KeyCollections: "collections, separated by commas; search with #name", "collections, séparées par des virgules ; recherche par #nom";
    KeySave: "save", "enregistrer";
    KeySaveProfile: "save the profile", "enregistrer le profil";
    KeyDeleteProfile: "delete it", "le supprimer";
    CmdInstall: "Install a package, after confirmation", "Installer un paquet, après confirmation";
    CmdUpgrade: "Update the whole system, or one application, after confirmation", "Mettre à jour tout le système, ou une application, après confirmation";
    CmdRemove: "Remove the package of an application, after confirmation", "Supprimer le paquet d'une application, après confirmation";
    CmdLog: "Show the operations done with TUIverse", "Afficher les opérations faites avec TUIverse";
    ArgPackage: "Name, repository/name, or manager:name", "Nom, dépôt/nom, ou gestionnaire:nom";
    ArgUpgradeApp: "Only this application; not for the repositories of Arch", "Seulement cette application ; pas pour les dépôts d'Arch";
    ArgManager: "Everything from this manager, instead of the system", "Tout ce qui vient de ce gestionnaire, au lieu du système";
    ArgNoAur: "Leave packages of the AUR as they are", "Ne pas toucher aux paquets de l'AUR";
    ArgUnneeded: "Also remove dependencies nothing else needs", "Supprimer aussi les dépendances devenues inutiles";
    ArgDryRun: "Only show what would be done", "Montrer seulement ce qui serait fait";
    ArgPlanJson: "Write JSON, with --dry-run", "Écrire du JSON, avec --dry-run";
    Install: "Install", "Installer";
    Upgrade: "Update the whole system", "Mettre à jour tout le système";
    UpgradeNoAur: "Update the system, without the AUR", "Mettre à jour le système, sans l'AUR";
    UpgradeOne: "Update", "Mettre à jour";
    UpgradeAllOf: "Update everything from", "Mettre à jour tout ce qui vient de";
    Remove: "Remove", "Supprimer";
    CommandLine: "Command", "Commande";
    Changes: "Packages changed", "Paquets modifiés";
    NoteFullUpgrade: "Updates are waiting: the whole system is updated at the same time. Arch does not support anything else.", "Des mises à jour attendent : tout le système est mis à jour en même temps. Arch ne permet pas de faire autrement.";
    NoteAur: "Recipes of the AUR are written by users. Read what the tool shows you before you accept; it may add dependencies. Tool", "Les recettes de l'AUR sont écrites par des utilisateurs. Lisez ce que l'outil affiche avant d'accepter ; il peut ajouter des dépendances. Outil";
    NotePending: "Updates of the repositories are waiting. Update the system first, or the build may fail. Number", "Des mises à jour des dépôts attendent. Mettez d'abord le système à jour, sinon la construction peut échouer. Nombre";
    NoteOldDatabases: "This list may be incomplete: updates could not be checked", "Cette liste peut être incomplète : vérification des mises à jour impossible";
    NoteIncomplete: "This list is not complete: the package manager will show the rest", "Cette liste n'est pas complète : le gestionnaire montrera le reste";
    NoteOpen: "Anyone can publish there, and installing may run code of the author. Check that it is the right project. Source", "N'importe qui peut y publier, et l'installation peut exécuter du code de l'auteur. Vérifiez que c'est le bon projet. Source";
    NoteCommands: "Commands that disappear", "Commandes qui disparaissent";
    NoteDataKept: "Your personal files and settings stay in place.", "Vos fichiers et réglages personnels restent en place.";
    PlanRefused: "Refused by the package manager", "Refusé par le gestionnaire de paquets";
    PlanLocked: "Another operation is running, or was interrupted. Lock", "Une autre opération est en cours, ou a été interrompue. Verrou";
    AlreadyInstalled: "Already installed", "Déjà installé";
    NothingToDo: "Everything is up to date.", "Tout est à jour.";
    NotInstalledHere: "Not installed", "Pas installé";
    NeededBy: "Refused: these packages need it", "Refusé : ces paquets en ont besoin";
    OneByOne: "This package manager works on one package at a time: name it.", "Ce gestionnaire traite un paquet à la fois : nommez-le.";
    Pinned: "Kept at its version by your own settings", "Maintenu à sa version par vos propres réglages";
    NotWritable: "npm installs into a directory of the system, which TUIverse never changes as root. Choose one of yours with `npm config set prefix`. Now", "npm installe dans un répertoire du système, que TUIverse ne modifie jamais en root. Choisissez-en un à vous avec « npm config set prefix ». Actuel";
    NotAsRoot: "Homebrew does not run as root", "Homebrew ne fonctionne pas en root";
    MissingTool: "Program not found", "Programme introuvable";
    ChooseManager: "For another source, write manager:name, such as cargo:name.", "Pour une autre source, écrivez gestionnaire:nom, par exemple cargo:nom.";
    NoPrivilege: "sudo or doas is needed", "sudo ou doas est nécessaire";
    NoAurHelper: "Paru or Yay is needed for the AUR", "Paru ou Yay est nécessaire pour l'AUR";
    AurAsRoot: "Packages of the AUR are not built as root", "Les paquets de l'AUR ne se construisent pas en tant que root";
    InvalidName: "Not a package name", "Ce n'est pas un nom de paquet";
    NoManager: "No supported package manager", "Aucun gestionnaire de paquets pris en charge";
    NotFromPackage: "Not installed by a known package manager", "Pas installé par un gestionnaire de paquets connu";
    PackageNotFound: "Package not found", "Paquet introuvable";
    Continue: "Continue? [y/N]", "Continuer ? [o/N]";
    Cancelled: "Cancelled: nothing was changed.", "Annulé : rien n'a été modifié.";
    AskTerminal: "Confirmation needs a terminal. Use --dry-run to only see the plan", "La confirmation demande un terminal. --dry-run montre seulement le plan";
    OperationFailed: "The operation did not succeed", "L'opération n'a pas abouti";
    LogEmpty: "No operation yet.", "Aucune opération pour l'instant.";
    LogDone: "done", "réussi";
    LogFailed: "failed", "échoué";
    Preparing: "preparing…", "préparation…";
    KeyInstall: "install (catalog, repositories), or update this application alone", "installer (Catalogue, Dépôts), ou mettre à jour cette seule application";
    KeyInstallShort: "install", "installer";
    KeyUpgrade: "update the whole system", "mettre à jour tout le système";
    KeyRemove: "remove", "supprimer";
    KeyConfirm: "confirm", "confirmer";
    KeyCancel: "cancel", "annuler";
    KeyWithAur: "with the AUR", "avec l'AUR";
    KeyWithoutAur: "without the AUR", "sans l'AUR";
    KeyUnneeded: "also unneeded dependencies", "aussi les dépendances inutiles";
    KeyKeepDependencies: "keep dependencies", "garder les dépendances";
    UpgradeInstead: "Arch updates its packages all at once: `u`, or `tuiverse upgrade`.", "Arch met à jour ses paquets tous ensemble : `u`, ou `tuiverse upgrade`.";
    FilterFavorites: "Favorites", "Favoris";
    FilterRecent: "Recent", "Récentes";
    FilterOutside: "Not in catalog", "Hors catalogue";
    FilterHidden: "Hidden", "Masquées";
    FilterAll: "All", "Tous";
    SortName: "name", "nom";
    SortRecent: "last launch", "dernier lancement";
    SortSize: "package size", "taille du paquet";
    SortCategory: "category", "catégorie";
    SortInstalled: "install date", "date d'installation";
    SortedBy: "sorted by", "tri par";
    Relevance: "relevance", "pertinence";
    Scanning: "scanning…", "analyse en cours…";
    EmptyFavorites: "No favorite yet. Press f on an application.", "Aucun favori. Appuyez sur f sur une application.";
    EmptyRecent: "Nothing launched yet.", "Rien n'a encore été lancé.";
    EmptySearch: "No match.", "Aucun résultat.";
    LastLaunch: "Last launch", "Dernier lancement";
    KeyLaunch: "launch", "lancer";
    KeySearch: "search", "rechercher";
    KeyFavorite: "favorite", "favori";
    KeyHelp: "help", "aide";
    KeyQuit: "quit", "quitter";
    KeyBack: "back", "retour";
    KeyMove: "move", "se déplacer";
    KeyEnds: "first, last", "première, dernière";
    KeyPage: "previous, next page", "page précédente, suivante";
    KeyDetails: "details, list", "fiche, liste";
    KeyLaunchWith: "launch with arguments or in another directory", "lancer avec des arguments ou dans un autre répertoire";
    KeyFilter: "next, previous view", "vue suivante, précédente";
    KeySort: "change sort order", "changer le tri";
    KeyClassify: "correct the type", "corriger le type";
    KeyHide: "hide or show again", "masquer ou réafficher";
    KeyRefresh: "scan again", "relancer l'analyse";
    KeySuspend: "suspend TUIverse", "suspendre TUIverse";
    KeyNextField: "next field", "champ suivant";
    KeyChoose: "choose", "choisir";
    Program: "Program", "Programme";
    Arguments: "Arguments", "Arguments";
    Directory: "Directory", "Répertoire";
    UnclosedQuote: "a quote is not closed", "un guillemet n'est pas fermé";
    NotDirectory: "not a directory", "ce n'est pas un répertoire";
    Automatic: "automatic", "automatique";
    Exited: "exit code", "code de sortie";
    Killed: "ended by signal", "terminé par le signal";
    LaunchFailed: "launch failed", "échec du lancement";
    PressEnter: "Press Enter to go back to TUIverse.", "Appuyez sur Entrée pour revenir à TUIverse.";
    TooSmall: "Terminal too small", "Terminal trop petit";
    NoHome: "HOME is not set to an absolute path", "HOME n'est pas défini avec un chemin absolu";
}

/// `label: value`, with the spacing French asks for.
pub fn pair(lang: Lang, label: &str, value: impl std::fmt::Display) -> String {
    match lang {
        Lang::En => format!("{label}: {value}"),
        Lang::Fr => format!("{label} : {value}"),
    }
}

pub fn category(lang: Lang, c: Category) -> &'static str {
    let (en, fr) = match c {
        Category::SystemMonitoring => ("System monitoring", "Surveillance"),
        Category::FileManagers => ("Files", "Fichiers"),
        Category::Network => ("Network", "Réseau"),
        Category::Development => ("Development", "Développement"),
        Category::Git => ("Git", "Git"),
        Category::TextEditors => ("Text editors", "Éditeurs"),
        Category::Multimedia => ("Multimedia", "Multimédia"),
        Category::Audio => ("Audio", "Audio"),
        Category::Productivity => ("Productivity", "Productivité"),
        Category::Communication => ("Communication", "Communication"),
        Category::Internet => ("Internet", "Internet"),
        Category::Security => ("Security", "Sécurité"),
        Category::Databases => ("Databases", "Bases de données"),
        Category::WebBrowsing => ("Web browsing", "Web"),
        Category::RadioSdr => ("Radio", "Radio"),
        Category::Games => ("Games", "Jeux"),
        Category::Utilities => ("Utilities", "Utilitaires"),
        Category::Other => ("Other", "Autres"),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
    }
}

pub fn interface(lang: Lang, i: Interface) -> &'static str {
    match (i, lang) {
        (Interface::Tui, _) => "TUI",
        (Interface::Hybrid, _) => "CLI/TUI",
        (Interface::Cli, _) => "CLI",
        (Interface::Gui, Lang::En) => "graphical",
        (Interface::Gui, Lang::Fr) => "graphique",
        (Interface::Unknown, _) => t(lang, Text::Unknown),
    }
}

pub fn confidence(lang: Lang, c: Confidence) -> &'static str {
    match (c, lang) {
        (Confidence::Manual, Lang::En) => "manual",
        (Confidence::Manual, Lang::Fr) => "manuelle",
        (Confidence::Confirmed, Lang::En) => "confirmed",
        (Confidence::Confirmed, Lang::Fr) => "confirmée",
        (Confidence::Probable, _) => "probable",
        (Confidence::Unknown, Lang::En) => "unknown",
        (Confidence::Unknown, Lang::Fr) => "inconnue",
    }
}

pub fn evidence(lang: Lang, e: &Evidence) -> String {
    let fr = lang == Lang::Fr;
    let pick = |en: String, french: String| if fr { french } else { en };
    match e {
        Evidence::UserOverride => pick("your own choice".into(), "votre choix".into()),
        Evidence::CatalogMatch(id) => pick(
            format!("package and command match catalog entry `{id}`"),
            format!("paquet et commande correspondent à l'entrée « {id} » du catalogue"),
        ),
        Evidence::CatalogCommandName(id) => pick(
            format!("same command name as catalog entry `{id}`, no package to prove it"),
            format!(
                "même nom de commande que l'entrée « {id} » du catalogue, sans paquet pour le prouver"
            ),
        ),
        Evidence::DesktopTerminal(p) => pick(
            format!("{} asks for a terminal", p.display()),
            format!("{} demande un terminal", p.display()),
        ),
        Evidence::DesktopGraphical(p) => pick(
            format!("{} does not ask for a terminal", p.display()),
            format!("{} ne demande pas de terminal", p.display()),
        ),
        Evidence::CursesFunction(f) => pick(
            format!("calls the full-screen function `{f}`"),
            format!("appelle la fonction plein écran « {f} »"),
        ),
        Evidence::TuiFramework(f) => pick(
            format!("contains the TUI library `{f}`"),
            format!("contient la bibliothèque TUI « {f} »"),
        ),
        Evidence::TuiDependency(d) => pick(
            format!("script whose package depends on `{d}`"),
            format!("script dont le paquet dépend de « {d} »"),
        ),
        Evidence::AlternateScreen => pick(
            "contains the alternate screen sequence".into(),
            "contient la séquence d'écran alternatif".into(),
        ),
        Evidence::TerminfoOnly => pick(
            "uses terminal capabilities (not conclusive)".into(),
            "utilise les capacités du terminal (non concluant)".into(),
        ),
        Evidence::Script(i) => pick(
            format!("`{i}` script (not conclusive)"),
            format!("script « {i} » (non concluant)"),
        ),
        Evidence::Unreadable => pick("file cannot be read".into(), "fichier illisible".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_tags() {
        for (tag, lang) in [
            ("fr_FR.UTF-8", Lang::Fr),
            ("fr", Lang::Fr),
            ("C", Lang::En),
            ("", Lang::En),
            ("fro", Lang::En),
        ] {
            assert_eq!(Lang::from_tag(tag), lang, "{tag}");
        }
    }
}
