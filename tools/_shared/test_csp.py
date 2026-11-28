"""Tests for csp.py. Run from the repo root:

    python3 -m unittest discover -s tools/_shared
"""

import contextlib
import io
import os
import re
import tempfile
import unittest
from unittest import mock

import csp

HERE = os.path.dirname(__file__)

PAGE = """<!DOCTYPE html>
<html>
<head>
  <meta charset="UTF-8"/>
<script type="module">
import init from '/app-0123456789abcdef.js';
await init();
</script>
  <script src="/external.js"></script>
  <script>console.log('sw');
</script>
</head>
<body></body>
</html>
"""


class CspTest(unittest.TestCase):
    def test_inline_bodies_skip_external_scripts(self):
        bodies = csp.inline_bodies(PAGE, "script")
        self.assertEqual(len(bodies), 2)
        self.assertTrue(bodies[0].startswith("\nimport init"))
        self.assertEqual(bodies[1], "console.log('sw');\n")

    def test_hash_source_matches_known_value(self):
        # echo -n "alert('Hello, world.');" | openssl sha256 -binary | base64
        # (the example from the CSP spec)
        self.assertEqual(
            csp.hash_source("alert('Hello, world.');"),
            "'sha256-qznLcsROx4GACP2dm0UCKCzCG+HiZ1guq6ZZDob/Tng='",
        )

    def test_secure_page_puts_policy_first_in_head(self):
        out = csp.secure_page(PAGE)
        head = re.search(r"<head>\s*(<[^>]*>)", out)
        self.assertIn('http-equiv="Content-Security-Policy"', head.group(1))
        for body in csp.inline_bodies(PAGE, "script"):
            self.assertIn(csp.hash_source(body), head.group(1))
        self.assertIn("'wasm-unsafe-eval'", head.group(1))
        self.assertNotIn("unsafe-inline", out)
        # The rest of the page is untouched.
        self.assertEqual(out.replace("\n  " + head.group(1), "", 1), PAGE)

    def test_secure_page_rejects_unexpected_inline_scripts(self):
        extra = PAGE.replace("</head>", "<script>evil()</script></head>")
        with self.assertRaises(ValueError):
            csp.secure_page(extra)

    def test_inject_refuses_a_second_policy(self):
        once = csp.secure_page(PAGE)
        with self.assertRaises(ValueError):
            csp.inject(once, "default-src 'none'")

    def test_landing_page_meta_matches_its_style(self):
        with open(os.path.join(HERE, "..", "index.html"), encoding="utf-8") as f:
            html = f.read()
        # assertTrue, not assertIn: a failure should not dump the whole page.
        self.assertTrue(
            csp.meta_tag(csp.landing_policy(html)) in html,
            "tools/index.html: <style> changed; replace its CSP meta with the "
            "output of `python3 tools/_shared/csp.py --landing tools/index.html`",
        )

    def test_landing_page_tokens_match_base_css(self):
        # The landing page has no build step, so it carries its own copy of
        # base.css's colour tokens; this keeps the two from drifting apart.
        def tokens(path):
            with open(path, encoding="utf-8") as f:
                css = f.read()
            light, _, dark = css.partition("prefers-color-scheme: dark")
            pick = lambda block: dict(re.findall(r"(--[\w-]+):\s*([^;]+);", block))
            return pick(light), pick(dark)

        landing = tokens(os.path.join(HERE, "..", "index.html"))
        base = tokens(os.path.join(HERE, "base.css"))
        for scheme, page, shared in zip(("light", "dark"), landing, base):
            for name, value in page.items():
                self.assertEqual(
                    " ".join(value.split()), " ".join(shared.get(name, "<missing>").split()),
                    f"{scheme} {name}: tools/index.html differs from tools/_shared/base.css",
                )


class MainTest(unittest.TestCase):
    def run_main(self, argv, env):
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.dict(os.environ, env, clear=True), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = csp.main(argv)
        return code, out.getvalue(), err.getvalue()

    def test_debug_build_is_left_alone(self):
        code, out, _ = self.run_main(["csp.py"], {"TRUNK_PROFILE": "debug"})
        self.assertEqual(code, 0)
        self.assertIn("not a release build", out)

    def test_release_build_rewrites_staged_index(self):
        with tempfile.TemporaryDirectory() as staging:
            path = os.path.join(staging, "index.html")
            with open(path, "w", encoding="utf-8") as f:
                f.write(PAGE)
            code, _, _ = self.run_main(
                ["csp.py"], {"TRUNK_PROFILE": "release", "TRUNK_STAGING_DIR": staging}
            )
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.read(), csp.secure_page(PAGE))
        self.assertEqual(code, 0)

    def test_release_build_with_bad_page_fails(self):
        with tempfile.TemporaryDirectory() as staging:
            with open(os.path.join(staging, "index.html"), "w", encoding="utf-8") as f:
                f.write("<html><head></head></html>")
            code, _, err = self.run_main(
                ["csp.py"], {"TRUNK_PROFILE": "release", "TRUNK_STAGING_DIR": staging}
            )
        self.assertEqual(code, 1)
        self.assertIn("expected 2 inline scripts", err)

    def test_missing_staging_dir_is_a_clean_error(self):
        code, _, err = self.run_main(["csp.py"], {"TRUNK_PROFILE": "release"})
        self.assertEqual(code, 2)
        self.assertIn("TRUNK_STAGING_DIR", err)

    def test_landing_without_path_is_a_clean_error(self):
        code, _, err = self.run_main(["csp.py", "--landing"], {})
        self.assertEqual(code, 2)
        self.assertIn("usage", err)


if __name__ == "__main__":
    unittest.main()
