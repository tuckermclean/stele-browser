#!/usr/bin/env python3
"""A6 provenance: the binary's cargo-auditable `.dep-v0` section lists exactly
the packages the i486 runtime graph has.

  check-provenance.py --bin <elf> --metadata <cargo-metadata.json>

<cargo-metadata.json> is `cargo metadata --format-version=1 -Zjson-target-spec
--filter-platform targets/i486-monolith-linux-musl.json` output; the expected
(name, version) set is tools/gen-attestations.py's `walk_runtime_graph` over it
(imported, not copied). The section is zlib-compressed JSON; its set is the
packages that are neither `"root": true` nor `"kind": "build"`. The binary is
only read, never written. Prints one `PASS|FAIL|PENDING A6 provenance: ...`
line; exit 0 / 1 / 3. Python 3 standard library only.
"""
import argparse
import importlib.util
import json
import os
import struct
import sys
import zlib

LABEL = "A6 provenance"
SECTION = ".dep-v0"


def emit(kind, msg, code):
    print(f"{kind} {LABEL}: {msg}")
    sys.exit(code)


def elf_section(path, want):
    """Bytes of section `want` in the ELF at `path`, or None."""
    with open(path, "rb") as f:
        ident = f.read(16)
        if len(ident) < 16 or ident[:4] != b"\x7fELF" or ident[4] not in (1, 2) or ident[5] not in (1, 2):
            return None
        is64 = ident[4] == 2
        e = "<" if ident[5] == 1 else ">"
        if is64:
            hdr = f.read(48)
            shoff, = struct.unpack_from(e + "Q", hdr, 24)
            shentsize, shnum, shstrndx = struct.unpack_from(e + "HHH", hdr, 42)
        else:
            hdr = f.read(36)
            shoff, = struct.unpack_from(e + "I", hdr, 16)
            shentsize, shnum, shstrndx = struct.unpack_from(e + "HHH", hdr, 30)
        if shoff == 0 or shnum == 0:
            return None

        def section(i):
            f.seek(shoff + i * shentsize)
            raw = f.read(shentsize)
            if is64:
                name, = struct.unpack_from(e + "I", raw, 0)
                off, size = struct.unpack_from(e + "QQ", raw, 24)
            else:
                name, = struct.unpack_from(e + "I", raw, 0)
                off, size = struct.unpack_from(e + "II", raw, 16)
            return name, off, size

        _, stroff, strsize = section(shstrndx)
        f.seek(stroff)
        strtab = f.read(strsize)
        for i in range(shnum):
            name, off, size = section(i)
            end = strtab.find(b"\0", name)
            if strtab[name:end] == want.encode():
                f.seek(off)
                return f.read(size)
    return None


def expected_set(meta_path):
    here = os.path.dirname(os.path.abspath(__file__))
    gen = os.path.join(here, "..", "tools", "gen-attestations.py")
    sys.dont_write_bytecode = True  # never write tools/__pycache__
    spec = importlib.util.spec_from_file_location("gen_attestations", gen)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["gen_attestations"] = mod  # dataclasses look the module up
    spec.loader.exec_module(mod)
    with open(meta_path, encoding="utf-8") as f:
        meta = json.load(f)
    return {(p["name"], p["version"]) for p in mod.walk_runtime_graph(meta)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--metadata", required=True)
    a = ap.parse_args()

    if not os.path.isfile(a.bin):
        emit("PENDING", f"no binary at {a.bin}", 3)
    if not os.path.isfile(a.metadata):
        emit("PENDING", f"no cargo metadata at {a.metadata}", 3)
    try:
        want = expected_set(a.metadata)
    except Exception as e:  # unreadable metadata or generator
        emit("FAIL", f"cannot derive the expected package set from {a.metadata}: {e}", 1)
    try:
        blob = elf_section(a.bin, SECTION)
    except (OSError, struct.error):
        blob = None
    if blob is None:
        emit("FAIL", f"{a.bin} has no {SECTION} section (not built with cargo auditable?)", 1)
    try:
        data = json.loads(zlib.decompress(blob))
        have = {
            (p["name"], p["version"])
            for p in data["packages"]
            if not p.get("root") and p.get("kind") != "build"
        }
    except (zlib.error, ValueError, KeyError, TypeError):
        emit("FAIL", f"{SECTION} section of {a.bin} is not zlib-compressed cargo-auditable JSON", 1)

    missing = sorted(want - have)
    extra = sorted(have - want)
    if missing or extra:
        parts = []
        if missing:
            parts.append("in the runtime graph but not in " + SECTION + ": " + ", ".join(f"{n} {v}" for n, v in missing))
        if extra:
            parts.append("in " + SECTION + " but not in the runtime graph: " + ", ".join(f"{n} {v}" for n, v in extra))
        emit("FAIL", "; ".join(parts), 1)
    emit("PASS", f"{SECTION} lists the {len(want)} runtime packages of the i486 graph", 0)


if __name__ == "__main__":
    main()
