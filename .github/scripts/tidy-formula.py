#!/usr/bin/env python3
"""Fixes what `brew style` reports in the Homebrew formula dist generates.

    python3 tidy-formula.py Formula/vtop2.rb

dist writes helper methods for binary aliases even when there are none, and no
`test do` block. `brew style --fix` cannot correct either. If dist changes its
template, a part that no longer matches is left as it is: a style warning must
never stop a Release.
"""

import re
import sys
from pathlib import Path

TEST_BLOCK = """
  test do
    assert_match version.to_s, shell_output("#{bin}/%s --version")
  end
"""


def drop_empty_aliases(text):
    """Removes the alias table and its two methods, if it lists no alias."""
    table = re.search(r"\n  BINARY_ALIASES = \{\n(.*?)\n  \}(?:\.freeze)?\n", text, re.S)
    if not table or not all(
        re.search(r":\s*\{\},?$", line) for line in table.group(1).splitlines()
    ):
        return text
    parts = [
        r"\n  BINARY_ALIASES = \{\n.*?\n  \}(?:\.freeze)?\n",
        r"\n  def target_triple\n.*?\n  end\n",
        r"\n  def install_binary_aliases!\n.*?\n  end\n",
        r"\n    install_binary_aliases!\n",
    ]
    tidied = text
    for part in parts:
        tidied, found = re.subn(part, "", tidied, count=1, flags=re.S)
        if not found:
            return text
    return tidied


def add_test(text, binary):
    if "\n  test do\n" in text or not text.endswith("\nend\n"):
        return text
    return text[: -len("end\n")] + TEST_BLOCK % binary + "end\n"


def main():
    path = Path(sys.argv[1])
    before = path.read_text()
    after = add_test(drop_empty_aliases(before), path.stem)
    path.write_text(after)
    if "install_binary_aliases!" in after or "\n  test do\n" not in after:
        print(f"::warning::{path}: dist's template changed; tidy-formula.py needs a look")


if __name__ == "__main__":
    main()
