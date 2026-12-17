# Caldera

🌋 **Fresh AI slop, straight from the volcano. GG for SE.**

A native Rust file explorer for 64-bit Windows 10 and 11. Caldera uses eframe and egui with OpenGL, plus the windows crate for Shell, clipboard, registry and icon APIs. All application and build code is Rust. The build creates the flame icon and embeds it in the executable.

[Download Caldera for Windows x64](https://github.com/GinevraBenci/Caldera/raw/refs/heads/main/dist/Caldera.exe) · [Download the Cargo project](https://github.com/GinevraBenci/Caldera/raw/refs/heads/main/dist/Caldera-source.zip)

![Caldera in details view](Caldera-preview.png)

## Run

Double-click **Caldera.exe**. You can keep it in any writable or read-only folder. Preferences are saved separately under `%APPDATA%\Caldera\settings.json`. The first launch opens your profile with hidden files and extensions visible. Future launches restore tabs, active tab, sort order, views, favorites and display preferences.

To open a specific folder from PowerShell, run `& '.\Caldera.exe' 'C:\Users'`. A folder argument selects an existing tab for that location or adds a tab. Each launch creates a separate window. When multiple instances save preferences, the last one to save wins.

Use **Settings → Windows context menu → Add command** to register **Open in Caldera** on folders, drives and folder backgrounds for your account. On Windows 11, look under **Show more options**. Use **Remove command** before moving or deleting the executable. Registration is optional. It leaves the system default file manager unchanged.

## Build from source

Install stable Rust with the x86_64-pc-windows-msvc toolchain, Visual Studio Build Tools with the Desktop development with C++ workload, and a Windows SDK. The workload provides the MSVC linker and libraries. Use an up-to-date graphics driver with desktop OpenGL support.

Open PowerShell in the extracted directory containing Cargo.toml. Keep the included `.cargo` directory there so Cargo uses static MSVC runtime linking. The first build downloads the locked dependencies from crates.io.

```powershell
cargo build --release --locked
.\target\release\Caldera.exe
```

The release uses size optimization, thin link-time optimization, one code generation unit and symbol stripping. Copy only `target\release\Caldera.exe` to distribute the app. The executable uses Windows system components and the installed graphics driver. It is unsigned.

## Browse

- Click a breadcrumb to go there. Click the last segment, the pencil or the empty part of the address field to edit the path. Enter accepts a relative or absolute folder path. A single `~` goes home.
- Double-click a file to open it with its Windows association. Double-click a folder to enter it. Middle-click a folder or breadcrumb to open another tab.
- Drag tabs to reorder them. Right-click a tab to duplicate or close it. The plus button creates another tab at the current location.
- Visit a folder and click the plus next to **Favorites**, or right-click a folder and choose **Add to favorites**. Drag favorites to reorder, or right-click for rename, removal and move commands. **Home** and detected drives are separate from the editable list.
- Use Ctrl-click to toggle individual selections and Shift-click for a range. Right-click a selection for file commands. The three-dot menu contains commands for the current folder.
- Drag files to a folder, tab, parent breadcrumb, drive or sidebar destination to move them. Hold Ctrl on release to copy. Start with Alt held to drag out to another Windows app. External files dropped into Caldera are copied. Clipboard operations support Windows filesystem paths.
- Delete asks for confirmation and requests recycling through the Windows Shell. Windows can display its own prompts, including warnings for items or volumes that cannot use the Recycle Bin. Cancel any permanent deletion prompt if you need recovery.
- The two controls in the status bar switch hidden items and extensions independently. Rename always edits the actual filename, including any extension.

## Search

Type in the upper-right field. Search checks filenames and extensions recursively. The filter button selects the current folder or the current drive root, including subfolders. A type, size or date filter works by itself without a name query.

Each space-separated term must match. Matching ignores case. Exact names, prefixes and contiguous text rank ahead of fuzzy matches, which allow gaps between characters in order. Turn off **Fuzzy** for contiguous terms. For example, `rpt` can find `report.txt`. The type filter accepts `png, jpg`, `.txt`, `folder` or `file`. Size bands use powers of 1024. Date bands use elapsed time since last modification.

Results appear as the worker walks the filesystem. Editing a query reuses the same scan and its in-memory entries. A first whole-drive search takes time proportional to the drive contents. Memory use grows with the number of entries examined. A tab releases its scan when closed, stopped or navigated away from. Search does not read file contents or require Windows Search indexing.

**Stop scan** retains partial results. Use the X in search to clear it. F5 rescans from disk. Regular folders also check for directory timestamp changes in the background. Search results are snapshots. Skipped counts include unreadable entries and directory reparse points. Recursive scans avoid descending through those points to prevent cycles. Open a linked location directly to search it. Windows Shell operations can reject paths that Rust can enumerate, including certain long paths, unavailable network shares and protected items. Errors are reported in the view or status bar.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+L / Ctrl+F | Edit path / focus search |
| Alt+Left / Alt+Right / Alt+Up | Back / forward / parent folder |
| Backspace / F5 | Back / refresh |
| Ctrl+T / Ctrl+D / Ctrl+W | New / duplicate / close tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+1 / Ctrl+2 | Details / grid |
| Arrow keys / Home / End | Move selection |
| Shift+arrows / Ctrl+A | Extend selection / select all |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut / paste |
| Ctrl+Shift+N / F2 / Delete | New folder / rename / recycle |
| Enter / Alt+Enter | Open / properties |
| Escape | Dismiss a dialog, clear search or clear selection |

## Rendering and settings

Both views create widgets only for visible rows. Shell icons load asynchronously into a bounded cache. The lava surface and flowing accents use colored triangle meshes. Foreground animation targets 60 frames per second, with lower activity when unfocused or minimized. Actual frame rate depends on the hardware, display and competing workloads. Turn off **Animate lava and transitions** in Settings to reduce activity.

To reset preferences, close all windows and rename `%APPDATA%\Caldera\settings.json`. Set the `CALDERA_CONFIG` environment variable to a full file path for an isolated profile.

## Verify

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --release shell_copy_move -- --ignored
```

The optional Shell transfer test copies and moves a temporary text file. The optional large-directory test reads an existing test directory with at least 100,000 entries and exactly one filename containing `099999.txt`. Point `CALDERA_BENCH` at that fixture before running `cargo test --release --locked large_directory -- --ignored --nocapture`.

## Source layout

| Module | Responsibility |
| --- | --- |
| `src/main.rs`, `build.rs`, `src/mark.rs` | Native window, embedded icon and startup |
| `src/app.rs`, `src/config.rs` | Tabs, history, selection, jobs, keyboard input and persistence |
| `src/model.rs`, `src/scan.rs` | File metadata, matching, sorting, cancellable enumeration and refresh |
| `src/shell.rs`, `src/icons.rs` | Windows integration and icon worker |
| `src/theme.rs`, `src/ui.rs`, `src/ui/` | Rust rendering, navigation, virtualized views and dialogs |

