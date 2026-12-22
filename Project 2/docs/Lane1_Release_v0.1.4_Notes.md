# Lane 1 - Production Release Candidate v0.1.4

## Release Status

Validated release candidate for GodwinMix 0.3.37 on Windows.

## Completed Features

- Native Rust AI Director service
- YOLOX Nano person detection using ONNX Runtime
- Participant tracking and audience filtering
- Automatic Wide, Two and Close framing
- Verified crop updates and Programme switching
- Automatic MJPEG reconnection and recovery
- Manual operator override and safe stop
- Configurable video source ID
- Session duration from 30 seconds to 8 hours
- Production and QA feature separation
- Optimized release executable

## Validation Results

| Test | Result |
|---|---|
| Release unit tests | 20/20 PASS |
| Plugin manifest validation | PASS |
| GodwinMix installation | PASS |
| Read-only test | 333 frames, zero writes |
| Automatic control smoke test | 781 frames, 2 takes, 7 crops |
| Operator stop test | PASS |
| 90-minute session configuration | PASS |
| v0.1.3 automatic reconnection test | PASS |
| v0.1.3 10-minute stability test | PASS |

## Build

Place the source directory inside the compatible GodwinMix
checkout so that the relative SDK dependency resolves.

cargo build --release --features native-service --bin lane1_service -j 2

Do not enable the qa-recovery feature for production builds.

## Usage

The start tool requires an explicit source ID and enable flag.
All three dedicated AI scenes must contain the same selected source.

Supported tools: start, status and stop.

## Deployment Status

Phase 1: Release candidate prepared and locally validated.

Phase 2: Pending real-camera validation, extended stability
testing, target-environment deployment and production approval.

The 90-minute session configuration was accepted, but the
operator stop test intentionally ended after 16 seconds.

The local release package is Lane1_Release_v0.1.4.zip.
Binary redistribution requires license verification.
