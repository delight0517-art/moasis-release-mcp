#!/usr/bin/env python3
"""Verify matrix CI, recover build capacity and install the exact MCP checkout."""
# @moasis-feature:verified-macos-mcp-delivery
# @provenance:rogan-core

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import tempfile
from pathlib import Path

REPO = "delight0517-art/moasis-release-mcp"
ROOT = Path(__file__).resolve().parent.parent
GIB = 1024**3
RESERVE = 20 * GIB
PEAK_GIB = 0.35
JOBS = {f"build ({os_name})" for os_name in ("ubuntu-latest", "macos-latest", "windows-latest")}
HOME = Path.home()


def run(*args, capture=True, timeout=60):
    return subprocess.run(
        args, cwd=ROOT, text=True, check=True, timeout=timeout,
        stdout=subprocess.PIPE if capture else None,
    ).stdout


def github(*args):
    workflow_control = HOME / ".codex/bin/workflow-control"
    if workflow_control.is_file():
        return run(workflow_control, "github-run", REPO, "--", "gh", *args)
    return run("gh", *args)


def check_ci(run_id, commit):
    receipt = json.loads(github(
        "run", "view", str(run_id), "--repo", REPO, "--json",
        "headSha,headBranch,status,conclusion,workflowName,jobs,url",
    ))
    jobs = {job["name"]: job["conclusion"] for job in receipt["jobs"]}
    if receipt["headSha"] != commit or receipt["headBranch"] != "main" or receipt["workflowName"] != "Rust CI":
        raise ValueError("CI run does not match the exact mainline checkout and workflow")
    if receipt["status"] != "completed" or receipt["conclusion"] != "success":
        raise ValueError(f"CI has not passed: {receipt['status']} {receipt['conclusion']} ({receipt['url']})")
    if any(jobs.get(job) != "success" for job in JOBS):
        raise ValueError(f"Missing successful CI jobs: {sorted(job for job in JOBS if jobs.get(job) != 'success')}")
    print(json.dumps({"stage": "ci", "commit": commit, "run": receipt["url"], "jobs": jobs}), flush=True)


def current_run(commit):
    runs = json.loads(github(
        "run", "list", "--repo", REPO, "--workflow", "ci.yml", "--branch", "main",
        "--commit", commit, "--limit", "1", "--json", "databaseId",
    ))
    if not runs:
        raise ValueError("This commit has no mainline CI run yet")
    return runs[0]["databaseId"]


def ensure_capacity():
    required = RESERVE + int(PEAK_GIB * GIB)
    free = shutil.disk_usage(ROOT).free
    if free < required:
        raise ValueError(
            f"Build needs {required / GIB:.2f} GiB free; measured {free / GIB:.2f} GiB. "
            "Use Space Keeper to review a safe cleanup candidate, then retry."
        )


def digest(path):
    with path.open("rb") as binary:
        return hashlib.file_digest(binary, "sha256").hexdigest()


def install(commit):
    if platform.system() != "Darwin":
        raise ValueError("Local installation is macOS only")
    if run("git", "status", "--porcelain").strip():
        raise ValueError("Build checkout must be clean")
    ensure_capacity()
    cargo = shutil.which("cargo") or str(HOME / ".cargo/bin/cargo")
    run(HOME / "bin/storage-guard", "run", "--task", "moasis-play-ci-delivery",
        "--peak-gib", str(PEAK_GIB), "--target", ROOT, "--",
        cargo, "build", "--release", "--locked", "--target-dir", ROOT / "target",
        capture=False, timeout=600)
    if run("git", "rev-parse", "HEAD").strip() != commit or run("git", "status", "--porcelain").strip():
        raise ValueError("Checkout changed during build")
    if shutil.disk_usage(ROOT).free < RESERVE:
        raise ValueError("20 GiB post-build reserve not met")
    candidate = ROOT / "target/release/moasis-release-mcp"
    installed = HOME / ".local/bin/moasis-release-mcp"
    rollback = installed.with_suffix(".rollback")
    if installed.is_symlink() or rollback.is_symlink():
        raise ValueError("Expected regular MCP installation and rollback paths")
    run("codesign", "--verify", "--strict", candidate)
    expected = digest(candidate)
    if not installed.exists() or digest(installed) != expected:
        with tempfile.TemporaryDirectory(prefix=".moasis-release-mcp-", dir=installed.parent) as temporary:
            temporary = Path(temporary)
            incoming = temporary / "incoming"
            shutil.copy2(candidate, incoming)
            if digest(incoming) != expected:
                raise ValueError("Staged binary digest changed")
            if installed.exists():
                previous = temporary / "previous"
                shutil.copy2(installed, previous)
                os.replace(previous, rollback)
            os.replace(incoming, installed)
    run("codesign", "--verify", "--strict", installed)
    if digest(installed) != expected:
        raise ValueError("Installed binary digest does not match")
    print(json.dumps({"stage": "install", "commit": commit, "sha256": expected,
                      "path": str(installed), "connected_client": "requires readback"}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-id", type=int, help="Override discovery with an exact GitHub Actions run ID")
    parser.add_argument("--ci-only", action="store_true")
    args = parser.parse_args()
    try:
        commit = run("git", "rev-parse", "HEAD").strip()
        check_ci(args.run_id or current_run(commit), commit)
        if not args.ci_only:
            install(commit)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"Delivery stopped: {error}\n")


if __name__ == "__main__":
    main()
