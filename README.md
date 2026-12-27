# Copper Call

## What is it?

A fast, responsive HTTP client powered by Rust.

## Why does it exist?

Some "other" clients are slow and bursting with features I don't need. I am taking this opportunity to build what I want
and build something in Rust.

The app is being built using  [egui](https://github.com/emilk/egui). It is very early right now, I've got the basics
working
and am fleshing out the features I want.

## Features

- GET, POST, PUT, PATCH, DELETE, HEAD and OPTIONS requests, over `http` or `https`
- Params that stay in step with the URL
- Request bodies as raw text or JSON, with a JSON check and formatter
- Custom headers and a Bearer token
- Responses as they arrived, or tidied up (JSON, HTML and XML)
- Response and sent headers, timings, sizes and redirects
- A history of what you have sent, which also suggests URLs as you type
- Copy any request as a `curl` command

## What is next?

More to come over the next few weeks and months. This is a small project that will be worked on sporadically between my
main commitments and working on [Prune](https://github.com/deanblackborough/Prune), my experimental 2D game engine.

![A GET request with its response and the request history](screenshots/get-request.png)

![A POST request with a JSON body and an error response](screenshots/post-request.png)

## Running it

With [Rust installed](https://www.rust-lang.org/tools/install) (only tried on macOS so far):

```bash
cargo run --release
```
