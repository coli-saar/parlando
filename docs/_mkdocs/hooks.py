"""MkDocs hook for the Parlando documentation site.

The Markdown files in docs/ are written to be read on GitHub as well as on the
website. Some of them link to source files elsewhere in the repository, such as
games/pantry/game.py. Those files are not part of the website, so this hook
rewrites each such link to the file's page on GitHub.
"""

import posixpath
import re

REPOSITORY = "https://github.com/coli-saar/parlando"
BRANCH = "main"

LINK = re.compile(r"(\]\()([^)\s]+)(\))")


def on_page_markdown(markdown, page, config, files):
    page_dir = posixpath.dirname(page.file.src_uri)

    def rewrite(match):
        target = match.group(2)
        if re.match(r"^[a-z]+:", target) or target.startswith(("#", "/")):
            return match.group(0)
        path, _, anchor = target.partition("#")
        resolved = posixpath.normpath(posixpath.join("docs", page_dir, path))
        if resolved.startswith("docs/"):
            return match.group(0)
        kind = "blob" if posixpath.splitext(resolved)[1] else "tree"
        url = f"{REPOSITORY}/{kind}/{BRANCH}/{resolved}"
        if anchor:
            url += "#" + anchor
        return match.group(1) + url + match.group(3)

    return LINK.sub(rewrite, markdown)
