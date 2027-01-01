#!/usr/bin/env python3
"""014 FR-001/FR-005: offline routing, rollout-flag and migration-order fixtures."""

import json
import os
from pathlib import Path
import subprocess


RENDERER = Path(__file__).with_name("render-wrangler.sh")
ZONE = "example.test"
ZONE_ID = "22222222222222222222222222222222"


def fixture(environment):
    prefix = f"manbitna-{environment}"
    hostname = ZONE if environment == "production" else f"{environment}.{ZONE}"
    consumer = {"max_batch_size": 1, "max_concurrency": 1, "max_retries": 5}
    deploy = {
        "account_id": "11111111111111111111111111111111",
        "worker_name": prefix,
        "compatibility_date": "2026-11-01",
        "environment": environment,
        "app_origin": f"https://{hostname}",
        "worker_hostname": hostname,
        "hyperdrive_id": "33333333333333333333333333333333",
        "logos_bucket": f"{prefix}-logos",
        "profile_photos_bucket": f"{prefix}-profile-photos",
        "email_consumer": None if environment == "demo" else consumer,
        "timetable_consumer": consumer,
        "events_consumer": {"enabled": False, **consumer},
        "cron_schedules": ["0 * * * *", "10,20,30,40,50 6-17 * * *"] if environment == "production" else ["0 2 * * *"],
        "code_limiter": {"namespace_id": "1001", "limit": 10, "period": 60},
    }
    for queue in ("email_queue", "email_dlq", "timetable_queue", "timetable_dlq", "events_queue", "events_dlq"):
        deploy[queue] = None if environment == "demo" and queue.startswith("email") else f"{prefix}-{queue}"
    return deploy


REVISION = "1234abcd"


def render(deploy, succeeds=True, revision=REVISION):
    env = {key: value for key, value in os.environ.items() if key != "GIT_REVISION"}
    if revision is not None:
        env["GIT_REVISION"] = revision
    result = subprocess.run(
        ["bash", str(RENDERER)],
        input=json.dumps({"deploy": {"value": deploy}}),
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert (result.returncode == 0) == succeeds, result.stderr or "Unexpectedly accepted school route"
    return json.loads(result.stdout.split("\n", 1)[1]) if succeeds else None


def main():
    wildcard = {"pattern": f"*.{ZONE}/*", "zone_id": ZONE_ID}
    for environment in ("production", "staging", "demo"):
        deploy = fixture(environment)
        deploy["school_host_route"] = wildcard if environment == "production" else None
        if environment != "demo":
            deploy["flagship_app_id"] = f"app-{environment}"
        config = render(deploy)
        # 055: the Flagship binding follows the output.
        expected = None if environment == "demo" else [{"binding": "FLAGS", "app_id": f"app-{environment}"}]
        assert config.get("flagship") == expected
        routes = [{"pattern": deploy["worker_hostname"], "custom_domain": True}]
        variables = {"ENVIRONMENT": environment, "APP_ORIGIN": deploy["app_origin"], "GIT_REVISION": REVISION}
        if environment == "production":
            routes.append(wildcard)
            variables["SCHOOL_HOSTS_ENABLED"] = "true"
        assert config["routes"] == routes
        assert config["vars"] == variables
        assert config["r2_buckets"] == [
            {"binding": "LOGOS", "bucket_name": deploy["logos_bucket"]},
            {"binding": "PROFILE_PHOTOS", "bucket_name": deploy["profile_photos_bucket"]},
        ]
        assert config["durable_objects"] == {
            "bindings": [{"name": "CHAT_LIVE", "class_name": "SchoolLive"}],
        }
        assert config["migrations"] == [
            {"tag": "v1-school-live", "new_sqlite_classes": ["SchoolLive"]},
        ]
        assert "CONVERSATIONS_LIVE_ENABLED" not in config["vars"]
        deploy["chat_live"] = {
            "binding": "CHAT_LIVE",
            "class_name": "SchoolLive",
            "migration_tag": "v1-school-live",
            "enabled": True,
        }
        assert render(deploy)["vars"]["CONVERSATIONS_LIVE_ENABLED"] == "true"
        del deploy["chat_live"]
        observability = {
            "logs": {"enabled": True, "invocation_logs": True},
            "traces": {"enabled": True},
        }
        assert config["observability"] == observability
        deploy["observability"] = observability
        assert render(deploy)["observability"] == observability
        deploy["otlp_destinations"] = {"logs": {"destinations": ["l"]}, "traces": {"destinations": ["t"]}}
        exported = render(deploy)["observability"]
        assert exported["logs"] == {**observability["logs"], "destinations": ["l"]}
        assert exported["traces"] == {**observability["traces"], "destinations": ["t"]}
        del deploy["otlp_destinations"]

    deploy = fixture("staging")
    deploy["email_daily_limit"] = 3000
    assert render(deploy)["vars"]["EMAIL_DAILY_LIMIT"] == "3000"

    deploy = fixture("staging")
    del deploy["profile_photos_bucket"]
    assert render(deploy)["r2_buckets"] == [
        {"binding": "LOGOS", "bucket_name": deploy["logos_bucket"]},
    ]

    for absent in (True, False):
        deploy = fixture("production")
        if not absent:
            deploy["school_host_route"] = None
        config = render(deploy)
        assert config["routes"] == [{"pattern": ZONE, "custom_domain": True}]
        assert "SCHOOL_HOSTS_ENABLED" not in config["vars"]

    for environment, route in (
        ("staging", wildcard), ("demo", wildcard), ("production", {}),
        ("production", {"pattern": f"*.{ZONE}/*", "zone_id": ""}),
        ("production", {"pattern": "*.other.test/*", "zone_id": ZONE_ID}),
    ):
        deploy = fixture(environment)
        deploy["school_host_route"] = route
        render(deploy, succeeds=False)

    # 032 FR-026: with no GIT_REVISION the checked-out commit labels the deploy.
    head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=False)
    if head.returncode == 0:
        assert render(fixture("staging"), revision=None)["vars"]["GIT_REVISION"] == head.stdout.strip()

    workflow = (RENDERER.parents[2] / ".github/workflows/deploy.yml").read_text()
    product = workflow.split("\n  deploy:", 1)[1].split("\n  demo:", 1)[0]
    migration = product.index("cargo run --release --locked -p migrate -- up")
    role_check = product.index('if [ "$unsafe" != "0" ]; then')
    deploy = product.index('run: npx --yes wrangler@"$WRANGLER_VERSION" deploy')
    assert migration < role_check < deploy
    gate = "if: steps.code.outputs.worker == 'true' || steps.code.outputs.migrate == 'true'"
    assert product.count(gate) == 2 and "continue-on-error:" not in product
    assert "if: steps.code.outputs.worker == 'true'\n        run: npx" in product
    print("School-host routes, rollout flags and migration-before-deploy fixtures passed.")


if __name__ == "__main__":
    main()
