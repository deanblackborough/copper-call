#!/bin/bash
# Writes `licences/third-party.txt`, which the About window shows: the app's own
# licence, then those of the code and fonts built into it. Run it after changing
# dependencies or `LICENSE`.
#
# Needs `cargo-about`, which is installed once with:
#   cargo install cargo-about --version 0.9.3 --locked --features cli

# Stop at the first command that fails, or at a variable that was never set.
set -euo pipefail
# So that letters outside plain English are counted as one character each.
export LC_ALL=en_US.UTF-8

project="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Where to write. `app_store/build.sh` names another file, to compare with ours.
output="${1:-$project/licences/third-party.txt}"
cd "$project"

fail() {
    echo "error: $1" >&2
    exit 1
}

# The folder Cargo downloaded a crate into, at the version in `Cargo.lock`.
crate_folder() {
    local version folders
    version="$(awk -v name="name = \"$1\"" '$0 == name { getline; gsub(/version = |"/, ""); print }' Cargo.lock)"
    folders=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$1-$version")
    echo "${folders[0]}"
}

cargo about --version > /dev/null 2>&1 || fail "cargo-about isn't installed: see the top of this script"
cargo fetch --locked

# The crates. `cargo-about` reads each one's licence files. `--frozen` keeps it
# to what is already downloaded, so the same crates always give the same list.
crates="$(cargo about generate --frozen --fail -c licences/about.toml licences/template.hbs)"

# The fonts come inside one of egui's crates, with licences `cargo-about` doesn't
# read, so those are copied in here.
fonts="$(crate_folder epaint_default_fonts)/fonts"

# A newer egui could bring other fonts, and they would need adding below.
known="Hack-Regular.ttf NotoEmoji-Regular.ttf Ubuntu-Light.ttf egui-icons.ttf emoji-icon-font.ttf "
found="$(cd "$fonts" && LC_ALL=C ls ./*.ttf | sed 's|^\./||' | tr '\n' ' ')"
[[ "$found" == "$known" ]] || fail "egui's fonts have changed to: $found"

rule="================================================================================"

# A heading, then a licence file as it is.
section() {
    printf '\n%s\n%s\n\n' "$rule" "$1"
    cat "$2"
}

# `{ ... }` gathers what everything inside prints. It is then tidied:
# - Windows line ends and tabs are removed.
# - Email addresses are taken off the lines naming a crate's authors.
# - Where a crate ships no licence file, the standard text has blanks for the
#   copyright holder, which are filled in.
# - Long lines are folded at spaces to 80 characters, and spaces at the ends of
#   lines taken off.
{
    # Our own licence comes first.
    echo "Copper Call"
    echo
    cat LICENSE
    printf '\n%s\n\n' "$rule"
    echo "Copper Call is built with the fonts and Rust crates listed below, each under"
    echo "the licence given with it."
    echo
    # The Apache licence, which `winit` has, asks that changes to it are stated.
    echo "The Mac App Store version is built with a changed copy of winit, without its" \
        "calls to private Apple functions."
    section "Hack (font)" "$fonts/Hack-Regular.txt"
    section "Noto Emoji (font), Copyright 2013 Google Inc. All Rights Reserved." "$fonts/OFL.txt"
    section "Ubuntu Light (font), Copyright 2011 Canonical Ltd." "$fonts/UFL.txt"
    section "emoji-icon-font, and egui-icons, which is cut from it (fonts)" \
        "$fonts/emoji-icon-font-mit-license.txt"
    # This library is made from several others, and its own files name them all,
    # which `cargo-about` doesn't pick up.
    section "AWS-LC, the encryption library (aws-lc-sys)" "$(crate_folder aws-lc-sys)/LICENSE"
    section "aws-lc-rs, the Rust side of it" "$(crate_folder aws-lc-rs)/LICENSE"
    printf '%s\n' "$crates"
} |
    tr -d '\r' |
    expand |
    sed -E '/^  [A-Za-z0-9_-]+ [0-9]+\.[0-9]+\.[0-9]+[^ ]*, by /s/ <[^>]*>| [^ ,]+@[^ ,]+//g' |
    sed -E 's/Copyright (\(c\) )?<year> <(copyright holders|owner)>\.?/Copyright (c) the authors of the crates listed above/' |
    fold -s -w 80 |
    sed 's/[[:space:]]*$//' > "$output"

! grep -qE '<year>|<copyright holders>|<owner>' "$output" || fail "a copyright holder was left blank in $output"
