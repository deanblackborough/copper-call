<p align="center">
  <img src="app_store/icon.svg" alt="Copper Call icon" width="128">
</p>

# Copper Call

## What is it?

A fast, responsive HTTP client powered by Rust. It has no accounts, analytics or adverts, and sends only the requests you
make ([privacy](PRIVACY.md)).

![A GET request with its response and the request history](app_store/screenshots/1-get-request.png)

## Why does it exist?

Some "other" clients are slow and bursting with features I don't need. I am taking this opportunity to build what I want
and build something in Rust.

The app is built using [egui](https://github.com/emilk/egui).

## Features

- GET, POST, PUT, PATCH, DELETE, HEAD and OPTIONS requests, over `http` or `https`
- Params that stay in step with the URL
- Request bodies as raw text or JSON, with a JSON check and formatter. JSON is in colour, and laid out when you paste in
  a whole document
- Custom headers and a Bearer token
- Responses as JSON in colour, tidied up (JSON, HTML and XML), or raw with long lines wrapped
- Large responses, up to 10 MB, stay quick to scroll, as only what's on screen is drawn
- Response and sent headers, timings, sizes and redirects
- The app's own memory use and drawing times, on the Details tab
- A history of what you have sent, which also suggests URLs as you type. Search it, order it, delete one request or clear
  it all
- The history never saves a URL's query params, as they can hold private details
- Copy any request as a `curl` command, or the response body as you're viewing it
- Command-Return to send, and the usual macOS menus, with zoom
- What's new in each version, in the About window

![A POST request with a JSON body and an error response](app_store/screenshots/2-post-request.png)

![The Details tab, showing memory use and drawing times](app_store/screenshots/3-details.png)

## What is next?

A free release on the Mac App Store. This is a small project that will be worked on sporadically between my main
commitments and working on [Prune](https://github.com/deanblackborough/Prune), my experimental 2D game engine.

## Running it

With [Rust installed](https://www.rust-lang.org/tools/install) (only tried on macOS so far):

```bash
cargo run --release
```

## Building for the Mac App Store

`winit`, the crate under `eframe` that talks to the system's windows, uses some of Apple's private APIs, which the App
Store doesn't allow. This script builds against a temporary copy of `winit` with them
[patched out](app_store/winit-0.30.13.patch), then checks the result:

```bash
app_store/build.sh
```

The app lands in `target/app_store/Copper Call.app`, one app for both Apple silicon and Intel Macs. It runs in Apple's
[sandbox](app_store/entitlements.plist), so it keeps a history of its own, and it is signed to run on this Mac only. The
patch is for `winit` 0.30.13, so the script stops if `Cargo.lock` has another version. `cargo run` and `cargo build`
use the normal `winit`.

To build for both kinds of Mac it needs Rust's libraries for the other one. On a Mac with Apple silicon:

```bash
rustup target add x86_64-apple-darwin
```

It also needs [cargo-about](https://github.com/EmbarkStudios/cargo-about), which collects the licences shown in the
app's About window:

```bash
cargo install cargo-about --version 0.9.3 --locked --features cli
```

After changing dependencies or `LICENSE`, write that list again, or the build script stops:

```bash
licences/generate.sh
```

To make the signed package that is uploaded to Apple:

```bash
app_store/build.sh store
```

This needs an Apple Developer account: the Apple Distribution and Mac Installer Distribution certificates in your
keychain, and a Mac App Store provisioning profile for the app, read from
`~/Downloads/Copper_Call_Mac_App_Store.provisionprofile` or from wherever `PROFILE` points. The package lands in
`target/app_store/store/`. Raise `build_number` in the script before each upload.

## Licence

[MIT](LICENSE)
