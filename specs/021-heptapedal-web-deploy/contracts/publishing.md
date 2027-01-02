# Contract: publishing, the additions

Spec 016's contract (`specs/016-heptapedal-publish/contracts/publishing.md`) holds, with these
additions (research R8).

| What | Name |
|---|---|
| Frontend's image | `ghcr.io/shogotsuneto/monorepo-public/heptapedal-web` (private, like the others) |

- The frontend's image gets the same tags as the core's image in the same run: `sha-<commit>` and
  `main` after a merge, `X.Y.Z[-<pre>]` after a release tag.
- The published chart sets `web.image.repository` to the frontend's image's name and `web.image.tag`
  to that tag; `web.enabled` stays `false`.
- `stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG WEB_IMAGE_REPOSITORY`: writes
  the two `web.image` values too (the tag is the same `IMAGE_TAG`); exits 1 if a line it must change
  is not found exactly once.
- The development workflow also runs after a merge that changes `pnpm-lock.yaml` or
  `pnpm-workspace.yaml`.
- Each run checks the frontend's image (`//projects/heptapedal/web:image_test`) before pushing
  anything.
