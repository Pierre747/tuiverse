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
    About: "Find out which terminal applications are installed, and where they come from",
        "Trouve les applications terminal installées et indique d'où elles viennent";
    CmdScan: "Analyse the system and print a summary", "Analyser le système et afficher un résumé";
    CmdList: "List detected applications", "Lister les applications détectées";
    CmdInfo: "Show everything known about an application", "Afficher tout ce qui est connu d'une application";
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
