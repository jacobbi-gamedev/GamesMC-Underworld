# Asset provenance

Every asset has one entry in [`assets/provenance.json`](../../assets/provenance.json). `python scripts/uf.py check-repo`,
which CI runs on every pull request, fails if an entry is missing, left over, incomplete or out of date.

## What counts as an asset

- Every file under `assets/`, except `provenance.json` itself.
- Every image, sound, font and model file anywhere else in the repository. The extensions are listed in `ASSET_TYPES` in
  [`scripts/uf.py`](../../scripts/uf.py); add new formats there.

## Format

One object with a list, `assets`, sorted by `path`. Every field is a non-empty string and no others are allowed.

| Field | Content |
| --- | --- |
| `path` | Path from the repository root, with `/` |
| `author` | `claude`, `astra`, a GitHub user name, or the credited name for third-party work. No other personal data |
| `method` | `script`, `drawn`, `recorded` or `third-party` |
| `source` | Where it comes from; see below |
| `licence` | `pending` for our own work; the actual licence (SPDX id if there is one) for third-party work |
| `date` | Day this version was made or, for third-party work, obtained: `YYYY-MM-DD` |
| `sha256` | SHA-256 of the file. For text, line endings are first converted to LF |

| Method | Meaning | `source` |
| --- | --- | --- |
| `script` | Produced by a script in this repository | Path of the script |
| `drawn` | Made by hand in an editor | The tool, and the working file if it is kept |
| `recorded` | Our own sound recording | What was recorded, and how |
| `third-party` | Made by someone else | URL of the original |

`pending` means that the repository's licence has not been chosen. That is the owner's decision; do not write another
licence for our own work before it is made. Third-party work also needs a licence that allows redistribution, and a
mention in the pull request. If the origin is unclear, leave the asset out. No method covers image-generating models:
ask the owner before using one.

## Adding or changing an asset

1. Add the file and its entry, with any text as `sha256`.
2. Run `check-repo`. It prints the right hash.
3. When a file changes, check that the other fields are still true before you replace the hash.

The check proves that a record exists and matches the file. It cannot prove that the record is honest; that is part of
the review.
