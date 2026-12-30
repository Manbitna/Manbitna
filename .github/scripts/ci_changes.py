"""Select CI jobs from the complete pull-request or push diff; fail open."""
import os
import re
import subprocess
import sys
import unittest

APP = re.compile(r"^(ios/|specs/[^/]+/contracts/|\.github/workflows/ci\.yml$|\.github/actions/ios-setup/|\.github/scripts/ci_changes\.py$)")
SERVER = re.compile(r"^(crates/|migrations/|tools/seed/|Cargo\.(toml|lock)$)")
ANDROID = re.compile(r"^(android/|specs/[^/]+/contracts/|design/|brand/|locales/|tools/(tokens|i18n-export)/|\.github/workflows/ci\.yml$|\.github/scripts/ci_changes\.py$)")
# Text nothing builds or tests. Code reads specs only under `contracts/`, which is not matched here.
INERT = re.compile(r"^(docs/|demo/|spikes/|\.specify/|\.claude/|\.agents/|\.impeccable/|specs/(?![^/]+/contracts/)|[^/]+\.md$|\.gitignore$|\.gitattributes$)")
NON_BACKEND = re.compile(r"^(android/|ios/|infra/|\.github/actions/ios-setup/)")


def classify(paths, event="push"):
    paths = [p for p in paths if not INERT.search(p)]
    app = any(APP.search(p) for p in paths)
    server = any(SERVER.search(p) for p in paths)
    return {
        "app": app,
        # The iPhone contract suites (25 macOS minutes) also run for server code, but only once it is on main:
        # a pull request runs them when it touches the app or a contract.
        "ios_contract": app or (server and event != "pull_request"),
        "android": any(ANDROID.search(p) for p in paths),
        # Unknown paths are treated as backend inputs, so new dependencies are not missed.
        "backend": any(not NON_BACKEND.search(p) for p in paths),
        "code": bool(paths),
    }


def changed_paths(event, before):
    base = "HEAD^1" if event == "pull_request" else before
    if not base:
        raise ValueError("missing comparison base")
    result = subprocess.run(["git", "diff", "--name-only", "-z", base, "HEAD"], check=True, stdout=subprocess.PIPE)
    return [os.fsdecode(p) for p in result.stdout.split(b"\0") if p]


class SelectionTests(unittest.TestCase):
    def test_selection(self):
        # app, ios_contract, android, backend, code (on a pull request)
        cases = {
            "docs/readme.md": (False, False, False, False, False),
            "README.md": (False, False, False, False, False),
            "specs/001-a/spec.md": (False, False, False, False, False),
            "specs/README.md": (False, False, False, False, False),
            ".claude/skills/x/SKILL.md": (False, False, False, False, False),
            ".agents/skills/x/SKILL.md": (False, False, False, False, False),
            "ios/App.swift": (True, True, False, False, True),
            "android/app/build.gradle.kts": (False, False, True, False, True),
            "infra/envs/demo/main.tf": (False, False, False, False, True),
            "crates/app/src/lib.rs": (False, False, False, True, True),
            "specs/001-a/contracts/openapi.yaml": (True, True, True, True, True),
            "design/catalog.json": (False, False, True, True, True),
            ".github/workflows/ci.yml": (True, True, True, True, True),
            "new-source/file": (False, False, False, True, True),
        }
        for path, expected in cases.items():
            with self.subTest(path=path):
                self.assertEqual(tuple(classify([path], "pull_request").values()), expected)
        self.assertTrue(classify(["crates/a"], "push")["ios_contract"])


def main():
    if sys.argv[1:] == ["--test"]:
        unittest.main(argv=[sys.argv[0]])
        return
    try:
        event = os.environ.get("EVENT_NAME")
        flags = classify(changed_paths(event, os.environ.get("PUSH_BEFORE")), event)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Cannot compare changes; running all jobs: {error}", file=sys.stderr)
        flags = dict.fromkeys(classify([]), True)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for name, enabled in flags.items():
            print(f"{name}={str(enabled).lower()}", file=output)


if __name__ == "__main__":
    main()
