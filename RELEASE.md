# Release

1. Update `CHANGELOG.md` with the new version and date
2. Bump the version in `Cargo.toml`
3. Run `cargo check` to update `Cargo.lock`
4. Commit: `git commit -am "Release v0.X.0"`
5. Push the commit and wait for CI, Build Windows included: `git push`
6. Tag and push the tag: `git tag v0.X.0 && git push origin v0.X.0`

   Or create the tag on GitHub: **Releases → Draft a new release**, new tag
   `v0.X.0` on `main`, then publish without attaching files. The
   [manual release workflow](.github/workflows/manual-release.yml) removes that
   empty release again, and the real one appears when the builds are done.

Pushing the tag triggers the [release workflow](.github/workflows/release.yml),
which uses [cargo-dist](https://opensource.axo.dev/cargo-dist/) to build
binaries for all targets, sign their provenance and create a GitHub Release.
Never replace the files of a published release; publish a new version instead.

Anyone can check a download with
`gh attestation verify <file> --repo Edocsil90/tesla_auth`.

## Upgrading dist

`release.yml` is generated from `dist-workspace.toml`, so the version pin can't
be bumped by editing either file — `dist plan` fails any PR that does. Let dist
do it:

1. Install dist X.Y.Z locally and run `dist init --yes`: it sets the pin to the
   running version and regenerates `release.yml`.
2. Run `dist plan` as a sanity check.

To move an action to a newer commit, change it under
`[dist.github-action-commits]` in `dist-workspace.toml` and run `dist generate`.

A [scheduled workflow](.github/workflows/cargo-dist-update.yml) opens an issue
when a new release is available.
