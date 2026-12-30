"""The tools are installed as apps and must not zoom like a web page.

Run from the repo root:

    python3 -m unittest discover -s tools/_shared
"""

import re
import unittest
from pathlib import Path

SHARED = Path(__file__).resolve().parent
PAGES = sorted(trunk.with_name("index.html") for trunk in SHARED.parent.glob("*/Trunk.toml"))


class NoZoomTest(unittest.TestCase):
    def test_every_tool_viewport_disables_zoom(self):
        self.assertTrue(PAGES)
        for page in PAGES:
            with self.subTest(tool=page.parent.name):
                viewport = re.search(r'<meta name="viewport" content="([^"]*)"', page.read_text("utf-8"))
                self.assertIsNotNone(viewport)
                settings = [part.strip() for part in viewport.group(1).split(",")]
                self.assertIn("maximum-scale=1.0", settings)
                self.assertIn("user-scalable=no", settings)

    def test_base_css_allows_panning_only(self):
        # iOS Safari ignores the viewport flags for pinch zoom.
        css = (SHARED / "base.css").read_text("utf-8")
        self.assertRegex(css, r"(?m)^html \{[^}]*touch-action: pan-x pan-y;")


if __name__ == "__main__":
    unittest.main()
