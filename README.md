# NguenNguen

An expense tracker built with Electron, React and TypeScript

## Rust desktop prototype

The standalone Rust desktop app uses egui and supports the overview, transaction
and category workflows for a v1.5.0 SQLite workspace. On Windows, install Rust and the Visual C++
Build Tools with a Windows SDK, then run:

```powershell
cargo run --locked --manifest-path rust-desktop/Cargo.toml
```

For a fresh installation, choose **Start a new workspace** on the welcome screen
and save a new SQLite file. Rust initializes the database and starter categories
without requiring Electron. An existing file is never overwritten.

To migrate existing data, choose **Import from Electron** on the welcome screen or in Settings. The
preview looks for the existing database under Windows AppData, with a file
picker for other locations. Choose a new filename for the editable SQLite
snapshot. Electron can continue using its original database independently.

To work from another existing copy, open it in the file picker. In the Transactions view, choose
**Create an editable copy** (สร้างสำเนาสำหรับแก้ไข) and save it to a new filename.
You can reopen that workspace for editing. The app writes transaction and category
changes and the current monthly budget to that workspace.

The Rust preview remembers the workspace selected in the app, plus its language
and theme. The top-bar **Quick add** menu opens income or expense entry from any
page when an editable workspace is open. The wide sidebar shows the current
month's balance and budget usage, and the transaction view starts on this month.

Settings exports active transactions to XLSX and exports full version-1 JSON
backups, including deletion markers. To restore a JSON backup, open a v1.5.0
SQLite workspace first, then select **กู้คืน JSON ลงในสำเนาใหม่** and choose a
new filename. The restored copy is editable and the source database is preserved.

In Settings → Files, choose a workspace currency (THB, USD, EUR, GBP, or SGD).
This changes the displayed denomination, not the stored numbers or exchange
rates. Currency is retained in Rust backups; Drive merges require matching currencies.

In Settings, **Upload sync copy to Drive** sends the open workspace to the
selected Google account as a new v2 snapshot. **Merge from Google Drive**
reads these Rust snapshots and the Electron v2 `nguennguen-sync.json`, merges
by sync ID (or budget month), and saves a new local SQLite copy. Newer
deletion markers are preserved. Use a Desktop OAuth client JSON from the
same Google project and the same Google account on each device. The preview
does not store OAuth tokens or overwrite the Electron file, so Electron
does not receive Rust changes through its existing sync button. A download
merges up to 100 files and 50 MB of JSON in total.

### Rust migration checklist

| Area | Rust implementation | Remaining before replacement |
| --- | --- | --- |
| Overview | Period totals, proportional budgets, expense breakdown, six-month trend | Compare results and layout against v1.5.0 with the same fixture |
| Transactions | Quick add from any page, add/edit/delete feedback, default current-month filter, search, calendar, sorting, pagination and discard confirmation | End-to-end keyboard and pointer testing |
| Categories | List, add, rename, delete | Color and type controls with validation for existing transactions |
| Appearance | Remembered workspace, language and theme, monthly sidebar summary, compact navigation, Ctrl+F search and Ctrl+N add | Full keyboard and assistive-technology verification |
| Settings and data | Open and copy SQLite, export XLSX, restore v1 JSON, upload Rust snapshots to Drive and merge them with the Electron snapshot | Live account validation and Electron consuming Rust snapshots |
| Windows release | Per-user preview installer and local database import from Electron | Automatic update handoff from Electron and installer upgrade/rollback verification |

Before replacing the Electron release, verify the transaction and budget totals
with matching database fixtures and exercise writes, restore, sync and upgrade
against isolated copies.

Run the repeatable Rust screen workflow from the repository root:

```powershell
cargo test --locked --manifest-path rust-desktop/Cargo.toml ui_workflow
```

The test drives the actual egui transaction form and uses disposable SQLite and
JSON files to check copy creation, validation, add/edit, reopen, and restore.
Native file dialogs, OS rendering, and Google Drive are outside this test.

To build a local Windows preview, open a Visual Studio Developer PowerShell with
Rust (including rustfmt) and NSIS installed, then run from the repository root:

```powershell
.\rust-desktop\windows\build-preview.ps1
```

The script checks formatting, runs the Rust tests, builds with the locked
dependencies, and packages the app binary and shortcut icon. It writes
`rust-desktop/target/NguenNguen-Rust-Preview-Setup.exe` and a matching
`.sha256` file. Use `-Offline` if the dependencies are already cached, or
`-NsisPath` if NSIS is not on PATH or in its default location.

The script does not install or publish the preview. It has its own Start menu
entry and uninstall registration.

### Windows release: Rust 1.6.0

Build the versioned installer and matching SHA-256 file with
`./rust-desktop/windows/build-preview.ps1 -ReleaseCandidate` from an x64
Visual Studio Developer PowerShell. Attach both files from `rust-desktop/target`
when publishing a release. Settings → Updates looks for the matching Windows
x64 installer on published releases tagged `v1.6.0` or `rust-v1.6.0`, and opens
the release page for manual download.

For the Windows Electron update channel, build with both `-ReleaseCandidate`
and `-ElectronChannel`, then attach the generated `latest.yml` unchanged with
the exact installer it names. Use the standard `v1.6.0` tag for the public
release. The existing Electron release remains available if a user needs it.

- Start with an empty workspace or import a separate editable copy of an
  Electron v1.5.0 database. The original remains available in Electron.
- Includes period summaries and budgets, transaction and category management,
  display currencies, XLSX export, and local backup and restore.
- Electron 1.5.0 still requires users to confirm the download and installation.
  When launched through the Electron updater, setup starts Rust and opens an
  editable copy of the Electron database if no previous Rust workspace is open.
  Electron and its source database are kept. A manual Rust installation lets you
  choose a destination; later Rust upgrades reuse that folder.
  The local build does not sign the installer. SHA-256 verifies file integrity,
  not publisher identity.
- Google Drive with a live account was intentionally skipped. Clean-profile
  installation and rollback have not been validated.

For an isolated Windows install → upgrade → uninstall check, run:

```powershell
.\rust-desktop\windows\test-installer.ps1 -PreviousBinary <older-exe> -CurrentBinary <newer-exe> -DemoDatabase <synthetic-sqlite>
```

Use two distinct Rust builds and a synthetic database. Test packages use a unique
directory under `rust-desktop/target`, shortcut, and registry keys separate from
the real installation. The script checks payload replacement, installed app
startup, and SHA-256 preservation of the test database through uninstall. It
leaves the test artifacts for inspection. This does not replace testing the
distribution installer from a clean Windows profile or testing rollback.

## Recommended IDE Setup

- [VSCode](https://code.visualstudio.com/) + [ESLint](https://marketplace.visualstudio.com/items?itemName=dbaeumer.vscode-eslint) + [Prettier](https://marketplace.visualstudio.com/items?itemName=esbenp.prettier-vscode)

## Project Setup

### Install

```bash
$ npm install
```

### Development

```bash
$ npm run dev
```

### Build

```bash
# For windows
$ npm run build:win

# For macOS
$ npm run build:mac

# For Linux
$ npm run build:linux
```
