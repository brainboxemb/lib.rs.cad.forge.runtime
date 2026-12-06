"""Read-only promotion metadata audit; never a required-check authorization."""

import argparse
import json
import re
import subprocess
import zipfile
from datetime import datetime

from .promotion_reports import MAX_ARCHIVE, expected_inputs, verify_archive

WORKFLOW = ".github/workflows/ci.yml"
JOBS = {"plan", "verify (ubuntu-latest)", "qualify (windows-latest)", "ci"}
ARTIFACTS = {"evidence-Linux-X64", "evidence-Windows-X64"}


def require(condition, reason):
    """Reject incomplete or incompatible evidence."""
    if not condition:
        raise ValueError(reason)


def audit(fetch, repo, base, head, merge, dev_run, promotion_run, download=None):
    """Check observable API metadata; the supplied merge SHA is not run-attested."""
    require(re.fullmatch(r"[\w.-]+/[\w.-]+", repo), "invalid repository")
    for sha in (base, head, merge):
        require(re.fullmatch(r"[a-f0-9]{40}", sha), "invalid commit SHA")
    require(dev_run > 0 and promotion_run > 0, "invalid run ID")

    def get(path):
        return fetch(f"repos/{repo}/{path}")

    dev_commit = get(f"git/commits/{head}")
    merge_commit = get(f"git/commits/{merge}")
    tree = dev_commit["tree"]["sha"]
    require(
        dev_commit["sha"] == head
        and merge_commit["sha"] == merge
        and [p["sha"] for p in merge_commit["parents"]] == [base, head]
        and merge_commit["tree"]["sha"] == tree,
        "different merge parents or source tree",
    )
    workflow = get("actions/workflows/ci.yml")
    require(workflow["path"] == WORKFLOW, "unexpected CI workflow")

    def run(run_id, event):
        row = get(f"actions/runs/{run_id}")
        require(
            row["id"] == run_id
            and row["run_attempt"] == 1
            and row["workflow_id"] == workflow["id"]
            and row["path"] == WORKFLOW
            and row["event"] == event
            and row["head_branch"] == "dev"
            and row["head_sha"] == head
            and row["repository"]["full_name"] == repo
            and row["head_repository"]["full_name"] == repo
            and row["head_repository"]["id"] == row["repository"]["id"],
            "untrusted or mismatched run metadata",
        )
        return row

    dev = run(dev_run, "push")
    require(
        dev["status"] == "completed" and dev["conclusion"] == "success",
        "dev run did not succeed",
    )
    run(promotion_run, "pull_request")

    def rows(run_id, kind):
        result = get(f"actions/runs/{run_id}/{kind}?per_page=100")
        entries = result[kind]
        require(result["total_count"] == len(entries), "incomplete API page")
        return entries

    jobs = rows(dev_run, "jobs")
    require(
        len(jobs) == len(JOBS)
        and {job["name"] for job in jobs} == JOBS
        and all(
            job["status"] == "completed"
            and job["conclusion"] == "success"
            and job["run_id"] == dev_run
            for job in jobs
        ),
        "missing, unexpected or unsuccessful dev jobs",
    )
    artifacts = rows(dev_run, "artifacts")
    require(
        len(artifacts) == len(ARTIFACTS)
        and {artifact["name"] for artifact in artifacts} == ARTIFACTS,
        "missing, duplicate or unexpected evidence artifacts",
    )
    for artifact in artifacts:
        source = artifact["workflow_run"]
        require(
            artifact["expired"] is False
            and artifact["size_in_bytes"] > 0
            and re.fullmatch(r"sha256:[a-f0-9]{64}", artifact["digest"])
            and source["id"] == dev_run
            and source["head_sha"] == head
            and source["head_branch"] == "dev"
            and source["repository_id"] == dev["repository"]["id"]
            and source["head_repository_id"] == dev["repository"]["id"],
            "expired or mismatched evidence artifact",
        )

    plans = [
        job
        for job in rows(promotion_run, "jobs")
        if job["name"] == "plan" and job["run_id"] == promotion_run
    ]
    require(len(plans) == 1, "promotion plan not uniquely identified")
    completed = datetime.fromisoformat(dev["updated_at"])
    started = datetime.fromisoformat(plans[0]["started_at"])
    require(completed <= started, "dev evidence was not ready at promotion planning")
    result = {
        "metadata_candidate": True,
        "tree": tree,
        "dev_run": dev_run,
        "promotion_run": promotion_run,
        "artifact_ids": sorted(artifact["id"] for artifact in artifacts),
        "gate_authorized": False,
        "limitations": [
            "supplied merge SHA is not independently bound to promotion run",
            "policy trust, protected refs and external inputs are not verified",
            "dev artifacts are not main-revision artifacts",
        ],
    }
    if download is None:
        result["limitations"].append("report contents are not verified")
    else:
        expected = expected_inputs(fetch, repo, head)
        reports = []
        for artifact in artifacts:
            require(artifact["size_in_bytes"] <= MAX_ARCHIVE, "archive too large")
            data = download(f"repos/{repo}/actions/artifacts/{artifact['id']}/zip")
            reports.append(verify_archive(data, artifact, expected))
        result["reports"] = reports
    return result


def github_api(path):
    """Read authenticated GitHub metadata without custom credentials or caches."""
    return json.loads(
        subprocess.check_output(
            ["gh", "api", "--hostname", "github.com", path],
            timeout=30,
            text=True,
        )
    )


def github_archive(path):
    """Read an authenticated existing archive; do not extract it."""
    return subprocess.check_output(
        ["gh", "api", "--hostname", "github.com", path], timeout=120
    )


def main():
    """Run a diagnostic only, never modify repository or workflow state."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    parser.add_argument("--merge", required=True)
    parser.add_argument("--dev-run", required=True, type=int)
    parser.add_argument("--promotion-run", required=True, type=int)
    parser.add_argument("--verify-reports", action="store_true")
    args = vars(parser.parse_args())
    download = github_archive if args.pop("verify_reports") else None
    try:
        result = audit(github_api, **args, download=download)
    except (
        ValueError,
        KeyError,
        TypeError,
        OSError,
        subprocess.SubprocessError,
        zipfile.BadZipFile,
    ) as err:
        result = {
            "metadata_candidate": False,
            "gate_authorized": False,
            "reason": str(err),
        }
    print(json.dumps(result, indent=2))
    return 0 if result["metadata_candidate"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
