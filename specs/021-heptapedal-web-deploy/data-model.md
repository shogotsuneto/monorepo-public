# Data Model: the chart's values for the frontend

No data is stored. The "model" is the `heptapedal-app` chart's values this change adds or uses
(research R3, R4, R5); defaults as in `values.yaml`.

## New: `web`

| Value | Default | Meaning |
|---|---|---|
| `web.enabled` | `false` | Renders the frontend's Deployment, Service and routes |
| `web.host` | `""` | The frontend's host name (required when `web.enabled`); locally `web.localhost` |
| `web.image.repository` | `heptapedal/web` | Set by publishing to `ghcr.io/shogotsuneto/monorepo-public/heptapedal-web` |
| `web.image.tag` | `local` | Set by publishing to the run's image tag |
| `web.image.pullPolicy` | `IfNotPresent` | As the app's |
| `web.replicas` | `1` | |
| `web.resources` | requests like the app's | Set in `values.yaml` |
| `web.httpRoute.parentRefs` | `[]` | Empty: the app's `httpRoute.parentRefs` |
| `web.httpRoute.annotations` | `{}` | As agent-auth's |

## Used as they are

| Value | Used for |
|---|---|
| `secretName` | `SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY`, one by one |
| `cookieSecure` | `HEPTA_COOKIE_SECURE`, the same as the core's |
| `service.port` | The core's Service port, in `HEPTA_CORE_URL`; also the frontend's Service port |
| `ingress.enabled`, `httpRoute.enabled`, `httpRoute.parentRefs`, `httpRoute.hostnames` | Which routes render, where the frontend's HTTPRoute attaches |
| `securityContext`, `podSecurityContext`, `imagePullSecrets` | The same for the frontend's pod |

## Rules

- `web.enabled` with an empty `web.host`: the render fails, naming `web.host`.
- `web.enabled` without any routing on: the Deployment and Service render, no route (reachable only
  inside the cluster).
