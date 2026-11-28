# Releasing RSPlayspace

| | GitHub build | Steam build |
|---|---|---|
| Built by | `.github/workflows/release.yml`, job `github` | same workflow, job `steam` (off for now) |
| Cargo features | default | `--features steam` |
| Updates | None in the app: RSPlayspace has no network access at all. Testers download the new zip. | Steam updates it. |
| Testers | Pre-releases (`v0.1.0-beta.1`) | A Steam beta branch (default `testers`) |

## Cutting a GitHub release

1. Set the version in the root `Cargo.toml` (`[workspace.package] version`).
2. Write the release notes in `docs/releases/<tag>.md` (e.g.
   `docs/releases/v0.1.0-beta.1.md`), the same way as RSOverlay's: for
   testers and users, not a commit list. Install steps, what's new, known
   issues, how to report problems; no "please test" checklists.
   **Visual changes get screenshots**: render them (`rsplayspace --screenshot
   <dir>`, see `docs/store`), commit them (refresh `docs/store/` or add
   `docs/releases/<tag>/`), and link them pinned to the tag:
   `![Caption](https://raw.githubusercontent.com/affectioned/RSPlayspace/<tag>/docs/store/<file>.png)`.
   (While the repository is private, those images only show for people
   with access to it.)
3. Tag and push. **Pushing the tag publishes the release straight away.**

   ```sh
   git tag v0.1.0-beta.1          # tester build (GitHub pre-release)
   git push origin v0.1.0-beta.1

   git tag v0.1.0                 # everyone
   git push origin v0.1.0
   ```

4. The workflow checks the tag against the Cargo version (a `-beta.N` /
   `-rc.N` suffix is allowed), runs the tests and clippy, builds
   `--release` with the full tag and commit stamped in (dashboard footer,
   `rsplayspace --version`, the log), zips `rsplayspace.exe` with the
   README and licences, and publishes the release with your notes and a
   SHA-256 file.

## What testers do

Unzip anywhere and run `rsplayspace.exe` once with SteamVR running. It
registers itself with SteamVR (starting with SteamVR from then on, which
SteamVR's Startup / Shutdown settings can turn off) and appears as a tab
in the SteamVR dashboard. Settings live in `%APPDATA%\RSPlayspace`.

## Turning on the Steam upload (later)

Once the Steamworks app exists: create the depot and a beta branch, a
build account limited to this app, its base64 `config.vdf`, then in
GitHub › Settings › Secrets and variables › Actions add the secrets
`STEAM_USERNAME`, `STEAM_CONFIG_VDF` and the variables `STEAM_APP_ID`,
`STEAM_BETA_BRANCH` (optional) and `STEAM_ENABLED=true`. Every tag then
also uploads a `--features steam` build to the beta branch; going live
stays a manual step in Steamworks.
