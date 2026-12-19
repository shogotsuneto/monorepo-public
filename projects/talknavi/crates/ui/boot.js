// Loads the wasm and starts the app. A file of its own: the page's content security policy allows
// scripts from the app itself only, not scripts written inside the page.
import init, { start } from "./talknavi_ui.js";

await init();
start();
