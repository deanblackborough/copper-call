# Privacy

Copper Call collects no data. It has no accounts, analytics, crash reports or adverts, and sends nothing to its
developer.

## What the app sends

Only the requests you make, to the addresses you type, following any redirects they answer with. A request carries what
you put in it, such as headers, a token or a body, and names the app and its version in the `User-Agent` header. What
the server does with it is covered by that server's own privacy terms.

## What it keeps on your Mac

A history of your requests: the method, URL, time and reply status.

- The URL is saved without its query or `#fragment`, and without a `user:password@` login. Its path is kept, along
  with anything written into it.
- Version 1.0.0 saved the query too. Version 1.1.0 removes it from the saved history when it opens.
- Headers, tokens and request and response bodies are not saved.
- The history is one file, of at most 1 MB, and the app never sends it anywhere.
- In the app you can delete one request from it, or clear it all.

The file is in `~/Library/Application Support/Copper Call/`. For a copy installed from the App Store, that folder is
inside the app's own folder in `~/Library/Containers/`. Deleting it removes the history.

The copy buttons put text on your clipboard only when you click them.

## Links

The support and privacy links open GitHub in your browser, where GitHub's privacy terms apply.

## Questions

[Open an issue](https://github.com/deanblackborough/copper-call/issues) on GitHub.

Last updated 29 December 2026.
