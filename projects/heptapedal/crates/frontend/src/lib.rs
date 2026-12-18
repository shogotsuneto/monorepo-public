//! Wasm entry point for the browser bundle (`//projects/heptapedal:site` builds it).
//!
//! This is intentionally tiny: it exposes the `#[wasm_bindgen]` `hydrate`
//! function that the generated `HydrationScripts` call once the bundle loads,
//! mounting `hepta_app::App` onto the server-rendered DOM. All real UI lives in
//! `hepta-app`.

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    use app::*;
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
