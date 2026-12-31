<div align="center">

<img src="assets/rls.svg" alt="rls" width="360">

<p>
  <img alt="built with Blood" src="https://img.shields.io/badge/built%20with-Blood-dc1f3a?style=flat-square&labelColor=1c1713">
  <img alt="platform Linux" src="https://img.shields.io/badge/platform-Linux-e6d7a8?style=flat-square&labelColor=1c1713&logo=linux&logoColor=white">
  <img alt="license MIT" src="https://img.shields.io/badge/license-MIT-a8c8a8?style=flat-square&labelColor=1c1713">
</p>

A fast, minimal `ls` replacement with eye candy — icons, colors, and sane defaults.

</div>

## Try it out

```sh
# nix with flakes enabled
nix shell github:onelocked/rls
```

## Usage

```sh
rls [OPTIONS] [PATH]...
```

```sh
rls                  # current directory
rls ~/src            # another directory
rls -a               # show hidden files, plus user/group columns
rls --show-links     # show symlink targets
rls --no-icons       # plain output
rls --no-color       # no ANSI colors
rls --git            # show git status icons (requires icons)
```

Entries are grouped directories-first, sorted case-sensitively and naturally.
Opt out with `--no-sort-dirs-first`, `--no-sort-case-sensitive`, or
`--no-sort-natural`.

Run `rls --help` for the full flag reference.

`--tree` lists directories recursively as names only, and `--tree-depth N`
limits the depth (it implies `--tree`). Under `--tree`, `-a` still shows hidden
entries, but user/group and other table columns are omitted. `--show-links`
renders symlink targets as `name -> target` in tables and trees.
With icons enabled, `--git` renders tracked/untracked status indicators.

## Build

```sh
nix build
```

Release binaries are statically linked against musl.

Run the checks and tests through the development shell:

```sh
nix develop -c blood check
nix develop -c blood test
```

## Showcase

<img src="assets/rls.webp" alt="rls listing a directory" width="900">
