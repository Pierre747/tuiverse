//! Command line definition.

use clap::{Arg, ArgAction, Command, builder::PossibleValuesParser, value_parser};

use crate::words::{Text, t};

pub const KINDS: [&str; 5] = ["tui", "hybrid", "cli", "gui", "auto"];

pub fn command() -> Command {
    let h = t;
    // Clap writes some texts itself, in English: all of them are replaced.
    let localized = |c: Command| {
        c.disable_help_flag(true)
            .disable_version_flag(true)
            .disable_help_subcommand(true)
            .next_help_heading(h(Text::HeadOptions))
            .subcommand_help_heading(h(Text::HeadCommands))
            .help_template(format!(
                "{{about-with-newline}}\n{}: {{usage}}\n\n{{all-args}}",
                h(Text::Usage)
            ))
            .arg(
                Arg::new("help")
                    .short('h')
                    .long("help")
                    .action(ArgAction::Help)
                    .help(h(Text::ArgHelp)),
            )
    };
    let sub = |name: &'static str, text| localized(Command::new(name).about(h(text)));
    let flag = |name: &'static str, text| {
        Arg::new(name)
            .long(name)
            .action(ArgAction::SetTrue)
            .help(h(text))
    };
    let json = || flag("json", Text::ArgJson);
    let dry_run = || flag("dry-run", Text::ArgDryRun);
    let plan_json = || flag("json", Text::ArgPlanJson).requires("dry-run");
    let value = |name: &'static str, text| Arg::new(name).long(name).num_args(1).help(h(text));
    let only = || value("collection", Text::ArgOnlyCollection);
    let position = |name: &'static str, text| {
        Arg::new(name)
            .required(true)
            .help_heading("Arguments")
            .help(h(text))
    };
    let app = || {
        Arg::new("app")
            .required(true)
            .help_heading("Arguments")
            .help(h(Text::ArgApp))
    };
    localized(Command::new("tuiverse"))
        .version(env!("CARGO_PKG_VERSION"))
        .about(h(Text::About))
        .arg(
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help(h(Text::ArgVersion)),
        )
        .subcommand(
            sub("scan", Text::CmdScan)
                .arg(flag("full", Text::ArgFull))
                .arg(json()),
        )
        .subcommand(
            sub("list", Text::CmdList)
                .arg(flag("all", Text::ArgAll))
                .arg(flag("hidden", Text::ArgHidden))
                .arg(only())
                .arg(json()),
        )
        .subcommand(sub("info", Text::CmdInfo).arg(app()).arg(json()))
        .subcommand(
            sub("launch", Text::CmdLaunch)
                .arg(value("profile", Text::ArgProfile))
                .arg(app())
                .arg(
                    Arg::new("args")
                        .num_args(0..)
                        .trailing_var_arg(true)
                        .allow_hyphen_values(true)
                        .value_parser(value_parser!(std::ffi::OsString))
                        .help_heading("Arguments")
                        .help(h(Text::ArgArgs)),
                ),
        )
        .subcommand(
            sub("search", Text::CmdSearch)
                .arg(
                    Arg::new("terms")
                        .required(true)
                        .num_args(1..)
                        .help_heading("Arguments")
                        .help(h(Text::ArgTerms)),
                )
                .arg(json()),
        )
        .subcommand(
            sub("updates", Text::CmdUpdates)
                .arg(flag("all", Text::ArgAllUpdates))
                .arg(json()),
        )
        .subcommand(
            sub("install", Text::CmdInstall)
                .arg(
                    Arg::new("package")
                        .required(true)
                        .help_heading("Arguments")
                        .help(h(Text::ArgPackage)),
                )
                .args([dry_run(), plan_json()]),
        )
        .subcommand(
            sub("upgrade", Text::CmdUpgrade)
                .arg(app().required(false).help(h(Text::ArgUpgradeApp)))
                .arg(value("manager", Text::ArgManager).conflicts_with("app"))
                .arg(flag("no-aur", Text::ArgNoAur))
                .args([dry_run(), plan_json()]),
        )
        .subcommand(
            sub("remove", Text::CmdRemove)
                .arg(app())
                .arg(flag("unneeded", Text::ArgUnneeded))
                .args([dry_run(), plan_json()]),
        )
        .subcommand(
            sub("catalog", Text::CmdCatalog)
                .arg(
                    Arg::new("terms")
                        .num_args(0..)
                        .help_heading("Arguments")
                        .help(h(Text::ArgWords)),
                )
                .arg(flag("refresh", Text::ArgRefresh).conflicts_with_all(["terms", "json"]))
                .arg(json()),
        )
        .subcommand(sub("upstream", Text::CmdUpstream).arg(app()).arg(json()))
        .subcommand(sub("draft", Text::CmdDraft).arg(app()))
        .subcommand(
            sub("check-entry", Text::CmdCheckEntry).arg(
                Arg::new("files")
                    .required(true)
                    .num_args(1..)
                    .value_parser(value_parser!(std::path::PathBuf))
                    .help_heading("Arguments")
                    .help(h(Text::ArgFiles)),
            ),
        )
        .subcommand(sub("log", Text::CmdLog).arg(json()))
        .subcommand(sub("doctor", Text::CmdDoctor).arg(json()))
        .subcommand(
            sub("menu", Text::CmdMenu).arg(
                Arg::new("remove")
                    .long("remove")
                    .action(ArgAction::SetTrue)
                    .help(t(Text::ArgMenuRemove)),
            ),
        )
        .subcommand(
            sub("classify", Text::CmdClassify).arg(app()).arg(
                Arg::new("type")
                    .required(true)
                    .help_heading("Arguments")
                    .value_parser(PossibleValuesParser::new(KINDS))
                    .hide_possible_values(true)
                    .help(h(Text::ArgKind)),
            ),
        )
        .subcommand(sub("favorite", Text::CmdFavorite).arg(app()))
        .subcommand(sub("unfavorite", Text::CmdUnfavorite).arg(app()))
        .subcommand(
            sub("note", Text::CmdNote)
                .arg(app())
                .arg(position("text", Text::ArgNote).required(false)),
        )
        .subcommand(
            sub("tag", Text::CmdTag)
                .arg(app())
                .arg(position("collection", Text::ArgCollection)),
        )
        .subcommand(
            sub("untag", Text::CmdUntag)
                .arg(app())
                .arg(position("collection", Text::ArgCollection)),
        )
        .subcommand(
            sub("export", Text::CmdExport)
                .arg(only())
                .arg(flag("favorites", Text::ArgOnlyFavorites))
                .arg(flag("notes", Text::ArgWithNotes)),
        )
        .subcommand(
            sub("import", Text::CmdImport)
                .arg(
                    position("file", Text::ArgSelection)
                        .value_parser(value_parser!(std::path::PathBuf)),
                )
                .arg(dry_run()),
        )
        .subcommand(sub("hide", Text::CmdHide).arg(app()))
        .subcommand(sub("unhide", Text::CmdUnhide).arg(app()))
        .subcommand(
            sub("add", Text::CmdAdd).arg(
                Arg::new("path")
                    .required(true)
                    .help_heading("Arguments")
                    .value_parser(value_parser!(std::path::PathBuf))
                    .help(h(Text::ArgPath)),
            ),
        )
}

#[cfg(test)]
mod tests {
    #[test]
    fn definition_is_consistent() {
        super::command().debug_assert();
    }
}
