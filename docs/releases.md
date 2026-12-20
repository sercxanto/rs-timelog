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

The [workflow](../.github/workflows/ci.yml) runs on pull requests, on pushes to `main` and on
version tags: formatting, Clippy and the Rust tests on Linux, Windows and macOS, the checks of the
user interface, the compatibility test, and then the packages for all three systems, uploaded as
artifacts of the run. `rs-timelog-cli` is built there too and uploaded as separate artifacts,
`rs-timelog-cli-<runner>`. Cargo runs with `--locked`, so commit `Cargo.lock` along with every
change of dependencies. Dependabot proposes updates of Cargo and npm packages and of the actions
weekly. Pin every external action to a full commit SHA and keep its release version in an
inline comment, so reviews and Dependabot updates remain readable.

Pushes and pull requests that change nothing but documentation (Markdown files, `docs/`,
`LICENSE`) start no run; tags always do. A branch pushed without a pull request is not tested: open
a draft pull request for that.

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

The workflow then builds the packages and creates a GitHub release with the matching section of
`CHANGELOG.md` as notes and the files listed in the [installation guide](installation.md#packages),
without the command line tool. It fails if tag and version differ, if `CHANGELOG.md` has no section
for the version or the section is empty, or if one of the files is missing. A pull request that
changes `Cargo.toml` already fails (job `changelog`) when the version has no section, so a
forgotten changelog costs no tag. The names of these files and of those of the command line tool are written out in the
workflow, so change them there and in the installation guide together.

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
build without caches. The tag-only publication path has run end to end for `v0.1.0-rc.1`
([evidence](history/acceptance.md#release-010-rc1-2026-12-06)); install checks of released files
are still among the [open points](open-points.md). Do not push a tag as part of ordinary
development.
