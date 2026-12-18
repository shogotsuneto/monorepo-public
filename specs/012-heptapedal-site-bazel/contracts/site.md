# Contract: The Site and the Command That Serves It

## `//projects/heptapedal:site`

Outputs, under `bazel-bin/projects/heptapedal/`:

```text
site/
├── favicon.svg                 # copied from public/
└── pkg/
    ├── hepta.<h_js>.js         # wasm-bindgen's script (--target web)
    ├── hepta.<h_wasm>.wasm     # the browser half
    └── hepta.<h_css>.css       # Tailwind's output for style/input.css
hash.txt
```

- `<h_…>`: the first 16 lowercase hex digits of the SHA-256 of that file's contents.
- `hash.txt`, one line per file, in this order:

  ```text
  js: <h_js>
  wasm: <h_wasm>
  css: <h_css>
  ```

  This is the format `leptos` and `leptos_meta` read (0.8). It sits outside `site/`, so the server
  does not serve it.
- The same sources give the same files on every build (spec FR-002a).
- Default build: no optimizer, Tailwind not minified. `-c opt`: `wasm-opt -Oz` and minified CSS.
- Output groups `clippy_checks` and `rustfmt_checks` hold the lint results of `frontend` and
  `app_hydrate` built for wasm; `--config=lint` asks for them.

## `//projects/heptapedal:site_test`

Passes when every file above exists and is not empty, `pkg/` holds exactly three files, each name
matches its line in `hash.txt`, and each hash matches the file's contents.

## `bazel run //projects/heptapedal:serve`

Builds the server and the site, then starts the server with:

| Variable | Value unless already set in the shell |
|---|---|
| `LEPTOS_OUTPUT_NAME` | `hepta` |
| `LEPTOS_SITE_ROOT` | the built `site/` |
| `LEPTOS_SITE_PKG_DIR` | `pkg` |
| `LEPTOS_HASH_FILES` | `true` |
| `LEPTOS_HASH_FILE_NAME` | the absolute path of the built `hash.txt` |
| `LEPTOS_SITE_ADDR` | `127.0.0.1:3000` |

Everything else (`DATABASE_URL`, `RUST_LOG`, …) comes from the shell, as with `cargo-leptos`.
Build modes: `-c dbg`, `-c opt`. Arguments after `--` go to the server.
