// What goes into a request before it is sent: its URL, headers and token, and
// the same written out as a `curl` command. Nothing in here draws anything.

// This file is the module `request`, and these are its parts, each a file in
// `src/request/`. `pub` lets the rest of the app use them.
pub mod auth;
pub mod curl;
pub mod header_rows;
pub mod url_parts;
