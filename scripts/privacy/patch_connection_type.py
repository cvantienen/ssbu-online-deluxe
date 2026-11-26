#!/usr/bin/env python3
"""Mask the outgoing interface byte in the official PIA manager v1.3.0.

Usage: python3 scripts/privacy/patch_connection_type.py ORIGINAL.nro OUTPUT.nro
The input is never modified. See README.md in this directory for evidence and limits.
"""
import argparse
import hashlib
from pathlib import Path


ORIGINAL_SHA256 = "e07aa1bfb9060b8ed8e1f5c9c11c80c48d5e2275915888f82120c8bd288ae5ff"
PATCH_OFFSET = 0x2CC0
ORIGINAL_INSTRUCTION = bytes.fromhex("68 d2 1a 38")
MASKED_INSTRUCTION = bytes.fromhex("7f d2 1a 38")


def patch(original: bytes) -> bytes:
    if hashlib.sha256(original).hexdigest() != ORIGINAL_SHA256:
        raise ValueError("Unsupported input: expected the official ssbu-pia-manager v1.3.0 NRO")
    if original[PATCH_OFFSET:PATCH_OFFSET + 4] != ORIGINAL_INSTRUCTION:
        raise ValueError("Outgoing interface instruction does not match")
    # sturb w8, [x19, #-0x53] -> sturb wzr, [x19, #-0x53].
    # Keep the 0x45 announcement marker and all other packet fields unchanged.
    return (original[:PATCH_OFFSET] + MASKED_INSTRUCTION
            + original[PATCH_OFFSET + 4:])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.original.resolve() == args.output.resolve():
        parser.error("Output must be a separate file; retain the original as a backup")
    try:
        masked = patch(args.original.read_bytes())
        args.output.parent.mkdir(parents=True, exist_ok=True)
        with args.output.open("xb") as output:
            output.write(masked)
    except (OSError, ValueError) as error:
        parser.exit(1, f"Error: {error}\n")
    print(f"Created {args.output}")
    print(f"SHA-256: {hashlib.sha256(masked).hexdigest()}")


if __name__ == "__main__":
    main()
