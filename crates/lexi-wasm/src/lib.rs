//! WebAssembly binding of `lexi-core`, used by the editor view in the Tauri window.

use wasm_bindgen::prelude::wasm_bindgen;

/// The version of the editor engine.
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    lexi_core::version().to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_core_version() {
        assert_eq!(super::engine_version(), lexi_core::version());
    }
}
