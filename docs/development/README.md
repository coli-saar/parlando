# Developing Parlando

These pages are for contributors to Parlando itself, not for its users.

- [Design principles](design-principles.md): the architectural commitments that the code follows.
- [Security ground rules and threat model](security-ground-rules.md)
- [Releasing Parlando](releasing.md) and [publishing packages](publishing-packages.md)
- [Audio testing](audio-testing.md), [Prolific testing](prolific-testing.md), and [runtime stress testing](runtime-stress-testing.md)

## The documentation website

The documentation at <https://coli-saar.github.io/parlando/> is built from the Markdown files in `docs/` with [MkDocs](https://www.mkdocs.org/) and the Material theme. The pages read correctly on GitHub as well. `mkdocs.yml` in the repository root sets the navigation, and `docs/_mkdocs/hooks.py` turns links to files outside `docs/`, such as the example games, into links to GitHub. The pinned MkDocs packages are listed in `docs/requirements.txt`. To preview the site while editing, run:

```bash
make docs-serve
```

`make docs` builds the site into `target/docs-site`. Both targets install the packages into `.local/docs-venv` the first time.

The workflow `.github/workflows/web-pages.yml` builds the site with `mkdocs build --strict` and publishes it to GitHub Pages whenever a change to `docs/` or `mkdocs.yml` reaches `main`. A broken internal link or anchor fails the build.
