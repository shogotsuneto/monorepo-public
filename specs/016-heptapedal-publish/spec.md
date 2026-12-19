# Feature Specification: Publish heptapedal's Image and Chart, and Make Releases

**Feature Branch**: `feature/016-heptapedal-publish`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Integrate heptapedal, part 3b: publish the application image and chart, and make releases." The picture was shared in the conversation with the maintainer (2026-12-19, translated from Japanese), who said to go on.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Publish a development version of the image and the chart after each merge to `main` that touches the application | CI, on `main` only | Automatic |
| Make a release | Person (maintainer) | Pushes one tag, `heptapedal/vX.Y.Z` |
| Publish the release's image and chart, create the release page, propose the next version | CI, on the tag | Automatic; the person merges the proposed version change |
| Try what was published in the local cluster | Person, on their own machine | The existing option of the cluster command (`APP=remote`) |
| Check the database connection over TLS against the real database | Person (maintainer), where the application really runs | One documented step, once |
| Write the workflow files | Agent in the container prepares them; the person pushes them | The repository's rule for `.github/workflows/` |

**Worked example**: In: a pull request that changes a page is merged to `main`. Out: the image
built by the repository's build (the one `image_test` checks), published under a version that names
the commit, such as `0.3.7-dev.abc1234`, and the chart at the same version, pointing at exactly that
image. The person sees the new version in the repository's package list. Later they push the tag
`heptapedal/v0.3.7`: the same image and chart appear as `0.3.7`, a release page is created, and a
pull request proposes `0.3.8` as the version to work toward. A pull request, from a fork or not,
publishes nothing.

**Manual work left to a person**: pushing the release tag (the decision to release); pushing the
workflow files; a one-time setting of the published packages, if their visibility or access cannot
be set by the workflow; the TLS check, which needs the real database.

**Secrets and private strings**: the publishing workflows use the token GitHub gives each run,
limited to writing packages (and, on a release, to creating the release and the version proposal).
No stored secret is added. The workflows run on `main` and on release tags only.

## Clarifications

### Session 2026-12-19

Open, to be asked before planning:

- the names of the published packages, and whether they are public;
- whether versions continue from the chart's current one;
- whether the embeddings image and chart are published by this change;
- whether the optimized build gets link-time optimization, as the source's release build had
  (specs/015-heptapedal-image-bazel/research.md, R4), decided on measurements.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every merge publishes what was tested (Priority: P1)

After a merge to `main` that changes the application, its image and chart are published as a
development version, without anyone doing anything.

**Why this priority**: nothing can be deployed from this repository until something is published,
and the source repository's publishing stopped with the import.

**Independent Test**: merge a change to the application; a new development version of the image and
of the chart exists, and the chart installs that image in the local cluster with the existing option.

**Acceptance Scenarios**:

1. **Given** a merge to `main` that changes the application's code, migrations, styles, chart or
   build, **When** the workflow finishes, **Then** an image and a chart exist under a version that
   names the commit, and the chart points at that image.
2. **Given** the same merge, **When** the workflow finishes, **Then** a moving development version
   points at the newest one, so that "the latest from `main`" can be installed without knowing the commit.
3. **Given** a merge that changes only documents or other projects, **When** CI runs, **Then**
   nothing is published.
4. **Given** a pull request, **When** its checks run, **Then** nothing is published and no token
   that could publish is available to it.
5. **Given** the published image, **When** its contents are compared with what `image_test` checked
   for that commit, **Then** they are the same build, not a second one made another way.

---

### User Story 2 - A release is one tag (Priority: P2)

The maintainer pushes a tag; the release's image and chart are published under that version and
cannot be replaced afterwards.

**Why this priority**: releases are what a real deployment pins; they build on the first story.

**Independent Test**: push a release tag on a test version; the artifacts and the release page
appear; pushing the same version again changes nothing and fails.

**Acceptance Scenarios**:

1. **Given** the chart's version is X.Y.Z, **When** the tag `heptapedal/vX.Y.Z` is pushed, **Then**
   the image and the chart are published as X.Y.Z, and a release page is created.
2. **Given** a tag whose version differs from the chart's, **When** it is pushed, **Then** the run
   fails before publishing anything and says which two versions differ.
3. **Given** a version that was already published, **When** its tag is pushed again, **Then** the
   run refuses to replace it.
4. **Given** a final release, **When** the run finishes, **Then** a pull request proposes the next
   version to work toward; for a pre-release tag (`-rc.1`), none is proposed.
5. **Given** a tag of another project or another form, **When** it is pushed, **Then** this
   project's release does not run.

---

### User Story 3 - The documents say how to publish and release from here (Priority: P3)

The project's documents describe publishing and releasing as they work in this repository, and no
longer as history of the source repository.

**Why this priority**: the documents currently say "nothing is published from this repository yet"
and link to workflows that do not run here.

**Independent Test**: read the deploy README's sections on published artifacts and on releases, and
follow them.

**Acceptance Scenarios**:

1. **Given** the deploy README, **When** a person follows "trying the published artifacts", **Then**
   the commands work with what this repository publishes.
2. **Given** the repository README's list of projects not yet integrated, **When** this change is
   merged, **Then** heptapedal's entry reflects what is still missing, or is gone if nothing is.

---

### User Story 4 - The database connection over TLS is checked once (Priority: P3)

Since the import, connections to the database use another TLS library than the source did
(specs/009-heptapedal-bazel-build/research.md). It has never been tried against the real database.

**Why this priority**: it is the one known risk in running an image from here for real; it can only
be checked by the person, with the real database.

**Independent Test**: the person runs the documented step against the real database and reports
whether the application connects.

**Acceptance Scenarios**:

1. **Given** a published image and the real database's address, **When** the person runs the
   documented step, **Then** the migrations command or the server connects, or the failure and its
   message are reported and handled.

### Edge Cases

- Two merges close together: the newer publication wins the moving version; each commit's own
  version stays.
- A release run is never cancelled half-way by another run.
- A publication fails after the image was pushed and before the chart: a rerun completes it; for a
  release, the refusal to replace must not block the rerun from finishing what is missing.
- The token GitHub gives a run cannot write to a package that another repository created.
- A pull request opened by the workflow's own token does not start CI: the version proposal says so.
- Images published earlier by the source repository stay as they are.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: After a merge to `main` that changes the application's inputs, CI MUST publish the
  image built by `//projects/heptapedal:image` and the application's chart, under a version made of
  the chart's version, a development marker and the commit, and under a moving development version.
- **FR-002**: The published chart MUST point at the image published by the same run, by a reference
  that does not move.
- **FR-003**: Pushing a tag `heptapedal/vX.Y.Z` (or `heptapedal/vX.Y.Z-<pre>`) MUST publish the
  image and the chart at that version and create a release page; the run MUST fail before
  publishing if X.Y.Z differs from the chart's committed version.
- **FR-004**: A released version MUST NOT be replaced: the run refuses when it already exists.
- **FR-005**: After a final release, CI MUST propose, as a pull request, the next patch version in
  the chart.
- **FR-006**: Nothing a pull request can trigger may publish, and the publishing workflows MUST run
  on `main` and on release tags only, with the least permissions that work (constitution IV).
- **FR-007**: The publishing workflows MUST NOT add a stored secret.
- **FR-008**: What can be checked without publishing (the version rules, the chart as packaged, the
  image as pushed) MUST be checked by the ordinary tests, so that a mistake is found in a pull
  request and not on `main`.
- **FR-009**: The local cluster's option for published artifacts MUST work with what this
  repository publishes.
- **FR-010**: The project's documents MUST describe publishing and releasing as done here.
- **FR-011**: The TLS check against the real database MUST be documented as one step for the
  person, and its result recorded.

### Key Entities

- **Development version**: the chart's committed version, a development marker and the commit;
  sorts just below the release it leads to.
- **Release**: a tag `heptapedal/vX.Y.Z`, an image and a chart at X.Y.Z, and a release page.
- **Published package**: a named place in the registry for the image, and one for the chart.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After a merge that changes the application, its development version is available
  within 15 minutes, with no manual step.
- **SC-002**: The person brings up the local cluster from published artifacts with the one existing
  command, and the login page loads.
- **SC-003**: A release takes the person one command (pushing the tag) and one review (the proposed
  next version).
- **SC-004**: A pull request cannot publish: its checks hold no permission to write packages.
- **SC-005**: No document says that nothing is published or released from this repository.
- **SC-006**: The TLS check has a recorded result.

## Assumptions

- The registry is GitHub's container registry, as in the source repository.
- Published images are for x86-64 only, as the source's were; the local cluster on Apple silicon
  keeps running them emulated. Other processor types can be added later without changing names.
- The version scheme of the source repository is kept: the chart's committed version is the next
  release; development versions are pre-releases of it.
- The first release from here is made by the maintainer when they choose; this change makes it
  possible and is tried with a pre-release tag at most.
- Work that can only be done after the merge (the first publication from `main`, a first tag) is
  tracked in an issue (specs/013-go-ahead-and-followups).
