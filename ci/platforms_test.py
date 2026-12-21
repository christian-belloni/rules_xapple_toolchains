#!/usr/bin/env python3
"""Tests for ci/platforms.py."""

import unittest

import platforms

# The triples the prebuilt tool downloads (see SUPPORTED_TRIPLES in
# tools/prebuilt_tools.bzl); the matrix must cover them.
CONSUMED = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
]


class PlatformsTest(unittest.TestCase):
    def test_entries_are_complete(self):
        for entry in platforms.PLATFORMS:
            self.assertIn("os", entry)
            self.assertIn("platform", entry)
            self.assertIn("triple", entry)

    def test_triples_are_unique(self):
        triples = [entry["triple"] for entry in platforms.PLATFORMS]
        self.assertEqual(len(triples), len(set(triples)))

    def test_consumed_triples_are_built(self):
        triples = {entry["triple"] for entry in platforms.PLATFORMS}
        for triple in CONSUMED:
            self.assertIn(triple, triples)


if __name__ == "__main__":
    unittest.main()
