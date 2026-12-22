"""Version and notes of a phone app release (feature 043), from its tags: android-vX.Y.Z, ios-vX.Y.Z.

Usage: mobile_release.py next|notes android|ios [major|minor|patch]
"""
import re
import subprocess
import sys
import unittest

FIRST = (0, 1, 0)  # what both apps carried before the first tag


def latest(tags, app):
    found = [re.fullmatch(rf"{app}-v(\d+)\.(\d+)\.(\d+)", tag) for tag in tags]
    return max((tuple(map(int, m.groups())) for m in found if m), default=None)


def next_version(tags, app, bump):
    major, minor, patch = latest(tags, app) or FIRST
    return {
        "major": f"{major + 1}.0.0",
        "minor": f"{major}.{minor + 1}.0",
        "patch": f"{major}.{minor}.{patch + 1}",
    }[bump]


def git(*args):
    return subprocess.run(["git", *args], check=True, stdout=subprocess.PIPE, text=True).stdout


def notes(tags, app):
    last = latest(tags, app)
    if last is None:
        return "First tagged release."
    tag = f"{app}-v{'.'.join(map(str, last))}"
    log = git("log", "--format=- %s (%h)", f"{tag}..HEAD", "--", app, "locales").strip()
    return f"Changes since {tag}:\n\n{log or '- No change to the app itself.'}"


class VersionTests(unittest.TestCase):
    TAGS = ["android-v0.9.0", "android-v0.10.2", "ios-v3.0.0", "android-v9.0.0-rc1", "v8.0.0"]

    def test_bumps_the_highest_version_of_that_app(self):
        for bump, expected in {"major": "1.0.0", "minor": "0.11.0", "patch": "0.10.3"}.items():
            self.assertEqual(next_version(self.TAGS, "android", bump), expected)
        self.assertEqual(next_version(self.TAGS, "ios", "patch"), "3.0.1")

    def test_first_release_follows_the_untagged_version(self):
        self.assertEqual(next_version([], "ios", "minor"), "0.2.0")


def main():
    if sys.argv[1:] == ["--test"]:
        unittest.main(argv=[sys.argv[0]])
    command, app, *bump = sys.argv[1:]
    if app not in ("android", "ios"):
        sys.exit(f"unknown app: {app}")
    tags = git("tag", "--list").split()
    print(next_version(tags, app, *bump) if command == "next" else notes(tags, app))


if __name__ == "__main__":
    main()
