# bver 0.1.7
> A bump-version tool for multi-language projects

![bver-logo](img/bver-small.png)

---

## Features

- **Multi-format version support**: Handles Python (PEP 440), Semver (npm/Cargo), and simple `major.minor.patch` versions
- **Automatic version casting**: Convert between version formats when needed (e.g., `1.2.3a1` to `1.2.3-alpha.1`)
- **Interactive TUI**: Review and selectively apply version changes with a terminal UI
- **Git integration**: Automatic commits, tags, and pushes
- **Post-bump hooks**: Refresh lockfiles, review the resulting diff, and commit only declared outputs
- **Pre-commit hook support**: Run pre-commit hooks before committing version bumps
- **Flexible configuration**: Configure via `bver.toml`, `pyproject.toml`, `package.json`, or `Cargo.toml`

## Installation

### macOS / Linux

```bash
curl -LsSf https://github.com/flaport/bver/releases/latest/download/install.sh | sh
```

### Windows (PowerShell)

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://github.com/flaport/bver/releases/latest/download/install.ps1 | iex"
```

### With pip / uv

```bash
uv tool install bver-cli
# or: pip install bver-cli
```

### From source (with Cargo)

```bash
cargo install bver
```

## Usage

```bash
# Show current version
bver current

# Show full configuration
bver config

# Bump version
bver bump patch          # 1.2.3 -> 1.2.4
bver bump minor          # 1.2.3 -> 1.3.0
bver bump major          # 1.2.3 -> 2.0.0

# Pre-release versions
bver bump alpha          # 1.2.3 -> 1.2.3a1
bver bump beta           # 1.2.3 -> 1.2.3b1
bver bump rc             # 1.2.3 -> 1.2.3rc1

# Post-release and dev versions
bver bump post           # 1.2.3 -> 1.2.3.post1
bver bump dev            # 1.2.3 -> 1.2.3.dev1

# Release (strip pre-release suffix)
bver bump release        # 1.2.3a1 -> 1.2.3

# Set explicit version
bver bump 2.0.0

# Force git operations (overwrite tags, force push)
bver bump patch --force
```

## Configuration

### Standalone (`bver.toml`)

```toml
current-version = "1.2.3"

# Optional settings
context-lines = 3              # Lines of context in diff preview
default-kind = "any"           # any | simple | python | semver
on-invalid-version = "error"   # error | cast

[git]
actions = ["commit", "tag"]    # add-all | branch | commit | tag | push | pr
run-pre-commit = "when-present" # enabled | disabled | when-present
tag-template = "{new-version}" # Template for git tag name
commit-template = "Bump version from {current-version} to {new-version}"

[[file]]
src = "src/version.py"
kind = "python" # pep440

[[file]]
src = "package.json"
kind = "semver" # javascript, rust, ...

[[file]]
src = "test.txt"
kind = "simple" # strict major.minor.patch format.
```

#### Template Variables

The `tag-template` and `commit-template` settings support these variables:
- `{current-version}` - the version before bumping
- `{new-version}` - the version after bumping

Example: `tag-template = "v{new-version}"` produces tags like `v1.2.3`.

### Python projects (`pyproject.toml`)

```toml
[project]
version = "1.2.3"

[tool.bver.git]
actions = ["commit", "tag", "push"]

[[tool.bver.file]]
src = "src/mypackage/__init__.py"
kind = "python"
```

### Node.js projects (`package.json`)

```json
{
  "version": "1.2.3",
  "bver": {
    "git": {
      "actions": ["commit", "tag"]
    },
    "file": [
      { "src": "src/version.ts", "kind": "semver" }
    ]
  }
}
```

### Rust projects (`Cargo.toml`)

```toml
[package]
version = "1.2.3"

[package.metadata.bver.git]
actions = ["commit", "tag"]

[[package.metadata.bver.file]]
src = "src/lib.rs"
kind = "semver"
```

## Version Formats

| Kind | Format | Example |
|------|--------|---------|
| `any` | Any string (no validation) | `v1.2.3-custom` |
| `simple` | `major.minor.patch` | `1.2.3` |
| `python` | PEP 440 | `1.2.3a1.post1.dev1+local` |
| `semver` | Semantic Versioning | `1.2.3-alpha.1+build` |

### Version Casting

When `on-invalid-version = "cast"`, bver automatically converts versions between formats:

- **To simple**: Strips pre-release, post, dev, local, and epoch (`1.2.3a1` -> `1.2.3`)
- **To semver**: Converts Python pre-releases (`1.2.3a1` -> `1.2.3-alpha.1`)
- **To python**: Most formats are already valid PEP 440

## TUI Controls

When bumping versions, an interactive TUI shows proposed changes:

| Key | Action |
|-----|--------|
| `↑`/`↓` or `j`/`k` | Navigate changes |
| `Space` | Toggle selection |
| `a` | Select all |
| `n` | Deselect all |
| `Enter` | Apply selected changes |
| `q`/`Esc` | Cancel |

## Post-bump hooks

Commands run from the project root after the selected version edits are applied,
before pre-commit checks and Git actions. Commands are argument arrays, without
implicit shell expansion. Only run configurations you trust: hooks execute code.

```toml
# In pyproject.toml; use [[hook]] in a standalone bver.toml.
[[tool.bver.hook]]
command = ["cargo", "update", "--offline", "-p", "my-app"]
files = ["Cargo.lock"]

[[tool.bver.hook]]
command = ["uv", "lock"]
files = ["uv.lock"]

[tool.bver.git]
actions = ["commit", "tag", "push"]
tag-template = "v{new-version}"
```

Declare every generated file in `files`. These must be relative project paths,
without symlinks. Hook outputs are not searched for version strings. They are
included in the review and staged only when changed. Unrelated unstaged files
are left out; an existing staged change is refused unless `add-all` is explicit.

Interactive mode is the default. First select the proposed version replacements.
After hooks and pre-commit checks finish, a second, scrollable diff shows the actual
version edits and declared outputs. Press Enter to continue to the configured Git
actions, or q/Esc to restore these files to their pre-bump contents (including any
pre-existing unstaged edits). A failed hook also restores these files and stops
before committing, tagging or pushing. Failed commands return a nonzero exit code.
Hook side effects outside the declared files cannot be rolled back. Git failures
after confirmation leave applied files and any completed Git operations intact.

Use `bver bump patch --yes` only to explicitly skip both review screens.
For the final diff, use arrows/j/k or PageUp/PageDown to scroll, Home/End to jump,
and left/right to see long lines. Generated changes are approved together rather
than individually, so a lockfile cannot be partially accepted.

## Git Actions

`actions` is a list; `actions = []` disables Git operations. Actions execute in
this order regardless of their order in the list:

| Action | Behavior |
|--------|----------|
| `branch` | Create the branch named by `branch-template` (default `release/{new-version}`) |
| `add-all` | Explicitly stage all working-tree changes |
| `commit` | Stage selected version files and changed hook outputs, then commit |
| `tag` | Create an annotated tag |
| `push` | Push the branch and, when configured, its tag |
| `pr` | Open a PR using `gh` |

Without `add-all`, commits are limited to the selected files and declared hook
outputs. `tag` and `push` require `commit`; `pr` requires `branch` and `push`;
`branch` cannot be combined with `tag`. The default actions remain
`["add-all", "commit", "tag"]`; configure selective staging explicitly as above.
Use `--force` to overwrite existing tags and force push.

## Development checks

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
# On macOS/Linux, exercise both terminal review screens in disposable repos:
cargo build
python3 -m unittest discover -s tests
```

## A note on AI

* I just made AI write what I want my version bumper to be. The code in this project
is entirely written by Claude. That being said, human contributions are also welcome 😉.

## License

MIT
