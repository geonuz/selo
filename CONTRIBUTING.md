# Contributing

Bug reports, fixes and translations are welcome. For anything that changes how
photos are judged or adds a setting, open an issue first: a better default
beats a new option.

## Set up

You need Windows 10 or 11 (x64), [Rust](https://rustup.rs) (the version comes
from `rust-toolchain.toml`), the Visual Studio C++ build tools, Node.js 22 and
pnpm 10.

```powershell
pnpm install
pnpm dev            # the interface in a browser, with a simulated engine
pnpm models         # the Standard AI models, about 222 MB, checksums verified
pnpm app            # the desktop app
```

`pnpm dev` needs neither Rust nor the models and covers most interface work.
To drive the real engine from a browser, run
`cargo run --release -p cull-cli -- serve` and `pnpm dev:bridge`.
`cargo run --release -p cull-cli -- analyze <folder>` sorts a folder in the
terminal without touching your library.

| Variable | Effect |
| --- | --- |
| `SELO_MODELS` | Folder the app reads the Standard models from |
| `SELO_MODELS_BASE_URL` | Mirror that serves the model files as `<base>/<file name>` |
| `RUST_LOG` | Log level of the app and the CLI |

## Check your change

CI runs these on Windows for every pull request:

```powershell
pnpm lint; pnpm typecheck; pnpm test; pnpm build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --features cull-ml/directml -- -D warnings
cargo test --workspace
```

Tests that need the models or sample photos print `SKIP` when those are absent.
`scripts/fetch-samples.sh` and `scripts/fetch-calibration-photos.sh` download
freely licensed samples into `samples/`, which git ignores.

If you change a threshold or a verdict, run
`cargo run --release -p cull-analysis --example calibrate` before and after, and
put both results in the pull request.

## Code rules

**Let the code and the tools speak.** A comment is kept only for a fact the
code cannot state: a file format, a third-party quirk, a safety argument, the
source of a measured constant. Not for what the next line does, why something
is unfinished, or what used to be there.

| Instead of a comment | Use |
| --- | --- |
| "ignored on purpose" | `ignoreFailure` / `notifyError` in the interface, `log_failure` in Rust |
| "this argument means…" | a named struct or constant |
| "lint is wrong here" | `#[expect(…, reason = "…")]` or `// biome-ignore <rule>: <reason>` |
| "keep in sync with…" | a test that compares both sides |

English is the default language of the project: code, documents, issues and
releases. `README.ko.md` is the Korean README; change both together. The
installer and the app follow the Windows display language, Korean or English.

Three tests hold the two languages together: `contract.test.ts` (commands),
`licences.test.ts` (model credits) and `i18n.test.ts` (every message exists in
Korean and English, is shown somewhere, and names only files the export writes).

Also:

- Never modify or delete an original photo. Writes go through a temporary file
  and a rename.
- No network call except the update check, its download and the Maximum pack.
- Models must be under a permissive licence: no non-commercial, GPL or AGPL
  weights. Add the file to `models/manifest.json` with a pinned URL, its size
  and SHA-256, and credit it in `THIRD_PARTY_NOTICES.md` and
  `src/lib/licences.ts`.
- Never commit photos, model files or secrets.

## Commits and pull requests

Use [Conventional Commits](https://www.conventionalcommits.org) (`feat:`,
`fix:`, `docs:`, `refactor:`, `chore:`). Keep a pull request to one subject,
and add before and after screenshots for interface changes.

## Release

1. Set the version in `package.json`, `src-tauri/tauri.conf.json` and the
   workspace `Cargo.toml`, and describe it in `CHANGELOG.md`. That section
   becomes the release notes and the announcement in the app; Korean bullets go
   in a `<details><summary>한국어</summary>` block at its end.
2. Run `node scripts/probe-model-origins.mjs`: every model must answer at its
   origin. `rfdetr-seg-small-384-w16.onnx` and `retinaface-r50-w16.onnx` come
   from this repository's `models-v1` release
   ([how to build them](docs/models.md#converted-models)). The workflow refuses
   to release while a model is missing.
3. Push a `v*` tag. `release.yml` builds the NSIS installer and the portable
   ZIP and publishes both with their SHA-256 and `latest.json`, which running
   copies read to find the update. To try the build without
   publishing, run the workflow by hand and download its artifact.

Updates, installer and ZIP alike, are signed with the key in the repository secrets
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Installed
and portable copies accept no other key: if it is lost, everyone has to install
the next version by hand.

Publish only files built by the workflow: a local build embeds the paths of
your computer, user name included.

Read [docs/architecture.md](docs/architecture.md) for how the parts fit
together.
