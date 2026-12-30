"""Trachtenberg's keypad stays at the bottom edge of the screen.

Run from the repo root:

    python3 -m unittest discover -s tools/_shared
"""

import re
import unittest
from pathlib import Path

CSS = Path(__file__).resolve().parent.parent / "trachtenberg" / "style" / "main.css"


class KeypadTest(unittest.TestCase):
    def test_keypad_sticks_to_the_bottom(self):
        rule = re.search(r"(?m)^\.keypad \{([^}]*)\}", CSS.read_text("utf-8"))
        self.assertIsNotNone(rule)
        # sticky: long pages scroll beneath it; auto margin: short pages push it down.
        for declaration in ("position: sticky;", "bottom: 0;", "margin-top: auto;"):
            self.assertRegex(rule.group(1), rf"(?m)^\s*{declaration}")


if __name__ == "__main__":
    unittest.main()
