# Documentation Guide

The documentation site is an [mdBook](https://rust-lang.github.io/mdBook/) built
from `docs/`. Configuration lives in `book.toml` at the repository root; the
navigation lives in `docs/SUMMARY.md`.

## Local setup

Install the mdBook version that CI uses, currently 0.5.4:

```sh
cargo install mdbook --version 0.5.4 --locked
```

CI downloads the same release binary directly, so the installed and CI versions
match.

## Preview and build

From the repository root:

```sh
mdbook serve
```

This builds the book, serves it at <http://localhost:3000>, and rebuilds on
changes. To build once without serving:

```sh
mdbook build
```

The output goes to `book/`, which is ignored by Git. Never commit it. The book
is configured with `create-missing = false`, so a summary entry without a
matching file fails the build; ordinary broken Markdown links are not validated.

## Page ownership and navigation

`docs/SUMMARY.md` owns the site navigation and page order. Add or reorder pages
there; a Markdown file that is not listed in the summary is not part of the
book.

`docs/README.md` and `docs/DESIGN.md` are thin wrappers that include the
canonical files at the repository root:

```markdown
\{{#include ../README.md}}
```

Edit `README.md` and `DESIGN.md` at the repository root, not the wrappers. Their
full text remains the source of truth for those pages.

## Writing and links

- Link between book pages with relative Markdown paths, such as
  `[Installation](getting-started/installation.md)` or
  `[Capture](../examples/capture.md)`. Do not link to pages by absolute URL.
- Keep examples grounded in this repository. Do not document hardware support,
  commands, flags, or defaults that the code does not provide.
- The shipped device profiles and experiments are templates. Keep the warning
  that addresses, paths, and serial settings are placeholders, and that writes
  can change target state.
- For project background, see [Architecture](DESIGN.md) and
  [Installation](getting-started/installation.md).

## Pull requests and deployment

Every pull request that changes `docs/`, `README.md`, `DESIGN.md`, `book.toml`,
the root `Cargo.toml`, the docs workflow, or the `crates/`, `devices/`, and
`experiments/` trees builds the book, so a missing page or broken include fails
the check. It does not upload or deploy a Pages artifact.

Pushes to `main` that change those paths build the book and deploy it to
<https://adi0x90.github.io/elab/>. Maintainers can also run the workflow
manually with **workflow_dispatch**.

Deployment requires the repository's Pages source to be set to **GitHub
Actions** under Settings → Pages.
