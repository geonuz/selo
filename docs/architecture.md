# Architecture

selo is a [Tauri 2](https://tauri.app) app: a Rust engine split into small
crates, a thin desktop shell, and a React interface that talks to the engine
through one contract.

```
 React interface (src/)
   │  CullApi: commands + events (src/lib/contract.ts)
   ├─ tauri  invoke + Tauri events ──────► src-tauri (desktop shell) ──┐
   ├─ http   POST /invoke/<command>, SSE ► cull-cli serve (dev) ───────┤
   └─ mock   simulated engine, in the browser                          ▼
                             cull-engine: library, pipeline, search, export, statistics
                               ├─ cull-decode    files, EXIF, RAW previews
                               ├─ cull-ml        ONNX models
                               ├─ cull-analysis  focus, exposure, groups, verdicts, XMP
                               └─ cull-types     shared types
```

## Crates

| Crate | Role |
| --- | --- |
| `cull-types` | The types every crate and the interface share, serialised in camelCase. `final_decision` lives here. |
| `cull-decode` | Scans a folder, reads EXIF, and finds and decodes the JPEG preview embedded in each RAW. RAWs are never demosaiced. [README](../crates/cull-decode/README.md) |
| `cull-ml` | Runs the neural networks with ONNX Runtime, after checking each file's SHA-256. [README](../crates/cull-ml/README.md), [models](models.md) |
| `cull-analysis` | Classic image analysis: focus, motion, exposure, hashes, groups, scores, verdicts, XMP sidecars. [Every rule](../crates/cull-analysis/README.md) |
| `cull-engine` | What the shell and the CLI drive. `commands::dispatch` maps every command of the contract to a method. |
| `cull-cli` | The `pelli-cull` binary: `analyze` for the terminal, `serve` for the interface in a browser. |
| `src-tauri` | The desktop shell: one invoke handler, the asset protocol that serves previews, native dialogs, the redacted log file, the app updates (`updates.rs`). |

### Inside `cull-engine`

| Module | Role |
| --- | --- |
| `lib.rs` | `Engine`: projects, their state in memory, background analyses |
| `store.rs` | The library, one SQLite database |
| `pipeline.rs` | The analysis: decode, measure, store, decide |
| `query.rs` | Event words the search model does not know, into English |
| `export.rs`, `export/` | File list, CSV, contact sheet, ZIP, copy, XMP, moving the rejects |
| `modelpack.rs`, `modelpack/` | Downloading and checking the AI models |
| `stats.rs` | Statistics across every project |
| `settings.rs`, `system.rs` | Settings; cores, memory, background priority, keeping the computer awake |
| `view.rs`, `commands.rs` | The JSON of the contract and its dispatcher |
| `redact.rs` | Removes home folders and URL queries from log lines |

## From a folder to a selection

1. **Open.** `open_folder` scans the folder and creates or reuses a project. A
   RAW and its JPEG twin are one photo. Folders holding the export marker
   (`.pelli-instant-export`) are skipped, so what an export wrote is not read
   again. A photo that disappears from disk is hidden, not forgotten: its marks
   come back with it.
2. **Measure.** Workers decode each preview to at least 1440 px, write a 480 px
   thumbnail, measure focus, motion, exposure and hashes on 1024 px, then run
   the models. Small faces are read on a more detailed decode.
3. **Store.** One thread writes results in batches and sends
   `analysis-photo` and `analysis-progress`. A photo whose file and models have
   not changed is not measured again.
4. **Decide.** `cull-analysis` groups similar shots, splits the event into
   scenes, scores each photo and proposes Keep, Alternate, Maybe or Reject,
   within the target number when there is one. `recompute` reruns only this
   step, on the stored measures.
5. **Review.** `final_decision` is the user's flag when there is one, the
   proposal otherwise. Changing the criteria never touches a user's flag.
6. **Export.** Every file is written under a temporary name and renamed into
   place.

| Proposal | Shown as | Flag | Key |
| --- | --- | --- | --- |
| Keep | Selected | `pick` | R |
| Alternate | Alternative | `alternative` | E |
| Maybe | To review | `review` | W |
| Reject | Rejected | `reject` | Q |

## The interface

React 19, [HeroUI](https://heroui.com), Tailwind CSS 4, Zustand and TanStack
Virtual, bundled by Vite.

| Path | Role |
| --- | --- |
| `src/lib/contract.ts` | Every command, event, type and error code |
| `src/lib/api/` | The three transports: `tauri.ts`, `http.ts`, `mock/` |
| `src/lib/review/` | Pure review logic: decisions, filters, selection, keyboard |
| `src/lib/i18n/` | Korean and English messages; `en.ts` is the reference |
| `src/store/` | Zustand stores: app, analysis, review, workspace (with the comparison), export, pack, preferences |
| `src/components/` | Screens, by feature |

Photos reach the interface as URLs served by Tauri's asset protocol, limited to
the preview cache and the folders the user opened.

## Where data lives

| What | Where |
| --- | --- |
| Library: projects, measures, marks, settings | `%APPDATA%\app.selo.desktop\library.sqlite` |
| AI models | `%APPDATA%\app.selo.desktop\models\` |
| Backups made before a project is removed or restored | `%APPDATA%\app.selo.desktop\backups\` |
| Thumbnails, and screen-size copies of the photos opened (4 GB at most, in `large\`) | `%LOCALAPPDATA%\app.selo.desktop\previews\` |
| Log, 5 MB, 3 rotations kept | `%LOCALAPPDATA%\app.selo.desktop\logs\selo.log` |

The portable ZIP carries `portable.txt` next to `selo.exe`. When that file is
there, the shell puts all of the above, and the WebView2 profile, in `data\`
beside it.

A portable copy updates itself (`src-tauri/src/updates/portable.rs`): it unpacks
the signed ZIP in `.update\`, runs the new `selo.exe --self-check`, then renames
the old files into `.update\` and the new ones into place. If a file cannot be
replaced, all of them go back. The next start deletes `.update\`. Files the ZIP
does not have stay.

The log file holds only the records of the models and the start-up. Photo and
folder names never reach it.

## Names kept from Pelli Instant

The `.pelli-instant-export` marker and the `pelli:` XMP namespace keep folders
and sidecars written by Pelli Instant recognised. The `pelli-cull` binary and
the `PELLI_CULL_*` test variables keep their names too.
