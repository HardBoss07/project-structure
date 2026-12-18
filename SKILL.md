---
name: project-structure
description: Use when you need a compact directory overview, repository layout, file discovery, or line/byte counts across a codebase instead of chaining ls -R, find, or tree. Triggers include "show the project structure", "what files are in this repo", "map the codebase", "count lines per file", and scoping a large repository before editing. Do not use when you already know the exact single file to read or edit.
---

# Project Structure

Run `project-structure <PATH> --ai` for an agent-optimized tree. On Windows use `project-structure.exe` if needed. `--ai` is a boolean flag, so `project-structure --ai <PATH>` works identically.

## What `--ai` enables

- Line counts per file, with binary and image files falling back to byte sizes.
- Compact Unicode connectors (`├`, `└`, `│`) with no alignment padding and no ASCII expansion.
- `.gitignore` rules honored; hidden files skipped.
- All 14 generated lockfiles excluded at any depth: `Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, `bun.lockb`, `composer.lock`, `Gemfile.lock`, `Pipfile.lock`, `poetry.lock`, `uv.lock`, `go.sum`, `flake.lock`, `packages.lock.json`.

Explicit flags override the preset, for example `--ai -c bytes` or `--ai -m ascii`.

## Variations

| Goal | Command |
| --- | --- |
| Full tree, line counts | `project-structure <PATH> --ai` |
| Huge monorepo, two levels | `project-structure <PATH> --ai --depth 2` |
| Byte sizes | `project-structure <PATH> --ai -c bytes` |
| Extra exclusions | `project-structure <PATH> --ai --exclude "target dist *.log"` |
| Include hidden files | `project-structure <PATH> --ai --include-hidden` |
| Ignore `.gitignore` | `project-structure <PATH> --ai --no-git` |
| Markdown export | `project-structure <PATH> --ai -o tree.md` |
| Only directories | `project-structure <PATH> --ai --filter dirs` |

## Reading the output

- Directory totals sum visible child files; they are not extra work for you.
- A byte size in parentheses marks a binary or image file, not a line count.
- Lockfiles and gitignored files are absent by design; do not retry to find them.

If `project-structure` is not on `PATH`, check `./target/release/project-structure` (or `project-structure.exe` on Windows) once, and fall back to standard listing tools only if it is missing. Do not retry the same command.

## Install

Copy or symlink this file to `<agent-skills-dir>/project-structure/SKILL.md`, for example `~/.config/opencode/skills/project-structure/SKILL.md`.
