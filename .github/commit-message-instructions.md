# Commit messages

Write a [Conventional Commit](https://www.conventionalcommits.org) for the staged changes only.
`scripts/next-version.sh` reads the type to pick the next release version, and
`scripts/release-notes.sh` turns the subject into a line of the release notes.

## Subject

- Format: `type(scope): summary`. The scope is optional.
- Write the summary in plain words for users, in the imperative, lowercase, without a full stop,
  in 72 characters or fewer. Example: `fix: keep the caret after Undo`.
- Leave out file names, function names and implementation detail; say what changes for the user.

## Type

Pick the type from what the staged changes do:

| Type | Use for | Version bump |
| --- | --- | --- |
| `feat` | Something new a user can see or do | minor |
| `fix` | A bug a user could hit | patch |
| `feat!` or `fix!` | A breaking change, such as a new preferences format | major (minor while 0.x) |
| `refactor` | Code changed without changing behaviour | patch |
| `perf` | Faster or lighter, same behaviour | patch |
| `test` | Tests only | patch |
| `build` | `Cargo.toml`, `Cargo.lock`, `build.rs`, toolchain | patch |
| `ci` | `.github/workflows/` and release scripts | patch |
| `docs` | Only `.md` files, `docs/` or issue templates | patch |
| `chore` | Housekeeping such as `.gitignore` | patch |

A push to `main` releases only when it changes the app; pushes that touch only docs, `.md`
files or editor settings don't release whatever the type says. One release takes the biggest
bump among its commits.
- Mark a breaking change with `!` and explain it in a `BREAKING CHANGE:` footer.
- Add a `Release-As: X.Y.Z` footer only when the owner asks for a specific version, such as
  1.0.0; it overrides the bump and must be newer than the last release.
- When the staged changes mix types, use the one that matters most to users (`feat` over `fix`
  over the rest).

## Scope

Optional. Use one area when the change stays inside it: `platform`, `providers`, `core`, `app`,
`update`, `setup`, `windows`, `macos`, `release`, `ci`.

## Body

Optional. Leave a blank line after the subject, then explain why in a few short lines wrapped at
72 characters. Never include drafts, provider output, credentials or window titles.
