# Releasing

The rules `/release` and `/page` follow. The page is https://hojte.net/hojte-audio/ and the downloads are GitHub releases.
The code is GPL-3.0-or-later, which the VST3 bindings require of a VST3 binary that is handed
out; the Højte name and logo are kept out of it (`NOTICE.md`).

Run by `/release`. In short: the version is set in `Cargo.toml`, the changelog gets a `## <version>` section, the
page is brought up to the release with `/page release <version>`, and the release goes in through a
`release/<version>` pull request, then a tag `v<version>`, which `release.yml` builds and publishes. The page's sound
and look (`site/audio/`, `site/img/`) change only in a release commit. The weekly `/release-prep` prepares that pull
request when a release is due, as a draft with auto-merge off; `/release` finishes it and, on Rasmus's "ship it", merges and tags (see "Readiness"). `/release-review` looks at
each release 7 and 28 days after it (`docs/agents/automation.md`).

The piano viz releases on its own, with `/piano-release`: a tag `piano-v<version>` on `main`, which `piano.yml` builds
and publishes. Its releases are never marked latest, since the plugins' page links their zips through
`releases/latest/download/`, and `scripts/health.sh` counts only the `v*` releases.

## Readiness

A release pull request is a draft until its description's `## Ready to ship` has every box ticked, each
with its proof, and the `Release ready` check (`scripts/release-ready.sh`) is green. Nobody but the person who
did a box ticks it. The boxes, in order; `/release-prep` writes them and `/release` finishes them, every one by
an agent (the cloud, or a Remote Control session on Rasmus's PC), none left for Rasmus:

- [ ] `scripts/check.sh` passes, and `scripts/page-check.sh links` holds
- [ ] The changelog section matches the pull requests merged since the last tag (grouped by plugin, house voice)
- [ ] The `Release` workflow run on `release/<version>` is green, `Test the installer` included (run link)
- [ ] A screenshot of each plugin whose look changed or is new, taken with `scripts/screenshots.ps1` on the PC,
  committed to the branch and looked at (image paths, and what was seen)
- [ ] The bundles built on Windows and `cargo xtask check-art` passes
- [ ] The real-machine lines a PC can answer, run (also ticked on the issue "Checks on a real machine")
- [ ] Every doubt the prep run listed is settled, and how

Then **one gate**: Rasmus says "ship it", which covers the merge and the tag. Under `## After the merge` stands the
tag (a Remote Control session on the PC pushes it; the cloud cannot) and the check that `release.yml` published.
What no session can do (a Mac, a listen) goes under `## Not checked`, with a link and no box, and never holds a release.

1. Set the version in `Cargo.toml` (`[workspace.package]`) and run `cargo check --workspace` so
   `Cargo.lock` follows
2. Add a `## <version>` section to `CHANGELOG.md`: it becomes the text of the release
3. Rendered sound examples are dropped (2026-11-14): the page has none, so `scripts/site-audio.sh` is not run.
   If a plugin's look changed, or it is new, run `scripts/screenshots.ps1 <plugin>` and look at what it took
4. Run `/page release <version>` so the page describes exactly that version: new plugins,
   controls tables, sound examples
5. Commit on a branch `release/<version>` and merge it through a pull request (`main` is
   protected). Then tag the merge commit `v<version>` and push the tag. `release.yml` tests,
   builds for Windows, macOS (Intel and Apple Silicon in one binary, signed ad hoc) and Linux,
   refuses a bundle without its artwork (`cargo xtask check-art`), and publishes the zips

- The zips are named `<BundleName>-<windows|macos|linux>.zip`, without a version: the page
  links to `releases/latest/download/<name>`, so these names never change
- The Linux job also makes `HojtDSP-linux.zip` (all six, with `install.sh`; `scripts/package.sh`), versionless like the rest
- The macOS job also makes `HojtDSP-macos.pkg` (`installer/macos/build-pkg.sh`: pkgbuild and productbuild, unsigned,
  its payload listed against `bundler.toml` by `installer/macos/check-payload.sh`). It is untested on a Mac, and the publish
  step says so in the release notes and the page says so, until somebody with a Mac has installed it
  and reported; remove those lines then
- A release also carries `HojtDSP-Setup.exe` (the Windows installer, built by `release.yml`, tested on
  the runner by `installer/test-installer.ps1`) and `SHA256SUMS.txt` of every asset. Both names are versionless,
  and the page's download section links both through `releases/latest/download/` (`scripts/page-check.sh links`
  checks the names against `installer/hojt-dsp.iss` and `scripts/checksums.sh`)
- Before a tag: the `Release` workflow run on the release branch (by hand, or from the pull request that
  touches the installer) is green, its `Test the installer` step included. A tag over a red installer test
  publishes an installer nobody has seen install, so it waits
- To see the zips without releasing, run the Release workflow by hand (Actions tab) and take
  them from the run's artifacts
- `Cargo.lock` is committed so a release is built from the crates that were tested
- The page uses the plugins' colours (`ui/theme.rs`) and fonts (copies in `site/fonts/`). Body
  text never sits on the paint: cream on orange or teal is too weak at that size
- The page is published from `main` and the downloads are the latest release, so
  `site/audio/` and `site/img/` only change in the commit of a release, or to catch up with the
  release that is out: a branch that changes a sound or a look leaves them alone, or the page
  shows what nobody can download yet
- Sound examples in `site/audio/` are MP3s (`ffmpeg -codec:a libmp3lame -q:a 4`) of files from
  the `render_*` tests, never made by hand. The table in `scripts/site-audio.sh` says which
  render each one is. An example that has not changed comes out the same to the byte. The one
  exception is the Pitch Shifter's four (`pitch-riff*.mp3`): recordings of the plugin in a DAW,
  as played and shifted down, which `scripts/site-audio.sh` leaves alone
- An example can be our own playing through the plugin: the recording or MIDI file goes in
  `site-sources/` and its name in that table. The sound is still made by the script
- Screenshots in `site/img/` are the standalone windows at their own size, taken by
  `scripts/screenshots.ps1` (it builds each one, opens it and captures its inside), never drawn
  or generated. It needs a display at 100 % scaling and stops otherwise
