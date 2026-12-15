#!/usr/bin/env python3
"""Local source/build observer. Run commands through it to bind results to source bytes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
STATE = Path(os.environ.get("SOLIDCRAFT_OBSERVE_STATE", str(ROOT / "target" / "agent-observe.json")))


def digest_file(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def source_digest():
    # Include tracked and nonignored untracked files, including their names and bytes.
    result = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT, check=True, stdout=subprocess.PIPE)
    h = hashlib.sha256()
    for raw in sorted(set(result.stdout.split(b"\0")) - {b""}):
        path = ROOT / os.fsdecode(raw)
        if path.is_symlink():
            data = b"link\0" + os.fsencode(os.readlink(path))
        elif path.is_file():
            data = bytes.fromhex(digest_file(path))
        else:
            data = b"missing"
        h.update(len(raw).to_bytes(8, "big")); h.update(raw); h.update(data)
    return h.hexdigest()


def read_state():
    try:
        return json.loads(STATE.read_text())
    except (FileNotFoundError, ValueError, OSError):
        return {}


def write_state(data):
    STATE.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix=".observe-", dir=STATE.parent)
    try:
        with os.fdopen(fd, "w") as f:
            json.dump(data, f, sort_keys=True); f.write("\n")
        os.replace(name, STATE)
    finally:
        if os.path.exists(name): os.unlink(name)


def status(binary):
    src = source_digest()
    state = read_state()
    p = Path(binary).resolve() if binary else None
    binary_hash = digest_file(p) if p and p.is_file() else None
    build = state.get("build", {})
    matches = bool(binary_hash and build.get("exit_code") == 0 and build.get("source_before") == src == build.get("source_after") and build.get("binary_sha256") == binary_hash and build.get("binary_path") == str(p))
    return {"source_sha256": src, "binary_path": str(p) if p else None,
            "binary_sha256": binary_hash, "binary_matches_recorded_build_observation": matches,
            "build": build or None, "last_check": state.get("check"),
            "limits": ["A matching file hash does not identify code loaded in a running process.", "A successful build or check does not prove model correctness.", "Only commands run through this observer have recorded outcomes.", "Source hashing excludes ignored files, environment, external dependencies and transient edits; it is not a hermetic build proof.", "A recorded command can be arbitrary and does not prove that it produced the binary."]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    s = sub.add_parser("status"); s.add_argument("--binary")
    w = sub.add_parser("watch"); w.add_argument("--binary"); w.add_argument("--interval", type=float, default=2.0)
    r = sub.add_parser("run"); r.add_argument("--kind", required=True, choices=("build", "check")); r.add_argument("--binary"); r.add_argument("command", nargs=argparse.REMAINDER)
    a = parser.parse_args()
    if a.action == "watch":
        if a.interval < 0.2: parser.error("interval must be at least 0.2 seconds")
        while True:
            print(json.dumps(status(a.binary), sort_keys=True), flush=True); time.sleep(a.interval)
    if a.action == "status":
        print(json.dumps(status(a.binary), indent=2, sort_keys=True)); return 0
    cmd = a.command[1:] if a.command and a.command[0] == "--" else a.command
    if not cmd: parser.error("run requires a command after --")
    if a.kind == "build" and not a.binary: parser.error("build requires --binary")
    before = source_digest(); started = time.time()
    state = read_state()
    state[a.kind] = {"state": "running", "command": cmd, "started_unix": started, "observer_pid": os.getpid(), "source_before": before}
    write_state(state)
    try:
        code = subprocess.run(cmd, cwd=ROOT).returncode
    except (OSError, KeyboardInterrupt) as error:
        state[a.kind] = {**state[a.kind], "state": "interrupted_or_failed_to_start", "error": str(error)}
        write_state(state)
        raise
    after = source_digest()
    p = Path(a.binary).resolve() if a.binary else None
    record = {"state": "finished", "command": cmd, "exit_code": code, "started_unix": started, "elapsed_ms": round((time.time()-started)*1000), "source_before": before, "source_after": after, "binary_path": str(p) if p else None, "binary_sha256": digest_file(p) if code == 0 and p and p.is_file() else None}
    state = read_state(); state[a.kind] = record; write_state(state)
    print(json.dumps({"recorded": a.kind, **record}, sort_keys=True), file=sys.stderr)
    return code


if __name__ == "__main__":
    try: sys.exit(main())
    except KeyboardInterrupt: sys.exit(130)
