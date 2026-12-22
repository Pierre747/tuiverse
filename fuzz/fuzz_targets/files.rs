//! Files of the user or of other programs, and what ends up on the terminal.
#![no_main]

use tuiverse_core::{catalog::Catalog, desktop, selection::Selection, text::printable};

libfuzzer_sys::fuzz_target!(|text: &str| {
    desktop::parse("/x.desktop".as_ref(), text);
    let _ = Catalog::parse(&[("x", text)]);
    if let Ok(s) = Selection::parse(text) {
        let again = toml::to_string(&s).expect("what was read can be written");
        assert!(Selection::parse(&again).is_ok());
    }
    assert!(!printable(text).chars().any(char::is_control));
});
