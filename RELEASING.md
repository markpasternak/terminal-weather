# Releasing

A merge into `main` that changes the version in `Cargo.toml` publishes that version. Any other merge publishes nothing.

## What you do

1. In one pull request, change three things to the new version, for example `0.12.0`:
   - `version` in `Cargo.toml`
   - the entry of `terminal-weather` in `Cargo.lock`, which `cargo check` updates
   - the heading `## [Unreleased]` in `CHANGELOG.md`, which becomes `## [0.12.0] - 2027-01-31`. The text below it becomes the text of the release
2. Run `./scripts/check.sh`.
3. Merge the pull request when the Quality Gate has passed. The release starts right away, so merge only when it should go out.

New features raise the second number, and fixes alone the third.

## What happens then

| Step | Where |
|---|---|
| Tag `v0.12.0` on the merge, and start the release | `.github/workflows/tag-release.yml` |
| Build for macOS, Linux and Windows | `.github/workflows/release.yml`, set up in `dist-workspace.toml` |
| Create the release on GitHub, with the downloads | the same |
| Update the formula in [homebrew-tap](https://github.com/markpasternak/homebrew-tap) | the same, with the secret `HOMEBREW_TAP_TOKEN` |

It takes 15 to 30 minutes, most of it for the Mac. Both programs for the Mac are built on one machine with Intel, because GitHub is short of Macs. Then check it:

```bash
brew update && brew upgrade terminal-weather
terminal-weather --version
```

The site does not wait for a release. GitHub Pages builds it from `docs/` after every merge.

## When something goes wrong

- **The Mac build was cancelled.** GitHub found no Mac within 15 minutes. Open the run under Actions and choose *Re-run failed jobs*. What is built stays, and nothing is published before all builds are done.
- **"CHANGELOG.md has no section".** The heading for the version is missing, so nothing is tagged or built yet. Merge a pull request that adds it, and the release starts.
- **There is a tag but no release.** Open *Release* under Actions, choose *Run workflow*, and pick the tag instead of a branch.
- **Only Homebrew failed.** The token has probably expired. Make a new one that may write to homebrew-tap, save it as `HOMEBREW_TAP_TOKEN` in the settings of this repository, and choose *Re-run failed jobs*.

You can also push the tag by hand. It starts the same release:

```bash
git fetch origin && git tag -a v0.12.0 -m v0.12.0 origin/main && git push origin v0.12.0
```

Do not create the release on the GitHub website. The workflow makes it, and stops if there is one.
