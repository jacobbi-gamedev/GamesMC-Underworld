# GamesMC Underforge pre-release trial

This unsigned candidate is for isolated testing. The only mod on both client and server
is `underforge.hmod` (underforge 0.1.0). The benchmark is development-only.
Use Minecraft Java 26.4.1 and Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`
with its matching SDK. Bring your own legal game files. Use a disposable world.
No save migration or multiplayer compatibility is promised for this candidate.

## Clean installation from the draft

1. Download all attachments to an empty folder. Run `sha256sum -c SHA256SUMS`
   there (Git Bash on Windows). Stop on any failure. Check the tag and reviewed
   source commit independently. Inspect the archive and dependencies before
   building. Native code runs with your account's privileges. A checksum only
   verifies bytes. Proceed only if you trust the code.
2. Follow `docs/development/horizon-toolchain.md` and the preparation section of
   `docs/development/running-in-game.md` in the matching source archive. Use the
   pinned cargo-horizon-mod on PATH, prepared resources and fresh scratch paths
   for HORIZON_HOME, HORIZON_LAUNCHER_HOME, XDG_DATA_HOME and XDG_CONFIG_HOME.
   On Windows use Rust 1.99.1 GNU and MinGW-w64 as described there.
3. From the attachments folder run the following in PowerShell. Use absolute paths
   for RESOURCES and NEW_PROFILE. Choose unused locations outside any game or
   repository directory. Check each command succeeds before continuing.

   ```powershell
   cargo horizon-mod check underforge.hmod
   python -m zipfile -e underforge.hmod clean
   Set-Location clean
   cargo horizon-mod run -- --help
   Set-Location target\horizon-mod\native\ee172b7b26eb\run
   .\horizon-client.exe --developer-single-player --resources RESOURCES --game-dir NEW_PROFILE
   ```

4. Choose Singleplayer, create a Survival world and select **World → World Type →
   Underforge**. This preset is experimental. Only continue with a disposable world.
   Press **J**. The first active quest is **reed**, with 0/3 fibre and a one-credit reward.
   To check the UI alone, a fresh default world also shows this quest on J, but has
   no underground start. For the playable route check the log for
   `Underforge: the Overworld is underground`.
5. Close the book. Hold right click with an empty hand on the reed at (-3, 33, -5)
   until you have three fibre. Release, press J, then R to refresh. Press Enter to
   claim one credit and Space to follow the link to the first wedge.

## Before publishing

The tag workflow prepares a draft for human review. A branch run of **Prepare release**
produces only the release-files artifact. Record the exact source commit and inspect
all files. Follow `docs/decisions/0007-pack-distribution.md` in the source archive for
licensing, signatures, registry approval, launcher installation and the server export.
List the signed mod in the registry before creating the manifest-only pack.
Test the signed launcher profile, matching server connection and upgrade on backups
before announcing support. Stop the game and server and back up the entire profile,
world, settings and engine export first. Restore the previous trusted build and
backups together if the trial fails.
