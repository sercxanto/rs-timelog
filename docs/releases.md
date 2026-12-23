# Packages and releases

[Contributor guide](../CONTRIBUTING.md) · [Development](development.md) · [Testing](testing.md)

## Packages

In the dev container, this builds the `.deb` and the AppImage for the architecture of the machine
into `$CARGO_TARGET_DIR/release/bundle/`:

```sh
mise -C app exec -- npm run tauri build -- --locked
```

Local packages are for testing. Official ones come from the CI only.

Run the relevant [package smoke tests](testing.md#package-smoke-tests) after package changes.
The [installation guide](installation.md#packages) owns the desktop download and package-file table.
The separate [CLI guide](cli.md#getting-the-tool) lists command-line artifacts.

## CI and releases

The [CI workflow](../.github/workflows/ci.yml) runs the following jobs and uploads the
installable desktop packages as run artifacts.

| Event | Shared checks, Linux and Windows | macOS | Publish |
| --- | --- | --- | --- |
| Pull request | Run | On request in a separate run | No |
| Push to `main` | Run | Run | No |
| Push of a `v*` tag | Run | Run | After all required jobs succeed |
| Manual run on a selected branch or tag | Skip | Run | No |

The shared jobs cover frontend checks, tool lockfiles, the changelog and gtimelog compatibility.
Linux and Windows each run Rust checks and end-to-end tests before building their packages.
Both can deliver installable PR packages while macOS is queued or unavailable. Each platform
also uploads a separate `rs-timelog-cli-<runner>` artifact. The
[testing guide](testing.md#package-smoke-tests) lists the native checks and desktop artifact names.

Pushes to `main` and pull requests that touch only Markdown files, `docs/` or `LICENSE` start no run.
Open a draft pull request to test a branch outside `main`. Cargo runs with `--locked`, so commit
`Cargo.lock` with dependency changes. Dependabot proposes updates weekly. Pin external actions
to full commit SHAs and include the release version in an inline comment.

### Request a macOS run

On GitHub, open **Actions**, select **CI**, choose **Run workflow** and select the PR branch.
From the command line, use `gh workflow run ci.yml --ref <branch>`. GitHub enables the manual
trigger once `workflow_dispatch` is on the default branch. The selected branch or tag supplies
the commit to check. A maintainer testing a fork PR must select a branch in this repository
containing the reviewed commit.

Open the manual run in **Actions** to see its macOS job, warnings and artifacts. The run uses
one macOS runner and is optional for merging the PR. See [GitHub's manual workflow trigger](https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-workflow-runs/manually-running-a-workflow).

### Publish a release

Releases stay in the `0.x` series for now. A release is made by a tag:

1. Set `version` under `[workspace.package]` in the root `Cargo.toml`, the only place where it is
   written. Then update `Cargo.lock`:

   ```sh
   cargo update --workspace
   ```

2. Draft the changelog section for that version from the commits since the latest tag:

   ```sh
   mise run changelog
   ```

   This prepends a section `## [<version>] - <date>` to [CHANGELOG.md](../CHANGELOG.md), with the
   groups Added, Changed and Fixed. Dependabot pull requests appear only as one line,
   `Dependency updates: …`; `docs`, `ci`, `test` and other `chore` commits are left out. The draft is
   only a start: edit the section by hand, because it becomes the notes of the GitHub release.

3. Commit `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md` and get the commit into `main`.
4. Before tagging, check that the section is still there, because a change that touches only Markdown
   files starts no CI run and so no `changelog` job:

   ```sh
   .github/scripts/changelog-section.sh "$(.github/scripts/workspace-version.sh)" > /dev/null
   ```

   Then tag that commit `v<version>`, for example `v0.1.0-rc.1` for version `0.1.0-rc.1`, and push the tag.

Only the push of a matching `v*` tag can publish. After the shared checks, all three desktop jobs
and Linux package smoke tests succeed, the workflow creates the GitHub release with the matching
`CHANGELOG.md` section and the six desktop files from that run. See the
[installation guide](installation.md#packages) for the file list. The release step fails if tag
and version differ, if the changelog section is missing or empty, or if one of the files is
missing. The `changelog` job catches a missing version section in a pull request before tagging.
Update package filenames in the workflow and the installation guide together.

A later correction of `CHANGELOG.md` does not change a release that is already published. Change its
notes with `gh release edit v<version> --notes-file <file>`.

Versions follow [Semantic Versioning](https://semver.org/). A pre-release version, one with a
suffix such as `0.1.0-rc.1`, becomes a GitHub **prerelease**: public and downloadable, but not
marked as the latest release. A version without suffix, such as `0.1.0`, becomes a regular
release. Either way the tag job publishes immediately, so a trial tag publishes too.

Inside the `.deb`, the CI writes such a version with a tilde (`0.1.0~rc.1`), because in Debian
versions a hyphen starts the package revision and dpkg would otherwise order `0.1.0-rc.1` after
`0.1.0`. [deb-version.sh](../.github/scripts/deb-version.sh) does this after the Tauri build; the
file name keeps the hyphen. A local `tauri build` does not run it.

A tag that has been pushed to GitHub is never reused, not even after a failed tag run: fix the
problem, raise the version (for example to `0.1.0-rc.2`) and tag that. A partially created
release may be deleted, its tag stays.

`--verify-tag` makes the job fail instead of creating a tag that is missing on GitHub. Tag runs
restore and save no caches, so the packages are built from scratch. A running tag run is never
cancelled; a newer run of the same tag waits for it, and GitHub keeps only the newest waiting
run. A new push to a pull request cancels its older run. Every job has a time limit, sized for a
build without caches. The previous workflow published `v0.1.0-rc.1`
([evidence](history/acceptance.md#release-010-rc1-2026-12-06)). Exercise the publication guards
with local fixtures and reserve `v*` tag pushes for releases.
