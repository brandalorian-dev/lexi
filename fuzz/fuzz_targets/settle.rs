//! A file whose blocks are all written in Lexi's form, as if every one had been edited,
//! keeps its content and does not change again (ADR-0010, guarantees 1 and 2).
#![no_main]

use lexi_core::markdown::{read, write};
use lexi_fuzz::assert_reads_back;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let file = read(text);
    let once = assert_reads_back(&file.document, &file.source.without_blocks(), None);
    let again = read(&once);
    let twice = write(&again.document, &again.source.without_blocks());
    assert_eq!(twice, once);
});
