"""Run with python3 tools/obs/test-failures.py (requires jq, no Cloudflare access)."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


TOOLS = Path(__file__).resolve().parent
MARKER = "fictional-private-marker"


def request(event_id, status):
    return {
        "timestamp": 1797955200000,
        "$metadata": {"id": event_id, "rayId": "a6bd5aefc9299ea2"},
        "source": {
            "ev": "request", "status": status, "req": event_id,
            "method": "POST", "route": "/people/{id}", "outcome": "refused",
            "code": "forbidden", "check": "ManagePeople", "deny": "MissingGrant",
            "rev": "5bda712", "school": MARKER, "pgerr": MARKER, "url": MARKER,
        },
    }


class FailuresTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        directory = Path(temporary.name)
        self.pages = directory / "pages.json"
        self.calls = directory / "calls.jsonl"
        mock = directory / "cf"
        mock.write_text("""#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys
body = json.loads(sys.argv[sys.argv.index("--body") + 1])
calls = Path(os.environ["MOCK_CALLS"])
with calls.open("a") as out:
    print(json.dumps(body), file=out)
page = json.loads(Path(os.environ["MOCK_PAGES"]).read_text())[body.get("offset", "")]
print(json.dumps(page))
""")
        mock.chmod(0o755)
        self.env = {
            **os.environ,
            "PATH": f"{directory}{os.pathsep}{os.environ['PATH']}",
            "CLOUDFLARE_ACCOUNT_ID": "fictional-account",
            "MOCK_PAGES": str(self.pages),
            "MOCK_CALLS": str(self.calls),
        }

    def run_report(self, pages, *arguments):
        self.pages.write_text(json.dumps(pages))
        return subprocess.run(
            [str(TOOLS / "failures.sh"), *arguments],
            env=self.env, capture_output=True, text=True, timeout=10,
        )

    def test_lists_http_and_runtime_failures_without_private_fields(self):
        first = [request(f"evt-{i}", [400, 404, 429, 503][i % 4]) for i in range(100)]
        runtime = {
            "timestamp": 1797955200000,
            "source": MARKER,
            "$metadata": {"id": "runtime", "requestId": "invocation", "error": MARKER},
            "$workers": {
                "outcome": "exception",
                "event": {"request": {"method": "GET", "url": MARKER}},
            },
        }
        result = self.run_report({
            "": {"events": {"events": first}},
            "evt-99": {"events": {"events": [runtime]}},
        }, "staging", "3")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(MARKER, result.stdout)
        lines = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(len(lines), 101)
        self.assertEqual({line["status"] for line in lines[:-1]}, {400, 404, 429, 503})
        self.assertEqual(lines[0]["route"], "/people/{id}")
        self.assertEqual(lines[0]["req"], "evt-0")
        self.assertEqual(lines[0]["code"], "forbidden")
        self.assertEqual(lines[0]["ray_id"], "a6bd5aefc9299ea2")
        self.assertEqual(lines[-1], {
            "kind": "runtime", "timestamp": "2026-12-22T16:00:00Z",
            "method": "GET", "outcome": "exception", "invocation_id": "invocation",
        })
        first_query, next_query = map(json.loads, self.calls.read_text().splitlines())
        self.assertEqual(next_query["offset"], "evt-99")
        self.assertEqual(first_query["timeframe"], next_query["timeframe"])
        self.assertEqual(first_query["timeframe"]["to"] - first_query["timeframe"]["from"], 10800000)
        service, choices = first_query["parameters"]["filters"]
        self.assertEqual((service["key"], service["value"]), ("$metadata.service", "manbitna-staging"))
        http, runtime_filters = choices["filters"]
        self.assertEqual(choices["filterCombination"], "or")
        self.assertIn({"key": "status", "operation": "gte", "type": "number", "value": 400}, http["filters"])
        self.assertIn({"key": "$workers.outcome", "operation": "neq", "type": "string", "value": "ok"},
                      runtime_filters["filters"])

    def test_empty_result_and_invalid_query_response_are_distinct(self):
        empty = self.run_report({"": {"events": {"events": []}}})
        self.assertEqual((empty.returncode, empty.stdout), (0, ""))
        invalid = self.run_report({"": {"error": MARKER}})
        self.assertNotEqual(invalid.returncode, 0)
        self.assertNotIn(MARKER, invalid.stderr)

    def test_repeated_cursor_fails_instead_of_looping(self):
        page = {"events": {"events": [request(str(i), 500) for i in range(100)]}}
        result = self.run_report({"": page, "99": page})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("cursor", result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 100)

    def test_invalid_time_range_rejected_before_cloudflare_query(self):
        invalid = self.run_report({}, "production", "169")
        self.assertNotEqual(invalid.returncode, 0)
        self.assertFalse(self.calls.exists())

    def test_full_ray_id_resolves_an_invocation_without_a_summary(self):
        ray = "a6bd5aefc9299ea2"
        self.pages.write_text(json.dumps({"": {"events": {"events": [{
            "$metadata": {"type": "cf-worker-event", "rayId": ray, "requestId": "invocation"},
            "$workers": {"outcome": "exception", "event": {"request": {"url": MARKER}}},
            "source": MARKER,
        }]}}}))
        result = subprocess.run(
            [str(TOOLS / "request.sh"), f"{ray.upper()}-CDG"],
            env=self.env, capture_output=True, text=True, timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(MARKER, result.stdout)
        self.assertEqual(json.loads(result.stdout), {
            "ev": "invocation", "ray_id": ray, "invocation_id": "invocation", "outcome": "exception",
        })
        query = json.loads(self.calls.read_text())
        self.assertEqual(query["parameters"]["filters"][0]["value"], ray)


if __name__ == "__main__":
    unittest.main()
