// Sends a request and reads the reply, following any redirects. Nothing in here
// draws anything. It isn't called `http`, as a library already has that name.

pub mod client;
// No `pub`, so only `sending` and its own parts can use this one.
mod redirect;
