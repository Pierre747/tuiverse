//! Interface texts. A missing translation does not compile.
//!
//! To add a language: one variant in [`Lang`], then one text per line below.

use std::env;

use tuiverse_core::model::{Confidence, Evidence, Interface};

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
        #[derive(Debug, Clone, Copy)]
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
    Foreign: "none (AUR or local package)", "aucun (AUR ou paquet local)";
    ForeignShort: "foreign", "hors dépôt";
    Shadowed: "hidden by", "masqué par";
    OutsidePath: "not in PATH", "hors du PATH";
    LinkTo: "link to", "lien vers";

    System: "System", "Système";
    Managers: "Package managers", "Gestionnaires de paquets";
    Supported: "supported", "pris en charge";
    NotSupported: "detected, not supported yet", "détecté, pas encore pris en charge";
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
    CmdSearch: "Search packages in the repositories and the AUR", "Chercher des paquets dans les dépôts et l'AUR";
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
    Ignored: "ignored by the pacman configuration", "ignorée par la configuration de pacman";
    NotRefreshed: "the databases of the system may be old, so updates may be missing; for a full check, install", "les bases du système peuvent être anciennes et des mises à jour manquer ; pour une vérification complète, installez";
    NoHelper: "packages from outside the repositories were not checked: neither paru nor yay is available", "paquets hors dépôts non vérifiés : ni paru ni yay n'est disponible";
    InstalledMark: "installed", "installé";
    OutOfDate: "flagged out of date", "signalé comme obsolète";
    Votes: "Votes", "Votes";
    TypeUnknown: "unknown, not in catalog", "inconnu, hors catalogue";
    FilterUpdates: "Updates", "Mises à jour";
    FilterOnline: "Repositories", "Dépôts";
    EmptyOnline: "Press / to search the repositories and the AUR.", "Appuyez sur / pour chercher dans les dépôts et l'AUR.";
    Checking: "checking updates…", "vérification des mises à jour…";
    SearchingOnline: "searching…", "recherche en cours…";
    KeyCheck: "check for updates (network)", "vérifier les mises à jour (réseau)";
    KeyInstallLater: "Installing comes with version 0.2.", "L'installation arrivera avec la version 0.2.";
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
