//! What replaces TUIverse itself: the files of a release, their checksums, and
//! the command that installs a package from a file.

use std::path::Path;

use tuiverse_core::adapter::PlanError;

use crate::command::{output, privileged, quiet, system_program, text, within, words};
use crate::download::PATIENCE;

/// Package of TUIverse and command that installs a newer file, for the managers
/// whose packages the project builds. `None`: someone else makes that package.
pub fn installer(manager: &str, package: &str) -> Option<Result<Vec<String>, PlanError>> {
    let (program, args): (_, &[&str]) = match (manager, package) {
        ("pacman", "tuiverse-bin") => ("pacman", &["-U", "--"]),
        ("apt", "tuiverse") => ("apt-get", &["install", "--"]),
        // The program is static: no repository is needed, nor awaited.
        ("dnf", "tuiverse") => ("dnf", &["install", "--disablerepo=*", "--"]),
        ("zypper", "tuiverse") => (
            "zypper",
            // Our files are not signed, and it would stop there.
            &["--no-refresh", "install", "--allow-unsigned-rpm", "--"],
        ),
        _ => return None,
    };
    let Some(program) = system_program(program) else {
        return Some(Err(PlanError::MissingTool(program.into())));
    };
    Some(privileged(&program).map(|p| words(&p, args)))
}

/// Whether openSUSE installed this file, from the package of the project. There
/// is no adapter for it.
pub fn is_from_zypper(file: &Path) -> bool {
    let (Some(rpm), Some(_)) = (system_program("rpm"), system_program("zypper")) else {
        return false;
    };
    let args = ["-qf".as_ref(), "--qf".as_ref(), "%{NAME}".as_ref()];
    let out = output(&rpm, &[&args[..], &[file.as_os_str()]].concat());
    text(out, false).is_ok_and(|name| name == "tuiverse")
}

/// Whether the command of [`installer`] did install. zypper also gives a code to
/// advice: 102 and 103 to restart something, 106 for a repository left aside.
pub fn installed(command: &[String], code: Option<i32>) -> bool {
    let zypper = command.iter().any(|w| w.ends_with("/zypper"));
    code == Some(0) || zypper && matches!(code, Some(102 | 103 | 106))
}

/// Of a file, in lowercase hexadecimal.
pub fn sha256(file: &Path) -> Result<String, String> {
    let program = system_program("sha256sum").ok_or("sha256sum: not found")?;
    let out = within(PATIENCE, || text(output(&program, &[file]), false))?;
    // A backslash comes first when the name of the file had to be escaped.
    let sum = out.trim_start_matches('\\').split_whitespace().next();
    Ok(sum.unwrap_or_default().to_owned())
}

/// One file of `archive`, a `.tar.gz`. Nothing is written.
pub fn unpack(archive: &Path, member: &str) -> Result<Vec<u8>, String> {
    let program = system_program("tar").ok_or("tar: not found")?;
    let (dir, name) = archive.parent().zip(archive.file_name()).ok_or("path")?;
    let mut command = quiet(&program);
    // By its name alone: tar takes what precedes a colon for a machine.
    command.current_dir(dir).arg("-xzOf").arg(name).arg(member);
    let out = crate::command::bounded(command, PATIENCE, crate::download::LARGEST);
    let out = out.map_err(|e| e.to_string())?.ok_or("tar: too slow")?;
    match out.status.success() {
        true => Ok(out.stdout),
        false => Err(text(Ok(out), false).err().unwrap_or_default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_of_others_are_left_to_them() {
        for (manager, package) in [("pacman", "tuiverse"), ("cargo", "tuiverse"), ("apt", "x")] {
            assert!(installer(manager, package).is_none());
        }
    }

    #[test]
    fn advice_of_zypper_is_not_a_failure() {
        let command = |p: &str| vec!["/usr/bin/sudo".to_owned(), p.to_owned()];
        let (zypper, dnf) = (command("/usr/bin/zypper"), command("/usr/bin/dnf"));
        assert!(installed(&zypper, Some(106)) && installed(&dnf, Some(0)));
        assert!(!installed(&zypper, Some(4)) && !installed(&zypper, None));
        assert!(!installed(&dnf, Some(106)));
    }

    #[test]
    fn sums_and_archives() {
        let dir = std::env::temp_dir().join(format!("tuiverse-own-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a:b")).unwrap();
        let file = dir.join("a:b/x");
        std::fs::write(&file, "abc").unwrap();
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(&file).unwrap(), sum);
        let tar = system_program("tar").unwrap();
        let made = std::process::Command::new(tar)
            .current_dir(dir.join("a:b"))
            .args(["-czf", "t.tar.gz", "x"])
            .status();
        assert!(made.unwrap().success());
        let archive = dir.join("a:b/t.tar.gz");
        assert_eq!(unpack(&archive, "x").unwrap(), b"abc");
        assert!(unpack(&archive, "y").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
