# Contract: what is published, and under which names

Registry: `ghcr.io`. Packages (private):

| What | Name |
|---|---|
| Image | `ghcr.io/shogotsuneto/monorepo-public/heptapedal-app` |
| Chart | `oci://ghcr.io/shogotsuneto/monorepo-public/charts/heptapedal-app` |

## After a merge to `main` that changes the application

| Artifact | Version or tag | Moves? |
|---|---|---|
| Image | `sha-<commit, 7 characters>` | no |
| Image | `main` | yes |
| Chart | `<next>-dev.g<commit, 7 characters>` | no |
| Chart | `0.0.0-main` | yes |

Both charts set `image.repository` to the image's name, `image.tag` to `sha-<commit>`,
`image.pullPolicy` to `IfNotPresent`, and `appVersion` to `sha-<commit>`.

`<next>`: the patch after the highest tag `heptapedal/vX.Y.Z` (final releases only), or the chart's
committed `version` if that is higher or no such tag exists.

## After a tag `heptapedal/vX.Y.Z` or `heptapedal/vX.Y.Z-<pre>`

| Artifact | Version or tag |
|---|---|
| Image | `X.Y.Z[-<pre>]` |
| Chart | `X.Y.Z[-<pre>]`, with `image.tag` and `appVersion` the same |
| Release page | titled with the tag; marked pre-release for `-<pre>` |

Refused: a tag whose commit is not on `main`; a version whose chart and release page both exist.
A run for a version that is partly published does only what is missing.

## `version.sh`

```text
version.sh dev COMMITTED_VERSION COMMIT < tags     # one tag name per line
version.sh release TAG
```

Prints `key=value` lines: `version` and `image_tag`; for `dev` also `moving_version` and
`moving_image_tag`; for `release` also `prerelease` (`true` or `false`). Exits 1 with a message when the tag or a version is not of the expected form.

## `stamp_chart.sh`

```text
stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG
```

Copies the chart to `OUT_DIR` and writes the five values above. Exits 1 if a line it must change is
not found exactly once. Changes nothing in `CHART_DIR`.
