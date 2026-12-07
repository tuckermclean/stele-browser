#!/usr/bin/env python3
"""A6 vendor: the vendored tree matches Cargo.lock and ci/vendor-checksums.txt.

  check-vendor.py --lock Cargo.lock --vendor vendor --checksums ci/vendor-checksums.txt
  check-vendor.py --lock Cargo.lock --vendor vendor --write-checksums ci/vendor-checksums.txt

Prints exactly one `PASS|FAIL|PENDING A6 vendor: ...` line; exit 0 / 1 / 3.
`--vendor` is `cargo vendor --versioned-dirs` output (`<name>-<version>/`); a
missing directory is PENDING (the artifact is absent, nothing to check).

For each [[package]] of the lock (the root `stele` aside):
  * a path dependency (no source) fails;
  * a registry package must be vendored with `.cargo-checksum.json`'s `package`
    equal to the lock checksum;
  * a git package passes only as `git+URL?rev=<40 hex>#<the same 40 hex>`, and
    needs a checksums-file entry equal to the checksum of its vendored copy;
  * anything else fails.
Entries of the checksums file that the lock does not carry (the -Zbuild-std std
crates) are accounted-for extras: their vendored copy must match too. A vendored
directory that is in neither place, and a missing one, fail. The checksum of a
copy is the SHA-256 of one `<sha256 of file>  <path>\\n` line per entry of the
`files` map of its `.cargo-checksum.json`, sorted by path. The files themselves
are re-hashed against that map. Python 3 standard library only.
"""
import argparse
import hashlib
import json
import os
import re
import sys
import tomllib

LABEL = "A6 vendor"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
GIT_RE = re.compile(r"^git\+[^?#]+\?rev=([0-9a-f]{40})#([0-9a-f]{40})$")
MAX_NAMED = 8


def emit(kind, msg, code):
    print(f"{kind} {LABEL}: {msg}")
    sys.exit(code)


def fail(problems):
    shown = problems[:MAX_NAMED]
    more = f"; and {len(problems) - MAX_NAMED} more" if len(problems) > MAX_NAMED else ""
    emit("FAIL", "; ".join(shown) + more, 1)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_copy(vendor, dirname):
    """-> (package checksum or None, copy checksum, [files that differ]); raises
    ValueError when the directory has no readable .cargo-checksum.json."""
    d = os.path.join(vendor, dirname)
    try:
        with open(os.path.join(d, ".cargo-checksum.json"), encoding="utf-8") as f:
            meta = json.load(f)
        files = meta.get("files", {})
        package = meta.get("package")
        items = sorted(files.items(), key=lambda kv: kv[0].encode())
        canon = "".join(f"{h}  {p}\n" for p, h in items)
    except (OSError, ValueError, AttributeError) as e:
        raise ValueError(f"unreadable .cargo-checksum.json ({e})")
    bad = []
    for p, h in items:
        try:
            if sha256_file(os.path.join(d, p)) != h:
                bad.append(p)
        except OSError:
            bad.append(p)
    for root, _dirs, names in os.walk(d):
        for n in names:
            full = os.path.join(root, n)
            rel = os.path.relpath(full, d).replace(os.sep, "/")
            if rel != ".cargo-checksum.json" and rel not in files and os.path.isfile(full):
                bad.append(f"unlisted file {rel}")
    return package, hashlib.sha256(canon.encode()).hexdigest(), bad


def read_checksums(path):
    entries = {}
    if not os.path.isfile(path):
        emit("FAIL", f"checksums file {path} is missing", 1)
    try:
        with open(path, encoding="utf-8") as f:
            for n, line in enumerate(f, 1):
                line = line.strip()
                if not line or line.startswith("#"):
                    continue
                parts = line.split()
                if len(parts) != 4:
                    emit("FAIL", f"{path} line {n}: want '<name> <version> <source> <checksum>'", 1)
                entries[(parts[0], parts[1])] = (parts[2], parts[3])
    except FileNotFoundError:
        pass
    return entries


def vendored_dirs(vendor):
    return sorted(
        e for e in os.listdir(vendor)
        if os.path.isfile(os.path.join(vendor, e, ".cargo-checksum.json"))
    )


def crate_dirs(vendor):
    """Every non-hidden subdirectory of the vendor dir is a crate, checksum file or not."""
    return sorted(
        e for e in os.listdir(vendor)
        if not e.startswith(".") and os.path.isdir(os.path.join(vendor, e))
    )


def write_checksums(lock, vendor, out):
    packages = tomllib.load(open(lock, "rb")).get("package", [])
    locked = {f"{p['name']}-{p['version']}": p for p in packages if p.get("checksum")}
    git = {f"{p['name']}-{p['version']}": p for p in packages
           if str(p.get("source", "")).startswith("git+")}
    lines = []
    for d in vendored_dirs(vendor):
        if d in locked:
            continue
        package, copy_sum, _ = load_copy(vendor, d)
        if d in git:
            name, version, source = git[d]["name"], git[d]["version"], git[d]["source"]
        elif package is not None:
            m = re.match(r"^(.*?)-(\d+\.\d+\.\d+.*)$", d)
            name, version, source = m.group(1), m.group(2), REGISTRY
        else:
            print(f"cannot place vendored {d}: no lock entry and no registry checksum", file=sys.stderr)
            sys.exit(1)
        lines.append(f"{name} {version} {source} {copy_sum}\n")
    header = (
        "# ci/vendor-checksums.txt -- checksums of the vendored packages Cargo.lock does not checksum.\n"
        "# Format: <name> <version> <source> <checksum>; the checksum is the SHA-256 of one\n"
        "# '<sha256 of file>  <path>' line per entry of the copy's .cargo-checksum.json 'files' map, sorted by path.\n"
        "# Entries: rust-src's library crates (-Zbuild-std) and git packages (protolith).\n"
        "# Generated by `ci/vendor.sh --checksums` (ci/check-vendor.py --write-checksums).\n"
        "# Regenerate, and review the diff, when Cargo.lock changes or the toolchain pin\n"
        "# (rust-toolchain.toml) is re-pinned.\n"
    )
    with open(out, "w", encoding="utf-8") as f:
        f.write(header + "".join(sorted(lines)))
    print(f"wrote {out} ({len(lines)} entries)", file=sys.stderr)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lock", required=True)
    ap.add_argument("--vendor", required=True)
    ap.add_argument("--checksums")
    ap.add_argument("--write-checksums")
    a = ap.parse_args()

    if not os.path.isdir(a.vendor):
        emit("PENDING", f"no vendor directory at {a.vendor} (run ci/vendor.sh)", 3)
    if a.write_checksums:
        write_checksums(a.lock, a.vendor, a.write_checksums)
        return
    if not a.checksums:
        emit("FAIL", "--checksums is required", 1)
    try:
        packages = tomllib.load(open(a.lock, "rb")).get("package", [])
    except (OSError, tomllib.TOMLDecodeError) as e:
        emit("FAIL", f"cannot read {a.lock}: {e}", 1)
    entries = read_checksums(a.checksums)

    problems = []
    expected = {}  # dirname -> description
    git_wanted = {}  # dirname -> committed checksum
    for p in packages:
        name, version = p["name"], p["version"]
        d = f"{name}-{version}"
        src, chk = p.get("source"), p.get("checksum")
        if src is None:
            if name != "stele":
                problems.append(f"{name} {version}: path dependency")
            continue
        if src.startswith("registry+"):
            if not chk:
                problems.append(f"{name} {version}: registry package without a lock checksum")
                continue
            expected[d] = ("registry", chk)
        elif src.startswith("git+"):
            m = GIT_RE.match(src)
            if not m or m.group(1) != m.group(2):
                problems.append(f"{name} {version}: git source not pinned as ?rev=<full sha>#<same sha>: {src}")
                continue
            e = entries.get((name, version))
            if e is None:
                problems.append(f"{name} {version}: git package has no entry in {a.checksums}")
                continue
            if e[0] != src:
                problems.append(f"{name} {version}: source in {a.checksums} ({e[0]}) differs from Cargo.lock ({src})")
                continue
            expected[d] = ("copy", e[1])
        else:
            problems.append(f"{name} {version}: unsupported source {src}")
    locked_dirs = {f"{p['name']}-{p['version']}" for p in packages}
    for (name, version), (esrc, chk) in entries.items():
        d = f"{name}-{version}"
        if d not in locked_dirs:
            if esrc != REGISTRY:
                problems.append(f"{name} {version}: source in {a.checksums} ({esrc}) is not {REGISTRY}")
                continue
            expected[d] = ("copy", chk)

    have = set(crate_dirs(a.vendor))
    for d in sorted(expected):
        kind, want = expected[d]
        if d not in have:
            problems.append(f"{d}: missing from {a.vendor}")
            continue
        try:
            package, copy_sum, bad = load_copy(a.vendor, d)
        except ValueError as e:
            problems.append(f"{d}: {e}")
            continue
        if kind == "registry" and package != want:
            problems.append(f"{d}: registry checksum differs from Cargo.lock")
        elif kind == "copy" and copy_sum != want:
            problems.append(f"{d}: vendored copy differs from {a.checksums}")
        elif bad:
            problems.append(f"{d}: files differ from .cargo-checksum.json ({bad[0]})")
    for d in sorted(have - set(expected)):
        problems.append(f"{d}: extra vendored crate, not in Cargo.lock or {a.checksums}")

    if problems:
        fail(problems)
    emit("PASS", f"{len(have)} vendored packages match Cargo.lock "
         f"({len(entries)} accounted for in {a.checksums})", 0)


if __name__ == "__main__":
    main()
