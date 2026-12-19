# Contract: the application image

What the charts rely on. `//projects/heptapedal:image_test` checks each line.

| What | Value |
|---|---|
| Server | `/app/hepta`, the default command |
| Agent authorization server | `/app/hepta-agent-auth` |
| Site | `/app/site/` (`pkg/hepta.<hash>.{js,wasm,css}`, `favicon.svg`), built with `-c opt` |
| Hash file | `/app/hash.txt`, beside the server |
| Migrations | `/app/migrations/*.sql`, `/app/agent-auth/migrations/*.sql` |
| Migration command | `sqlx` on `PATH` (`/usr/local/bin/sqlx`) |
| User | `10001:10001` |
| Working directory | `/app` |
| Port | `3000/tcp` |
| Settings | `LEPTOS_OUTPUT_NAME=hepta`, `LEPTOS_SITE_ROOT=site`, `LEPTOS_SITE_PKG_DIR=pkg`, `LEPTOS_SITE_ADDR=0.0.0.0:3000`, `LEPTOS_ENV=PROD`, `LEPTOS_HASH_FILES=true` |
| Shell | none: commands are given as lists |

Local tag: `heptapedal/app:local`, as the chart's default values expect.

Targets: `:image` (OCI layout), `:image_load` (output group `tarball`: the archive for
`kind load image-archive` or `docker load`).
