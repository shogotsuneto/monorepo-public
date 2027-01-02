# Contract: what the chart renders for the frontend and for `/v1`

Checked by `//projects/heptapedal/deploy:chart_test` (research R3–R6). `<fullname>` is the chart's
`app.fullname`; values in [../data-model.md](../data-model.md).

## Always (frontend on or off)

| Object | What changes |
|---|---|
| Service `<fullname>-no-route` | New, when `ingress.enabled`: selects no pod, port `service.port` |
| Ingress `<fullname>` | Gains path `/v1` (`Prefix`) → `<fullname>-no-route`; path `/` unchanged |
| HTTPRoute `<fullname>` | Gains a rule `PathPrefix /v1` with no `backendRefs`; the `/` rule unchanged |

Nothing else differs from the chart before this change with `web.enabled: false`.

## With `web.enabled: true`

| Object | Contents |
|---|---|
| Deployment `<fullname>-web` | The image from `web.image`; port `3000`; env `HOSTNAME=0.0.0.0`, `HEPTA_CORE_URL=http://<fullname>:<service.port>`, `HEPTA_COOKIE_SECURE=<cookieSecure>`, `SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` from `secretName` by `secretKeyRef`; no `envFrom`; probes `GET /login` |
| Service `<fullname>-web` | Port `service.port` → `3000` |
| Ingress `<fullname>-web` | When `ingress.enabled`: host `web.host`, path `/` → `<fullname>-web` |
| HTTPRoute `<fullname>-web` | When `httpRoute.enabled`: `hostnames: [web.host]`, parents `web.httpRoute.parentRefs` or else `httpRoute.parentRefs`, `PathPrefix /` → `<fullname>-web` |

## From outside, once applied

| Request | Answer |
|---|---|
| `/v1`, `/v1/...` on any host | An error from the route (Ingress `503`, Gateway its own), never the core's |
| Any other path on the app's host | The core, as before |
| Any path on `web.host` | The frontend |
