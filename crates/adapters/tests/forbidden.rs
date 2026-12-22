//! Options no code path may ever contain, checked on the sources.

use std::fs;

#[test]
fn native_safeguards_are_never_bypassed() {
    let mut files = 0;
    for dir in [
        "src",
        "../core/src",
        "../tuiverse/src",
        "../tuiverse/src/ui",
    ] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            files += 1;
            let text = fs::read_to_string(&path).unwrap();
            for word in text.split(['"', '`', ' ', '\n']) {
                let bad = [
                    "--noconfirm",
                    "--overwrite",
                    "--nodeps",
                    "--skipreview",
                    "--yes",
                    "--assume",
                    "--force",
                    "--allow-unauthenticated",
                    "--allow-downgrades",
                    "--allow-remove-essential",
                    "--allowerasing",
                    "--delete-data",
                    "--nogpgcheck",
                    "--no-gpg-check",
                    "--purge",
                    "--zap",
                    "--ignore-dependencies",
                ]
                    .iter()
                    .any(|b| word.starts_with(b))
                    || word.starts_with("-Rdd")
                    || word.starts_with("-Rc")
                    || word == "-y"
                    // Databases without the update: partial updates later.
                    || (word.starts_with("-Sy") && !word.contains('u'));
                assert!(!bad, "{}: {word}", path.display());
            }
        }
    }
    assert!(files > 15);
}
