<h1 align="center">
  <img src="public/icon.svg" width="88" alt=""><br>
  selo
</h1>

<h3 align="center">From thousands of event photos to the few dozen worth retouching.</h3>

<p align="center">
A free, open-source Windows app for choosing which wedding, birthday and family photos to have retouched.<br>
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

**Your photographer sends 1,000 to 5,000 originals and asks you to pick 30 to 80. selo helps you do it.** The AI sets aside missed focus, motion blur and near-identical bursts, then suggests candidates to match your target number. The final choice is always yours. No account, no payment, no upload.

![The review screen, with similar shots stacked and two people's votes side by side](docs/images/review.webp)

<p align="center"><sub>The pictures shown are demo illustrations.</sub></p>

## Requirements

| | Supported |
| --- | --- |
| System | Windows 10 or 11 (x64) |
| Memory | 8 GB or more for Standard precision, 16 GB recommended for Maximum |
| Graphics | Optional. A DirectX 12 GPU speeds up the Standard analysis (DirectML). |
| Photos | JPEG, PNG, TIFF and camera RAW (CR2, CR3, NEF, ARW, RAF, ORF, RW2, DNG, PEF, SRW and more) |
| Languages | English and Korean |

> [!NOTE]
> HEIC/HEIF photos and Canon CR3 files shot in HDR PQ cannot be read yet. There is no macOS or Linux release.

## Install

> [!IMPORTANT]
> **There is no official release yet.** Until the files appear in [Releases](https://github.com/geonuz/selo/releases), [run selo from source](CONTRIBUTING.md).

Pick one from [Releases](https://github.com/geonuz/selo/releases). Both have the same features.

| | Installer | Portable |
| --- | --- | --- |
| File | `selo-windows-x64-setup.exe` | `selo-windows-x64-portable.zip` |
| Start | Run it to install | Extract everything, then run `selo\selo.exe` |
| Your data | Windows user folder | `selo\data`, next to the app |
| Update | Install the new version over the old one | Extract the new ZIP over the old folder; `data` is kept |
| Best for | One PC, every day | No installation, or a USB drive |

The files are not code-signed, so Windows SmartScreen may stop them. Check them against the published `SHA256SUMS`, then choose **More info → Run anyway**. When selo opens, drop your photo folder on the window.

The Standard AI models are included in both, so selo works offline right away. There are no automatic updates.

The installer and the app speak Korean when Windows is displayed in Korean, and English otherwise. You can switch at any time in **Settings › Appearance › Language**.

> [!NOTE]
> The portable version does not run from a folder it cannot write to, such as `Program Files`. It also needs the Microsoft Edge WebView2 runtime: Windows 11 includes it; on Windows 10, [get it from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/) if it is missing. The installer sets it up for you.

<details>
<summary><b>Where files are stored</b></summary>

| What | Where |
| --- | --- |
| Projects, your choices, notes | `%APPDATA%\app.selo.desktop\library.sqlite` |
| Maximum precision models | `%APPDATA%\app.selo.desktop\models\maximum\` |
| Preview cache (safe to clear) | `%LOCALAPPDATA%\app.selo.desktop\previews\` |
| Logs (no photo or folder names) | `%LOCALAPPDATA%\app.selo.desktop\logs\` |

The portable version keeps all of it in `selo\data\`. The two versions do not share their projects.

</details>

## How it works

1. **Drop a folder.** A RAW and its JPEG count as one photo.
2. **Set a target**, 50 photos for example. The AI balances its suggestions across the parts of the event and the variety of scenes.
3. **Review and correct.** Every photo is Selected, Alternative, To review or Rejected. The AI never changes a choice you made.
4. **Send your list.** Copy the file names, or create a request sheet with your retouching notes.

| Loupe | Compare |
| --- | --- |
| ![A photo enlarged, with its scores and retouching note](docs/images/loupe.webp) | ![Two photos compared at the same zoom](docs/images/compare.webp) |

## Features

| | |
| --- | --- |
| **Sort** | Missed focus, motion blur, closed eyes, too dark or too bright, similar shots, exact duplicates |
| **Choose** | Target number, guided trimming, side-by-side compare, face check for group photos, search in plain words |
| **Choose together** | Two people vote in turn on one PC, then accept every photo you both picked at once |
| **Send** | File names, retouching request (CSV), printable sheet (HTML), ZIP, folder copy, Lightroom XMP |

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
- **Guided trimming**: compares photos in turn, to drop the extra ones or bring up alternatives.
- **Compare**: up to 4 photos at the same zoom, with face close-ups that move together.
- **Face check**: crops every face of a group photo and shows closed eyes and soft faces first.
- **Search**: try "bride bouquet" or "red dress". Korean works too, through a dictionary built into the app.
- **Retouching notes**: write a request on each photo, such as "remove the person in the background".

</details>

<details>
<summary><b>Send</b></summary>

- **Copy file names**: paste them into a message or an email, with or without extensions and notes.
- **Retouching request** `selo-retouch-order.csv`: opens directly in Excel.
- **Contact sheet** `selo-contact-sheet.html`: one page with thumbnails and notes. Save it as a PDF from your browser.
- **ZIP** `selo-selected.zip`, **file name list** `selo-selection.txt`, or a **copy to a folder**.
- **For professionals**: writes stars, labels and flags that Lightroom reads to an `.xmp` next to each RAW, and moves rejected photos to a `_selo_rejected` folder.

</details>

<details>
<summary><b>AI precision</b></summary>

| | Standard | Maximum |
| --- | --- | --- |
| Setup | Included | About 1 GB more, downloaded from Settings |
| Speed | Fast | Slower |
| Better at | Everyday event photos | Small faces in groups, telling bursts apart, people seen from behind |

Two of the five Maximum models are served from this repository's releases, so the download cannot finish before they are published. The [models page](docs/models.md) lists them all and explains how to build them yourself.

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

**In Compare**, tap `1`–`4` to cycle that photo's choice, or hold the key for the radial menu.
**When choosing together**, `Y` votes for, `N` votes against and `Tab` switches person.

## Safety and privacy

- **Your photos never leave your PC.** Analysis, search and statistics all run locally. There is no account, no usage tracking and no advertising.
- **The internet is used only to download the Maximum models**, from Hugging Face and GitHub. Every file is checked against its SHA-256.
- **Your originals are never modified.** The only new files in your photo folder are the ones you ask for when exporting (list, CSV, sheet, `.xmp`).
- **Nothing is deleted.** Rejected photos stay where they are. They move to a sub-folder only if you ask for it, and never overwrite a file.
- **Faces are found, not identified.** selo looks only at where a face is, how sharp it is and whether the eyes are open.

> [!WARNING]
> The AI can be wrong. Look through To review and Rejected before you send your list, and keep a separate backup of your originals.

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

Your choices are saved in selo's library, by each photo's place in the folder. If a photo disappears for a while, its choice comes back with it. If you move the folder itself, it opens as a new project.

</details>

<details>
<summary><b>Does removing a project delete my photos?</b></summary>

No. Only selo's analysis and your choices are removed.

</details>

## Help and contributing

- **Bugs and ideas**: open an [issue](https://github.com/geonuz/selo/issues), in English or Korean. Include your selo and Windows versions, camera and file format. Do not post photos of other people without their consent.
- **Security**: follow the [security policy](SECURITY.md) instead of opening a public issue.
- **Development**: [CONTRIBUTING.md](CONTRIBUTING.md) covers building and testing, [docs/architecture.md](docs/architecture.md) the structure.

## Credits

selo started from **[Pelli Instant](https://github.com/Synapsr/Pelli-Instant)** by [Synapsr](https://github.com/Synapsr), which provides the foundation of the RAW decoding, photo measurements and analysis engine. selo removes the accounts, payments and remote transfers, and reshapes a culling tool for professionals around people choosing photos to retouch. It is not operated or endorsed by Synapsr.

The AI models, libraries and their licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><sub><a href="LICENSE">MIT License</a> · Copyright © 2026 Synapsr, selo contributors</sub></p>
