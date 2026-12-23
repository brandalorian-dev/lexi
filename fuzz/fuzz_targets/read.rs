//! Any text can be read, and is written back exactly (ADR-0010, guarantees 3 and 4).
#![no_main]

use lexi_core::markdown::{read, write};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let file = read(text);
    file.document.check_invariants().unwrap();
    let written = write(&file.document, &file.source);
    if text.contains('\r') {
        // Line endings become all of one kind, the first one's.
        let lines = |t: &str| t.replace("\r\n", "\n").replace('\r', "\n");
        assert_eq!(lines(&written), lines(text));
        assert_eq!(write_again(&written), written);
    } else {
        assert_eq!(written, text);
    }
});

fn write_again(text: &str) -> String {
    let file = read(text);
    write(&file.document, &file.source)
}
