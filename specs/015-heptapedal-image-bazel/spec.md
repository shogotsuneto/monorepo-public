# Feature Specification: Build heptapedal's Application Image with Bazel

**Feature Branch**: `feature/015-heptapedal-image-bazel`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "Integrate heptapedal, part 3a: build the application image with Bazel and make the local Kind cluster work again. Publishing and releases are part 3b." The picture was shared in the conversation with the maintainer (2026-12-18, translated from Japanese), who agreed to the split.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Build the application image and check its contents | CI, and anyone running the repository's tests | Automatic, part of the ordinary test run |
| Put the image into the local cluster and apply the charts | Person, on their own machine | The one command they used before (`make cluster-up`) |
| One check at the end: bring the cluster up on macOS and open the page | Person (maintainer) | One paste-in block |
| Fix what that check finds | Agent in the container | Automatic |

**Worked example**: In: the server and the agent authorization server as built and tested by the
repository's build, the optimized site with its hash file, the two sets of migrations, and the
migration command. Out: one image that starts the server on port 3000 as user 10001, serves pages
whose stylesheet, script and wasm answer 200, runs either set of migrations with the chart's existing
command lines, and starts the agent authorization server from the path the chart already uses. The
person runs `make cluster-up` in the deploy directory and opens `http://localhost:8088`: the login
page appears, styled, as before the import.

**Manual work left to a person**: The host check, once, by the maintainer (confirmed in the
conversation): a local cluster needs their machine's container runtime, which the agent container
does not have.

**Secrets and private strings**: The cluster's secrets come from the person's environment at apply
time, as today; nothing new. The image holds no secret.

## Clarifications

### Session 2026-12-18

- Q: One spec for images, charts and releases, or two? → A: Two. This one builds the image and
  restores the local cluster; publishing, release tags and the choice of registry names are part 3b.
- The four viewpoints were settled with the picture: see "Who Does What". Inputs: none typed, the
  image is made from build outputs. Secrets: none new.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The image is made from what the tests ran (Priority: P1)

The application image is assembled by the repository's build from the same server, site and
migrations that the tests use, instead of a separate container build that compiles everything again
with other tools.

**Why this priority**: The old build recipe no longer works here at all, and an image compiled a
second way is not the thing that was tested.

**Independent Test**: Build the image target and run its check: it lists the expected files, user,
port, environment and start command; change one of them and the check fails.

**Acceptance Scenarios**:

1. **Given** a clean checkout, **When** the repository's tests run, **Then** the image is built and
   its contents are checked, with no container runtime needed.
2. **Given** the image, **When** it is started with a database and the required settings, **Then**
   the server answers on port 3000 and the page's stylesheet, script and wasm answer 200.
3. **Given** the image, **When** the chart's migration command lines are run in it, **Then** both sets
   of migrations are found and applied.
4. **Given** a file missing from the image, a wrong user, or site file names that do not match the
   hash file, **When** the tests run, **Then** they fail and say what is wrong.

---

### User Story 2 - The local cluster works again with one command (Priority: P1)

A person brings up the local cluster with the command they used before the import, on macOS or
Linux, and gets the application running from the image built here.

**Why this priority**: It is the only way to try the charts and the image together before anything
is published, and it has been broken since the import.

**Independent Test**: On the maintainer's Mac, `make cluster-up` and open the page.

**Acceptance Scenarios**:

1. **Given** a machine with the documented tools, **When** the person runs `make cluster-up`, **Then**
   the cluster comes up, the migrations run, and `http://localhost:8088` shows the login page.
2. **Given** a running cluster and a code change, **When** the person runs the documented command
   again, **Then** the cluster runs the new image.
3. **Given** the options that exist today (routing through the gateway, the agent authorization
   server switched on, the application taken from a published artifact), **When** they are used,
   **Then** they behave as before.

---

### User Story 3 - The documents say what works (Priority: P2)

The notes "does not build from this repository yet" go, and the project's documents describe the
image and the local cluster as they now are.

**Independent Test**: Search the project for those notes and for instructions that name the old
build tool: none is left where this change made them wrong.

**Acceptance Scenarios**:

1. **Given** the project's README, agent notes and deploy documents, **When** read after this change,
   **Then** every command about the image and the local cluster works as written.
2. **Given** the repository's README, **When** read, **Then** the roadmap says what is done and that
   publishing and releases are next.

### Edge Cases

- The person's machine is a Mac: the image must still hold Linux programs for the cluster's nodes.
- The cluster's nodes and the image have different processor types: the command fails with a clear
  message or builds the right one; it never loads an image that cannot start.
- No container runtime (the agent container, CI): the image is still built and checked; only loading
  it into a cluster needs one.
- The embeddings image: still built from its own recipe by the same command; unchanged.
- A build without optimization: the image always holds the optimized site and server, whatever mode
  the person's other builds use.
- Images published earlier by the source repository keep working with the "published artifact"
  option; this change publishes nothing.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The repository's build MUST produce the application image from its own outputs: the
  server, the agent authorization server, the optimized site and its hash file, both sets of
  migrations, and the migration command.
- **FR-002**: The image MUST keep the interface the charts use today: the paths of the two programs
  and of both migration directories, the migration command by name, port 3000, user 10001, and the
  settings that make the server find the site and emit hashed file names.
- **FR-003**: Everything the image is made from MUST be pinned: the base it starts from by digest,
  and the migration command by version, under the repository's one-version rule.
- **FR-004**: The repository's tests MUST check the image's contents and settings (FR-002) without a
  container runtime, and fail with a message that names what is wrong.
- **FR-005**: Building the image twice from the same commit SHOULD give the same image; where it does
  not, the plan says why and what it costs.
- **FR-006**: `make cluster-up` and `make images` MUST work on macOS (Apple Silicon) and on Linux and
  put the image built here into the cluster; the person's commands do not change.
- **FR-007**: The existing options of the local cluster (routing, the agent authorization server,
  published artifacts for the application or embeddings) MUST keep working.
- **FR-008**: The old build recipe for the application image MUST be removed, with the ignore file
  that only served it. The embeddings image's recipe stays.
- **FR-009**: The project's documents and the repository's README MUST describe the new state
  (User Story 3). Publishing, release tags and registry names stay out, for part 3b.
- **FR-010**: The check of the database connection over TLS against the real database (left open by
  specs/009-heptapedal-bazel-build) stays for part 3b; this spec says so and does not close it.
- **FR-011**: Any new tool a person needs on their machine MUST be named in the documents; any new
  download the build needs MUST be pinned by checksum, and a domain the agent container's firewall
  blocks is reported to the maintainer, not worked around.

### Key Entities

- **Application image**: the one image that runs the server, the agent authorization server and the
  migrations. Same contents and interface as the image the source repository published.
- **Local cluster**: the Kind cluster and its charts, driven by the deploy directory's Makefile.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a clean checkout, the ordinary test run builds and checks the image; nothing else
  is needed to know the image is well-formed.
- **SC-002**: On the maintainer's Mac, one command brings up the cluster and the login page loads,
  styled, with no error in the browser console.
- **SC-003**: After a one-line change in a page, getting it into the running cluster takes at most
  5 minutes on the maintainer's Mac with a warm cache.
- **SC-004**: An ordinary pull request's CI stays under 10 minutes with `main`'s cache.
- **SC-005**: No document says the image or the local cluster "does not build from this repository".

## Assumptions

- The image keeps the layout of the source's image, so the charts need no change beyond comments.
- The image is built for Linux on the processor type of the machine that builds it (arm64 on Apple
  Silicon, x86-64 in CI), as the source's local build did. Which types are published is part 3b's.
- How a Mac produces Linux programs (building for Linux directly, or running the build inside a Linux
  container) is decided in the plan; either way the person's command stays `make cluster-up`.
- The embeddings image stays a container recipe: it only downloads a model into a third-party image.
- The migration command is built from source at a pinned version, like the wasm-bindgen command in
  part 2.
- Charts are not packaged or linted by the build in this part; they are applied from the directory
  as today.
- CI does not start a cluster. The image's check reads the image; the host check covers the cluster.
- Work that can only be done after the merge (CI time with `main`'s cache, SC-004) is tracked in an
  issue, not a task.
