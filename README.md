<h1 align="center">
  <img src="public/icon.svg" width="88" alt=""><br>
  selo
</h1>

<h3 align="center">From thousands of photos to the few dozen you love.</h3>

<p align="center">
A free, open-source Windows app for quickly choosing the photos worth keeping.<br>
The AI runs entirely on your PC.
</p>

<p align="center"><b>English</b> · <a href="README.ko.md">한국어</a></p>

<p align="center">
  <a href="#requirements">Requirements</a> ·
  <a href="#install">Install</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#features">Features</a> ·
  <a href="#shortcuts">Shortcuts</a> ·
  <a href="#safety-and-privacy">Privacy</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="#help-and-contributing">Help</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/AI-100%25%20local-dfa24e" alt="100% local AI">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license"></a>
</p>

**selo helps when there are too many photos to choose from.** The AI sets aside missed focus, motion blur and near-identical bursts, then suggests candidates to match your target number. The final choice is always yours. No account, no payment, no upload.

Use it to sort a wedding, a birthday or a trip, to pick photos for an album or to share, or to decide which ones to retouch first.

![The review screen, with two people's votes on the photos](docs/images/review.webp)

<p align="center"><sub>The photos shown are public (CC0). <a href="src/lib/api/mock/photos/CREDITS.md">Credits</a></sub></p>

## Requirements

- **System**: Windows 10 or 11 (x64)
- **Memory**: 8 GB or more
- **Disk**: About 1 GB, 854 MB of it AI models, plus the previews
- **Graphics**: Optional. A DirectX 12 GPU from NVIDIA, AMD or Intel, integrated ones included, makes the analysis 4 to 7 times faster (DirectML).
- **Photos**: JPEG, PNG, TIFF and camera RAW (CR2, CR3, NEF, ARW, RAF, ORF, RW2, DNG, PEF, SRW and more)
- **Languages**: English and Korean

> [!NOTE]
> HEIC/HEIF photos and Canon CR3 files shot in HDR PQ cannot be read yet. There is no macOS or Linux release.

## Install

Pick one from [Releases](https://github.com/geonuz/selo/releases). Both have the same features.

| | Installer | Portable |
| --- | --- | --- |
| File | `selo-windows-x64-setup.exe` | `selo-windows-x64-portable.zip` |
| Start | Run it to install | Extract everything, then run `selo\selo.exe` |
| Your data | Windows user folder | `selo\data`, next to the app |
| Update | Installs itself when you accept | Replaces its own files when you accept; `data` is kept |
| Best for | One PC, every day | No installation, or a USB drive |

The files are not code-signed, so Windows SmartScreen may stop them. Check them against the published `SHA256SUMS`, then choose **More info → Run anyway**. When selo opens, drop your photo folder on the window.

At its first launch selo downloads its AI models from GitHub (854 MB, once). You can pause it, and it resumes where it stopped. After that selo works offline, and an update downloads only the models that changed. It checks GitHub for a new version at launch and every six hours, and installs nothing until you accept.

The installer and the app speak Korean when Windows is displayed in Korean, and English otherwise. You can switch at any time in **Settings › Appearance › Language**.

> [!NOTE]
> The portable version does not run from a folder it cannot write to, such as `Program Files`. It also needs the Microsoft Edge WebView2 runtime: Windows 11 includes it; on Windows 10, [get it from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/) if it is missing. The installer sets it up for you.

<details>
<summary><b>Where files are stored</b></summary>

| What | Where |
| --- | --- |
| Projects, your choices, notes | `%APPDATA%\app.selo.desktop\library.sqlite` |
| AI models | `%APPDATA%\app.selo.desktop\models\` |
| Preview cache (safe to clear) | `%LOCALAPPDATA%\app.selo.desktop\previews\` |
| Logs (no photo or folder names) | `%LOCALAPPDATA%\app.selo.desktop\logs\` |

The portable version keeps all of it in `selo\data\`. The two versions do not share their projects.

</details>

## How it works

1. **Drop a folder.** A RAW and its JPEG count as one photo.
2. **Set a target**, 50 photos for example. The AI balances its suggestions across the time of the photos and the variety of scenes.
3. **Review and correct.** Every photo is Selected, Alternative, To review or Rejected. The AI never changes a choice you made.
4. **Export.** Copy the file names, gather your picks in a folder, or create a list with your notes.

| Loupe | Compare |
| --- | --- |
| ![A photo enlarged, with its scores and note](docs/images/loupe.webp) | ![Similar shots compared at the same zoom](docs/images/compare.webp) |

## Features

| | |
| --- | --- |
| **Sort** | Missed focus, motion blur, closed eyes, too dark or too bright, similar shots, exact duplicates |
| **Choose** | Target number, guided trimming, side-by-side compare, face check for group photos, search in plain words |
| **Choose together** | Two people vote in turn on one PC, then accept every photo you both picked at once |
| **Export** | File names, photo list for Excel (CSV), printable sheet (HTML), ZIP, folder copy, Lightroom XMP |

<details>
<summary><b>Sort</b></summary>

- selo asks **whether retouching can save the photo**. Dark or bright photos are marked `Retouchable`; missed focus, motion blur and closed eyes are marked `Hard to fix`.
- When there is a face, **the sharpness of the eyes** decides. A portrait with a soft background is not mistaken for a blurry photo.
- Similar shots are stacked with the best one on top. Shots that are nearly as good stay as alternatives.
- You can change the sensitivity (Strict, Balanced, Lenient) and the checks at any time. The result updates at once, without a new analysis.
- Every decision comes with its reason and score. All the rules are in [How photos are judged](crates/cull-analysis/README.md).

</details>

<details>
<summary><b>Choose</b></summary>

- **Target number**: always shows how many you have picked and how many are missing or extra.
- **Guided trimming**: goes through the photos of the tab you are in, 4 at a time, to drop the extra ones or bring up alternatives.
- **Compare**: up to 4 photos at the same zoom, with face close-ups that move together. Double-click one to see its scores and the reasons behind them.
- **Face check**: crops every face of a group photo and shows closed eyes and soft faces first.
- **Search**: try "bride bouquet", "birthday cake" or "beach". Korean works just as well.
- **Notes**: write what to remember or to retouch on each photo, such as "album cover?" or "remove the person in the background".
- **Backup**: the `⋯` menu saves your decisions, stars, labels and notes in one file, and brings them back from it.

</details>

<details>
<summary><b>Export</b></summary>

- **Copy file names**: paste them into a message or an email, with or without extensions and notes.
- **Photo list for Excel** `selo-photo-list.csv`: a table with file names, decisions, stars and notes. It also works as a retouching request.
- **Contact sheet** `selo-contact-sheet.html`: one page with thumbnails and notes. Save it as a PDF from your browser.
- **ZIP** `selo-selected.zip`, **file name list** `selo-selection.txt`, or a **copy to a folder**.
- **Lightroom and folder clean-up**: writes stars, labels and flags that Lightroom reads to an `.xmp` next to each RAW, and moves rejected photos to a `_selo_rejected` folder.

</details>

<details>
<summary><b>AI precision</b></summary>

| | Standard | Maximum |
| --- | --- | --- |
| Speed with a GPU | About 25 photos/s | About 10 photos/s |
| Speed without one | About 6 photos/s | About 1.5 photos/s |
| Better at | Most photos | Small faces in groups, telling bursts apart, people seen from behind |

Both use the same download: switch at any time in **Settings › AI analysis**. Speeds were measured on 24-megapixel photos with a Ryzen 7 laptop and its integrated Radeon 780M.

The [models page](docs/models.md) lists every model and explains how to build the converted ones yourself.

</details>

## Shortcuts

Four keys under your left hand sort the photos; the arrow keys only move. Press `?` in the app for the full list.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `Q` | Reject | `←` `→` | Previous / next photo |
| `W` | To review | `Alt`+`←` `→` | Move within similar shots |
| `E` | Alternative | `Space` | Loupe |
| `R` | Select | `Z`, `+` `-` | Zoom |
| `U` | Clear the choice | `F` | Full screen |
| `S` | Select only this one of the burst | `C` | Compare |
| `0`–`5` | Stars | `G` | Expand similar shots |
| `6`–`9` | Red, yellow, green, blue label | `Ctrl`+`F` | Search |
| `Ctrl`+`Z` | Undo | `Ctrl`+`E` | Export |

**In Compare**, the arrow keys (or `1`–`4`) go to a photo, `Q` `W` `E` `R` sort it, `Shift`+`Q` rejects all 4, and `A` `D` show the previous or next 4. `Space` shows one photo with its scores.
**When choosing together**, `Y` votes for, `N` votes against and `Tab` switches person.

## Safety and privacy

- **Your photos never leave your PC.** Analysis, search and statistics all run locally. There is no account, no usage tracking and no advertising.
- **The internet is used only to check GitHub for a new version and to download updates and the AI models**. Updates must carry selo's signature and models must match their SHA-256. Set the environment variable `SELO_DISABLE_UPDATER=1` to turn the update check off.
- **Your originals are never modified.** The only new files in your photo folder are the ones you ask for when exporting (list, CSV, sheet, `.xmp`).
- **Nothing is deleted.** Rejected photos stay where they are. They move to a sub-folder only if you ask for it, and never overwrite a file.
- **Faces are found, not identified.** selo looks only at where a face is, how sharp it is and whether the eyes are open.

> [!WARNING]
> The AI can be wrong. Look through To review and Rejected before you finish, and keep a separate backup of your originals.

## FAQ

<details>
<summary><b>Is it really free?</b></summary>

Yes. There are no paid features, and Maximum precision and search have no limits. The MIT license also lets you modify and redistribute it.

</details>

<details>
<summary><b>What if the AI rejects a good photo?</b></summary>

Press `R` on it in the Rejected tab. If it happens often, set the sensitivity to Lenient or turn off that check. Photos you decided yourself stay as they are.

</details>

<details>
<summary><b>Do I lose my choices if I move the folder or delete photos?</b></summary>

Your choices are saved in selo's library, by each photo's place in the folder. If a photo disappears for a while, its choice comes back with it. If you move the folder itself, it opens as a new project: save a backup from the `⋯` menu first, then restore it there.

</details>

<details>
<summary><b>Does removing a project delete my photos?</b></summary>

No. Only selo's analysis and your choices are removed. Your choices are backed up first: open the folder again, analyse it, then use **Restore from a backup** in the `⋯` menu.

</details>

## Help and contributing

- **Bugs and ideas**: open an [issue](https://github.com/geonuz/selo/issues), in English or Korean. Include your selo and Windows versions, camera and file format. Do not post photos of other people without their consent.
- **Security**: follow the [security policy](SECURITY.md) instead of opening a public issue.
- **Development**: [CONTRIBUTING.md](CONTRIBUTING.md) covers building and testing, [docs/architecture.md](docs/architecture.md) the structure.

## Credits

selo started from **[Pelli Instant](https://github.com/Synapsr/Pelli-Instant)** by [Synapsr](https://github.com/Synapsr), which provides the foundation of the RAW decoding, photo measurements and analysis engine. selo removes the accounts, payments and remote transfers, and reshapes the tool so that anyone can easily choose their favourites among many photos. It is not operated or endorsed by Synapsr.

The AI models, libraries and their licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><sub><a href="LICENSE">MIT License</a> · Copyright © 2026 Synapsr, selo contributors</sub></p>
