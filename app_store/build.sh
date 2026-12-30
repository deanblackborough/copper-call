#!/bin/bash
# Builds `Copper Call.app` as it has to be for the Mac App Store. An everyday
# `cargo build` is not affected.
#
# `winit`, the crate under `eframe` that talks to the system's windows, calls some
# of Apple's private functions, which the App Store doesn't allow. This builds
# against a temporary copy of `winit` with those calls patched out.
#
#     app_store/build.sh          to try out on this Mac
#     app_store/build.sh store    signed and packaged, to upload to Apple

# Stop at the first command that fails, or at a variable that was never set.
set -euo pipefail

# The version the patch was made for.
winit_version="0.30.13"
# The oldest macOS the app runs on. The compilers read the exported one, and the
# same number goes into `Info.plist`.
minimum_macos="11.0"
export MACOSX_DEPLOYMENT_TARGET="$minimum_macos"
# The two kinds of Mac the app is built for: Apple silicon and Intel.
targets=(aarch64-apple-darwin x86_64-apple-darwin)
# Who signs the app. `-` needs no developer account, and is good on this Mac only.
identity="-"
# The build number, which tells one upload to Apple from another. Raise it before
# every upload, and don't go back to 1 for a new version. The version that people
# see is the one in `Cargo.toml`.
build_number="2"
# Apple's provisioning profile, which says which app and team it is for. It is
# downloaded from the developer account and stays outside the project.
profile="${PROFILE:-$HOME/Downloads/Copper_Call_Mac_App_Store.provisionprofile}"

# The project's folder is the one above this script's.
project="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
patch_file="$project/app_store/winit-$winit_version.patch"
# Everything made here goes under `target`, which git ignores.
work="$project/target/app_store"
winit_copy="$work/winit"
# The one program made from both builds.
binary="$work/copper-call"
app="$work/Copper Call.app"

fail() {
    echo "error: $1" >&2
    exit 1
}

# `$1` is the script's first argument, and `:-` gives what to use without one.
mode="${1:-local}"
case "$mode" in
    local) ;;
    store)
        # `codesign` finds the certificate in the keychain whose name has this in it.
        identity="Apple Distribution"
        # A folder of its own: this Mac won't open an app signed for the store, so
        # it mustn't replace the one that can be tried.
        app="$work/store/Copper Call.app"
        # Looked for now, so as not to fail only after a long build.
        [[ -f "$profile" ]] || fail "no provisioning profile at $profile"
        # The installer package has a certificate of its own. `productbuild` wants
        # its whole name, which has yours in it, so it is read from the keychain.
        installer="$(security find-identity -v |
            sed -n 's/.*"\(3rd Party Mac Developer Installer: .*\)"$/\1/p' | head -1)"
        [[ -n "$installer" ]] || fail "no Mac Installer Distribution certificate in the keychain"
        ;;
    *) fail "the only argument is 'store', not '$mode'" ;;
esac

cd "$project"

locked_version="$(awk '$0 == "name = \"winit\"" { getline; gsub(/version = |"/, ""); print }' Cargo.lock)"
if [[ "$locked_version" != "$winit_version" ]]; then
    fail "Cargo.lock has winit $locked_version, but the patch is for $winit_version"
fi

# From `Cargo.toml`: `cargo pkgid` ends with the version, after a `#` or an `@`.
version="$(cargo pkgid | sed 's/.*[#@]//')"

# The licences the About window shows must be those of what is about to be built.
mkdir -p "$work"
"$project/licences/generate.sh" "$work/third-party.txt"
cmp -s "$work/third-party.txt" "$project/licences/third-party.txt" ||
    fail "licences/third-party.txt is out of date: run licences/generate.sh"

# Makes sure Cargo has downloaded `winit`, then takes a fresh copy of it.
cargo fetch --locked
sources=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"winit-$winit_version")
rm -rf "$winit_copy"
mkdir -p "$winit_copy"
cp -R "${sources[0]}/." "$winit_copy"
# `-F0` refuses to guess where a change belongs if the code around it differs.
patch -d "$winit_copy" -p1 -F0 < "$patch_file"

# Building with the copy rewrites Cargo.lock, so put it back however this ends.
cp Cargo.lock "$work/Cargo.lock.before"
trap 'cp "$work/Cargo.lock.before" "$project/Cargo.lock"' EXIT

# What to ask Cargo for, and where each build will leave its program.
target_flags=()
slices=()
for target in "${targets[@]}"; do
    target_flags+=(--target "$target")
    slices+=("$work/build/$target/release/copper-call")
done

# `--config` swaps the copy in for this one build. It has its own target folder,
# so an everyday build can't replace the result with an unpatched one.
cargo build --release --target-dir "$work/build" "${target_flags[@]}" \
    --config "patch.crates-io.winit.path='$winit_copy'"

# Cargo only warns if it ends up not using the copy, so look at what was built,
# for each kind of Mac: the functions it borrows from macOS, and the text that
# names the methods it calls.
for slice in "${slices[@]}"; do
    imported="$(nm -u "$slice")"
    texts="$(otool -v -s __TEXT __cstring "$slice" | awk 'NF == 2 { print $2 }')"
    if [[ -z "$imported" || -z "$texts" ]]; then
        fail "couldn't read $slice to check it"
    fi
    # `|| true` because `grep` counts finding nothing, the good result, as a failure.
    private_functions="$(grep -E '^_(CGS|SLS)[A-Z]' <<< "$imported" || true)"
    hidden_methods="$(grep -E '^_[a-z][A-Za-z0-9]*[A-Z]|^busyButClickableCursor$' <<< "$texts" || true)"
    if [[ -n "$private_functions$hidden_methods" ]]; then
        printf '%s\n' "$private_functions" "$hidden_methods" >&2
        fail "$slice still names the private Apple calls above"
    fi
done

# `lipo` puts the two into one file, a "universal binary", from which each Mac
# runs the half made for it.
lipo -create -output "$binary" "${slices[@]}"

# The icon, in the form a Mac app wants it: one PNG for each size, and each again
# with twice the pixels for sharp screens, packed into a single `.icns`.
icon="$work/AppIcon.icns"
iconset="$work/AppIcon.iconset"
full_size="$work/icon.png"
rm -rf "$icon" "$iconset" "$full_size"
mkdir -p "$iconset"
# Drawn once at the largest size, then shrunk to the others.
sips -s format png "$project/app_store/icon.svg" --out "$full_size" > /dev/null
for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z "$size" "$size" "$full_size" --out "$iconset/icon_${size}x${size}.png" > /dev/null
    sips -z "$double" "$double" "$full_size" --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil --convert icns --output "$icon" "$iconset"

# A Mac app is a folder whose name ends in `.app`, laid out as macOS expects:
#   Contents/Info.plist   what the app is: its name, version and so on
#   Contents/MacOS/       the program
#   Contents/Resources/   other files it needs, here the icon
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# The menu bar takes the app's name from the name of this file.
cp "$binary" "$app/Contents/MacOS/Copper Call"
cp "$icon" "$app/Contents/Resources/"
plist="$app/Contents/Info.plist"
cp "$project/app_store/Info.plist" "$plist"
plutil -insert CFBundleShortVersionString -string "$version" "$plist"
plutil -insert CFBundleVersion -string "$build_number" "$plist"
plutil -insert LSMinimumSystemVersion -string "$minimum_macos" "$plist"
plutil -lint "$plist" > /dev/null

# What the app is allowed to do. For the store it must also say which app and
# team it is, in the same words as the profile, which goes inside the app.
entitlements="$project/app_store/entitlements.plist"
if [[ "$mode" == store ]]; then
    cp "$profile" "$app/Contents/embedded.provisionprofile"
    # A profile is a signed file. This takes out the property list inside it.
    security cms -D -i "$profile" > "$work/profile.plist"
    # `\.` is a dot that is part of a name, not a step down into the list.
    app_id="$(plutil -extract 'Entitlements.com\.apple\.application-identifier' raw -o - "$work/profile.plist")"
    team_id="$(plutil -extract 'Entitlements.com\.apple\.developer\.team-identifier' raw -o - "$work/profile.plist")"
    bundle_id="$(plutil -extract CFBundleIdentifier raw -o - "$plist")"
    if [[ "$app_id" != "$team_id.$bundle_id" ]]; then
        fail "the profile is for $app_id, but the app is $team_id.$bundle_id"
    fi
    entitlements="$work/entitlements-store.plist"
    cp "$project/app_store/entitlements.plist" "$entitlements"
    /usr/libexec/PlistBuddy -c "Add :com.apple.application-identifier string $app_id" "$entitlements"
    /usr/libexec/PlistBuddy -c "Add :com.apple.developer.team-identifier string $team_id" "$entitlements"
fi

# A downloaded file, such as the profile, carries a mark saying so, which a copy
# keeps and Apple refuses in an upload. This clears such marks off every file.
xattr -cr "$app"
# Apple also refuses a file that not everyone on a Mac could read.
chmod -R a+rX "$app"

# Signing seals the app, so that any later change to it shows, and gives it the
# sandbox. It has to come last.
codesign --force --sign "$identity" --entitlements "$entitlements" "$app"
codesign --verify --strict "$app"

if [[ "$mode" == store ]]; then
    # An installer package is what gets uploaded. It puts the app in /Applications.
    # The name says which upload it was, by version and build number.
    package="$work/store/Copper Call $version ($build_number).pkg"
    productbuild --component "$app" /Applications --sign "$installer" "$package"
    echo "Package to upload: $package"
else
    echo "Built to try on this Mac: $app"
fi
