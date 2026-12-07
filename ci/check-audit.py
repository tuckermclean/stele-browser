#!/usr/bin/env python3
"""A6 audit: `cargo audit` over Cargo.lock against a freshly fetched advisory db.

  check-audit.py --lock Cargo.lock --db-url <git url or path> --cache <dir>

Fetches the db with git into <cache>/advisory-db (clone, or update); a failed
fetch is PENDING. Runs `cargo audit --file <lock> --db <dir> --no-fetch`, found
through PATH: `cargo` or the subcommand absent is PENDING, exit 0 is PASS
(warnings, e.g. unsound or unmaintained advisories, do not fail) and the line
carries the db's `git rev-parse HEAD`, exit 1 is FAIL naming the crates
reported. Prints one `PASS|FAIL|PENDING A6 audit: ...` line; exit 0 / 1 / 3.
Python 3 standard library only.
"""
import argparse
import os
import re
import subprocess
import sys

LABEL = "A6 audit"


def emit(kind, msg, code):
    print(f"{kind} {LABEL}: {msg}")
    sys.exit(code)


def run(cmd, **kw):
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0")
    return subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True, env=env, **kw)


def fetch_db(url, cache):
    """-> (dir, rev) or raises RuntimeError."""
    dest = os.path.join(cache, "advisory-db")
    try:
        os.makedirs(cache, exist_ok=True)
        if os.path.isdir(os.path.join(dest, ".git")):
            steps = [
                ["git", "-C", dest, "remote", "set-url", "origin", url],
                ["git", "-C", dest, "fetch", "--quiet", "--depth", "1", "origin", "HEAD"],
                ["git", "-C", dest, "reset", "--quiet", "--hard", "FETCH_HEAD"],
            ]
        else:
            steps = [["git", "clone", "--quiet", "--depth", "1", url, dest]]
        for cmd in steps:
            r = run(cmd)
            if r.returncode != 0:
                raise RuntimeError(r.stderr.strip().splitlines()[-1] if r.stderr.strip() else f"{cmd[1]} failed")
        r = run(["git", "-C", dest, "rev-parse", "HEAD"])
        if r.returncode != 0 or not r.stdout.strip():
            raise RuntimeError("rev-parse HEAD failed")
    except OSError as e:
        raise RuntimeError(str(e))
    return dest, r.stdout.strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lock", required=True)
    ap.add_argument("--db-url", required=True)
    ap.add_argument("--cache", required=True)
    a = ap.parse_args()

    try:
        db, rev = fetch_db(a.db_url, a.cache)
    except RuntimeError as e:
        emit("PENDING", f"advisory db not fetched from {a.db_url}: {e}", 3)
    try:
        r = run(["cargo", "audit", "--file", a.lock, "--db", db, "--no-fetch"])
    except OSError:
        emit("PENDING", "cargo not found (cargo-audit not installed)", 3)
    out = r.stdout + "\n" + r.stderr
    if r.returncode == 101 and "no such command" in out:
        emit("PENDING", "cargo-audit not installed (cargo has no `audit` subcommand)", 3)
    if r.returncode == 0:
        emit("PASS", f"cargo audit clean against advisory-db {rev}", 0)
    crates = []
    for m in re.finditer(r"^\s*Crate:\s+(\S+)", out, re.M):
        if m.group(1) not in crates:
            crates.append(m.group(1))
    if r.returncode == 1:
        what = ", ".join(crates) if crates else "see cargo audit output"
        emit("FAIL", f"cargo audit reports vulnerabilities in {what} (advisory-db {rev})", 1)
    emit("FAIL", f"cargo audit exited {r.returncode} (advisory-db {rev})", 1)


if __name__ == "__main__":
    main()
