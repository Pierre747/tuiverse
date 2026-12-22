//! Turns evidence into a verdict. The first applicable rule wins.

use crate::model::{Classification, Confidence, Evidence, Interface};

pub fn classify(
    user: Option<Interface>,
    catalog: Option<Interface>,
    evidence: Vec<Evidence>,
) -> Classification {
    let any = |f: fn(&Evidence) -> bool| evidence.iter().any(f);
    let (interface, confidence) = if let Some(i) = user {
        (i, Confidence::Manual)
    } else if let Some(i) = catalog {
        (i, Confidence::Confirmed)
    } else if any(|e| matches!(e, Evidence::KnownNotApp(_))) {
        (Interface::Cli, Confidence::Probable)
    } else if any(|e| matches!(e, Evidence::DesktopTerminal(_))) {
        (Interface::Tui, Confidence::Probable)
    } else if any(|e| matches!(e, Evidence::DesktopGraphical(_))) {
        (Interface::Gui, Confidence::Probable)
    } else if any(|e| {
        matches!(
            e,
            Evidence::CursesFunction(_)
                | Evidence::TuiFramework(_)
                | Evidence::TuiDependency(_)
                | Evidence::AlternateScreen
                | Evidence::CatalogCommandName(_)
        )
    }) {
        (Interface::Tui, Confidence::Probable)
    } else {
        (Interface::Unknown, Confidence::Unknown)
    };
    Classification {
        interface,
        confidence,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Evidence::*;

    #[test]
    fn rules_apply_in_order() {
        let curses = || CursesFunction("initscr".into());
        let cases = [
            (
                Some(Interface::Cli),
                Some(Interface::Tui),
                vec![curses()],
                Interface::Cli,
                Confidence::Manual,
            ),
            (
                None,
                Some(Interface::Hybrid),
                vec![curses()],
                Interface::Hybrid,
                Confidence::Confirmed,
            ),
            (
                None,
                None,
                vec![DesktopGraphical("/a".into()), curses()],
                Interface::Gui,
                Confidence::Probable,
            ),
            (
                None,
                None,
                vec![curses()],
                Interface::Tui,
                Confidence::Probable,
            ),
            (
                None,
                None,
                vec![
                    KnownNotApp("fish".into()),
                    DesktopTerminal("/a".into()),
                    curses(),
                ],
                Interface::Cli,
                Confidence::Probable,
            ),
            (
                None,
                None,
                vec![TerminfoOnly],
                Interface::Unknown,
                Confidence::Unknown,
            ),
            (
                None,
                None,
                vec![Script("python3".into())],
                Interface::Unknown,
                Confidence::Unknown,
            ),
            (None, None, vec![], Interface::Unknown, Confidence::Unknown),
        ];
        for (user, catalog, evidence, interface, confidence) in cases {
            let c = classify(user, catalog, evidence);
            assert_eq!(
                (c.interface, c.confidence),
                (interface, confidence),
                "{c:?}"
            );
        }
    }
}
