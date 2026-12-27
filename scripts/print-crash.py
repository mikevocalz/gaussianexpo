#!/usr/bin/env python3
"""Prints the part of an Apple crash report (.ips) that tells why the app stopped."""
import json
import sys


def print_frames(report, frames):
    images = report["usedImages"]
    for frame in frames[:60]:
        image = images[frame["imageIndex"]].get("name", "?")
        place = frame.get("symbol") or hex(frame["imageOffset"])
        source = f" ({frame['sourceFile']}:{frame.get('sourceLine', '?')})" if "sourceFile" in frame else ""
        print(f"    {image}  {place}{source}")


for path in sys.argv[1:]:
    with open(path) as file:
        file.readline()  # The first line is a summary for the system.
        report = json.load(file)
    print(path)
    for key in ("exception", "termination", "asi"):
        if key in report:
            print(f"  {key}: {json.dumps(report[key])}")
    if "lastExceptionBacktrace" in report:
        print("  uncaught exception, thrown at:")
        print_frames(report, report["lastExceptionBacktrace"])
    for index, thread in enumerate(report["threads"]):
        crashed = index == report.get("faultingThread")
        print(f"  thread {index} {thread.get('name') or thread.get('queue') or ''}{' crashed:' if crashed else ''}")
        if crashed:
            print_frames(report, thread["frames"])
