# Contract: the frontend's image

What the chart relies on. `//projects/heptapedal/web:image_test` checks each line (research R1, R2).

| What | Value |
|---|---|
| Server | `/app/projects/heptapedal/web/server.js` (Next's standalone server) |
| Static files | `/app/projects/heptapedal/web/.next/static/` |
| Node | `/usr/local/bin/node`, the version pinned in `MODULE.bazel` |
| Command | `["/usr/local/bin/node", "server.js"]` |
| Working directory | `/app/projects/heptapedal/web` |
| User | `10001:10001` |
| Port | `3000/tcp` |
| Settings | `PORT=3000`, `HOSTNAME=0.0.0.0`, `NODE_ENV=production`, `NEXT_TELEMETRY_DISABLED=1` |
| Read when it runs | `SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY`, `HEPTA_CORE_URL`, `HEPTA_COOKIE_SECURE` (spec 019) |
| Shell | none |
| Label | `org.opencontainers.image.source` = the repository's address |

With its own loader and libraries, the server starts and answers `GET /login` with `200` (checked
without a container runtime, like the core's image).

Local tag: `heptapedal/web:local`. Targets: `:image` (OCI layout), `:image_load` (output group
`tarball`), `:image_push` (publishing only). Linux only.
