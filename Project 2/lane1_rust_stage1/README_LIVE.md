# Lane 1 checkpoint 2 — live standalone Rust controller

Uses the already-built stage 1 detector and geometry modules. This overlay adds a second binary `lane1_live`; it does NOT rebuild or modify the GodwinMix application, create scenes, or edit the Python reference. Native SDK packaging remains a separate milestone.

## Apply and build

Extract the contents of this ZIP **into the existing `C:\Users\sandj\GodwinMix\lane1_rust_stage1` folder**, overwriting only the stage-1 Cargo.toml (adds the HTTP dependency). It preserves detector.rs, geometry.rs, main.rs, fixtures and previous results. Normal PowerShell, not Git Bash:

```powershell
cd "$HOME\GodwinMix\lane1_rust_stage1"
$env:Path = "$HOME\.cargo\bin;$env:Path"
cargo test --bin lane1_live -j 2
if ($LASTEXITCODE -eq 0) { cargo build --bin lane1_live -j 2 }
```

Nine unit tests should pass (5 existing + crop, scene validation, URL encoding, MJPEG split markers). Windows build and runtime of this new binary are not yet verified. Previous Task 13 passed with exactly matching detections on all three Programme fixtures; it remains an unchanged standalone binary.

## Live read-only check first

Open GodwinMix, play the source video (source ID `youtube-com`) and stop any Python or other director. Do not start broadcast/recording. In the same PowerShell:

```powershell
$dll = python -c "from pathlib import Path; import onnxruntime as o; print(Path(o.__file__).parent/'capi'/'onnxruntime.dll')"
& .\target\debug\lane1_live.exe --model ..\yolox_nano.onnx --dll "$dll" --seconds 30 --read-only
```

Do not press G on the initial check. Observe status and tracks, actual frame count, native inference latency, and plans. The API registry and existing scenes are checked by GET only. In this run, --read-only prevents arming even if G is pressed. This intentionally uses console controls, not the Python OpenCV GUI.

## Authorized test only, after read-only result reviewed

Repeat without `--seconds 30 --read-only` for interactive runtime. `G` then Enter enables verified scene takes on moving video with stable tracks; `G` again pauses. `R x1 y1 x2 y2` then Enter calibrates an ROI in normalized source coordinates and pauses; `A` then Enter clears ROI and pauses. `Q` then Enter stops. Stop Python V3 before enabling. Adaptive stage estimate is heuristic; verify real people, excludes some but not all background portraits. Close test may use manual ROI calibration; that is not speaker identification.

Uses only dedicated existing `Lane1 AI Wide/Two/Close` scenes, each verified to contain exactly one item referencing `youtube-com`. No scene creation. Runtime API registry and version checked before arming. Every crop and take verifies state; disarms on errors, manual programme changes, stale frames. On reconnect auto-rearm only after fresh motion/stable tracks plus same core, canvas, expected programme, scene/item identity; otherwise operator rearm required. HTTP snapshots cooldown 20 seconds, 60 seconds after 429. Logs and snapshots in timestamped `runs` directory. No credentials are written to logs or pasted into commands. Network timeouts can delay console response temporarily.

## Limitations

This is an SDK-independent Rust executable using the GodwinMix local control API; it is not a GodwinMix-managed native plugin. Production plugin packaging needs confirmed SDK capabilities from the actual source repo. Runtime tests and visual output are required before marking Tasks 14–15 complete. Live outage/recovery test still pending.
