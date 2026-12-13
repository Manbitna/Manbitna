"""Select CI jobs from the complete pull-request or push diff; fail open."""
import os
import re
import subprocess
import sys
import unittest

APP = re.compile(r"^(ios/|specs/[^/]+/contracts/|\.github/workflows/ci\.yml$|\.github/actions/ios-setup/|\.github/scripts/ci_changes\.py$)")
SERVER = re.compile(r"^(crates/|migrations/|tools/seed/|Cargo\.(toml|lock)$)")
ANDROID = re.compile(r"^(android/|specs/[^/]+/contracts/|design/|brand/|locales/|tools/(tokens|i18n-export)/|\.github/workflows/ci\.yml$|\.github/scripts/ci_changes\.py$)")
NON_BACKEND = re.compile(r"^(android/|ios/|docs/|\.github/actions/ios-setup/)")


def classify(paths):
    return {
        "app": any(APP.search(p) for p in paths),
        "server": any(SERVER.search(p) for p in paths),
        "android": any(ANDROID.search(p) for p in paths),
        # Unknown paths are treated as backend inputs, so new dependencies are not missed.
        "backend": any(not NON_BACKEND.search(p) for p in paths),
    }


def changed_paths(event, before):
    base = "HEAD^1" if event == "pull_request" else before
    if not base:
        raise ValueError("missing comparison base")
    result = subprocess.run(["git", "diff", "--name-only", "-z", base, "HEAD"], check=True, stdout=subprocess.PIPE)
    return [os.fsdecode(p) for p in result.stdout.split(b"\0") if p]


class SelectionTests(unittest.TestCase):
    def test_selection(self):
        cases = {
            "docs/readme.md": (False, False, False, False),
            "ios/App.swift": (True, False, False, False),
            "android/app/build.gradle.kts": (False, False, True, False),
            "crates/app/src/lib.rs": (False, True, False, True),
            "specs/001-a/contracts/openapi.yaml": (True, False, True, True),
            "design/catalog.json": (False, False, True, True),
            ".github/workflows/ci.yml": (True, False, True, True),
            "new-source/file": (False, False, False, True),
        }
        for path, expected in cases.items():
            with self.subTest(path=path):
                self.assertEqual(tuple(classify([path]).values()), expected)
        self.assertEqual(tuple(classify(["ios/a", "crates/a"]).values()), (True, True, False, True))


def main():
    if sys.argv[1:] == ["--test"]:
        unittest.main(argv=[sys.argv[0]])
        return
    try:
        flags = classify(changed_paths(os.environ.get("EVENT_NAME"), os.environ.get("PUSH_BEFORE")))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Cannot compare changes; running all jobs: {error}", file=sys.stderr)
        flags = dict.fromkeys(("app", "server", "android", "backend"), True)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for name, enabled in flags.items():
            print(f"{name}={str(enabled).lower()}", file=output)


if __name__ == "__main__":
    main()
