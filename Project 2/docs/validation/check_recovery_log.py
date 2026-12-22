"""Check Lane 1 event logs. Control evidence only; inspect Programme video separately."""
import argparse
import json
import sys
from collections import Counter
from pathlib import Path

def verify(events, mode, min_seconds, require_patch):
    errors = []
    counts = Counter()
    starts = []
    stops = []
    enabled = False
    waiting = False
    recovery_count = 0
    takes_after_recovery = 0
    pending = {"crop": None, "take": None}
    for index, event in enumerate(events, 1):
        name, data = event.get("event"), event.get("data", {})
        counts[name] += 1
        if name == "session_started":
            starts.append(data)
        elif name == "automation_enabled":
            if waiting:
                errors.append(f"Line {index}: new arm within recovery interval")
            enabled = True
        elif name == "automation_paused":
            enabled = False
        elif name == "recovery_waiting":
            enabled = False
            waiting = True
        elif name == "automation_recovered":
            if not waiting:
                errors.append(f"Line {index}: recovery without a recorded wait")
            waiting = False
            enabled = True
            recovery_count += 1
        elif name in ("crop_requested", "take_requested"):
            kind = name.split("_")[0]
            if not enabled or waiting:
                errors.append(f"Line {index}: {name} outside an armed interval")
            if pending[kind] is not None:
                errors.append(f"Line {index}: overlapping {kind} requests")
            pending[kind] = data.get("mode")
        elif name in ("crop_verified", "take_verified"):
            kind = name.split("_")[0]
            if pending[kind] is None or pending[kind] != data.get("mode"):
                errors.append(f"Line {index}: {name} missing matching request")
            pending[kind] = None
            if kind == "take" and recovery_count:
                takes_after_recovery += 1
        elif name in ("control_error", "runtime_stop", "arm_failed", "recovery_cancelled"):
            enabled = False
            errors.append(f"Line {index}: {name}: {data}")
        elif name == "stopped":
            enabled = False
            stops.append(data)
    if len(starts) != 1 or len(stops) != 1:
        errors.append("Expected one complete session_started/stopped pair")
    if require_patch and (not starts or starts[0].get("recovery_policy") != "bounded-120s-v1"):
        errors.append("Expected patched recovery policy marker")
    end = stops[-1] if stops else {}
    if end.get("reason") != "duration reached":
        errors.append(f"Unexpected stop reason: {end.get('reason')}")
    if end.get("frames", 0) <= 0:
        errors.append("No processed frames")
    if end.get("elapsed_seconds", 0) < min_seconds:
        errors.append(f"Run shorter than {min_seconds} seconds")
    if waiting:
        errors.append("Source recovery remained unverified at end")
    for kind in pending:
        if pending[kind] is not None or counts[kind+"_requested"] != counts[kind+"_verified"]:
            errors.append(f"Unmatched {kind} requests/readbacks")
    if mode == "read-only":
        if counts["automation_enabled"] or counts["automation_recovered"] or counts["crop_requested"] or counts["take_requested"]:
            errors.append("Read-only run performed or enabled writes")
    elif mode in ("recovery", "soak"):
        if counts["automation_enabled"] < 1 or counts["take_verified"] < 1:
            errors.append("No verified enabled Programme take")
        if mode == "recovery" and (not recovery_count or not takes_after_recovery):
            errors.append("No verified automatic recovery followed by a verified take")
        if mode == "recovery" and not counts["mjpeg_retry"]:
            errors.append("No MJPEG retry event; disconnect test not established")
    summary = {"mode": mode, "result": "FAIL" if errors else "PASS",
               "frames": end.get("frames"), "elapsed_seconds": end.get("elapsed_seconds"),
               "mean_inference_ms": end.get("mean_inference_ms"),
               "verified_takes": counts["take_verified"], "verified_crops": counts["crop_verified"],
               "mjpeg_retries": counts["mjpeg_retry"], "verified_recoveries": recovery_count,
               "takes_after_recovery": takes_after_recovery, "errors": errors}
    return summary

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    parser.add_argument("--mode", choices=["read-only", "recovery", "soak"], required=True)
    parser.add_argument("--min-seconds", type=float)
    parser.add_argument("--allow-legacy", action="store_true", help="for old logs only")
    args = parser.parse_args()
    minimum = args.min_seconds if args.min_seconds is not None else {"read-only":29, "recovery":299, "soak":599}[args.mode]
    try:
        events = [json.loads(line) for line in args.path.read_text(encoding="utf-8-sig").splitlines() if line.strip()]
        result = verify(events, args.mode, minimum, not args.allow_legacy)
    except (OSError, ValueError, TypeError, AttributeError) as e:
        print(f"FAIL: invalid log: {e}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return int(result["result"] != "PASS")

if __name__ == "__main__":
    raise SystemExit(main())
