// Loads the wasm and starts the app. A file of its own: the page's content security policy allows
// scripts from the app itself only, not scripts written inside the page.
//
// The wasm is fetched, so the policy's connect-src must allow the app itself. When it did not, the
// window stayed white and said nothing (specs/014-talknavi-transcript/research.md, R2): whatever
// stops the start is now written in the window.
const boot = document.getElementById("boot");
try {
  const { default: init, start } = await import("./talknavi_ui.js");
  await init();
  start();
  boot.remove();
} catch (error) {
  boot.className = "problem";
  boot.textContent = `The window could not start: ${error}`;
}
