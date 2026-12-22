# GodwinMix Lane 1 — Operator & developer handover
**21 December 2026 · Native service v0.1.0 · GodwinMix 0.3.37 (Windows x64)**

The plugin is already installed and verified on the test machine. No rebuild or reinstall is required for everyday operation. Lane 1 is a supervised framing director, not an active-speaker detector. Unattended reconnection is not yet validated.

## 1. Before starting

- Open GodwinMix and play the `youtube-com` source. Confirm moving video.
- Ensure the three dedicated AI scenes exist: `Lane1 AI Wide`, `Lane1 AI Two`, `Lane1 AI Close`.
- Do not run the Python prototype or standalone Rust CLI in parallel.
- Use a test project/no live destinations. The enabled plugin may change Programme to an AI scene. It does not control broadcast destinations.
- Keep the existing validated source and plugin bundle backed up; no changes to other scenes are needed.

## 2. Open PowerShell and set up the local operator helper

Run this block once per new PowerShell session, after GodwinMix starts. Never paste the token into chat or logs.

```powershell
cd "$HOME\GodwinMix\lane1_rust_stage1"
$root = Join-Path $env:APPDATA "mix.godwin.desktop"
$port = (Get-Content "$root\local-core.port" -Raw).Trim()
$token = (Get-Content "$root\core-token" -Raw).Trim()
$headers = @{ Authorization = "Bearer $token" }

function Invoke-Lane1($name, $argsMap = @{}) {
    Invoke-RestMethod -Method Post `
      -Uri "http://127.0.0.1:$port/api/v1/tool/call" `
      -Headers $headers `
      -ContentType "application/json" `
      -Body (@{
          name = "lane1-director/$name"
          arguments = $argsMap
      } | ConvertTo-Json -Depth 5)
}
Invoke-Lane1 "status" | ConvertTo-Json -Depth 10
```

The service is idle or completed when not running. The helper uses the local operator's token to invoke the installed tools; the service itself uses its own host-issued scoped credentials.

## 3. Read-only check (30 seconds)

```powershell
Invoke-Lane1 "start" @{enable=$false; seconds=30}
```

After it ends, check:

```powershell
(Invoke-Lane1 "status").structured_content | ConvertTo-Json -Depth 10
```

Expect completed, processed frames, zero verified takes and crops. Confirm Programme has not changed. If no fresh frames, stop and check the source; do not arm automation.

## 4. Enable automatic framing (5 minutes)

Only after the read-only session finishes and the operator explicitly approves Programme changes:

```powershell
Invoke-Lane1 "start" @{enable=$true; seconds=300}
```

Allowed duration: integer 30–600 seconds; default 180. Start returns `starting` and initially `READ ONLY` while setup runs. Check that it becomes `AUTO ON`. Do not start a second session while one is running.

```powershell
do {
    $s = (Invoke-Lane1 "status").structured_content
    Write-Host "State: $($s.state) | Takes: $($s.verified_takes) | Crops: $($s.verified_crops)"
    if ($s.state -in @("starting","running","stopping")) {
        Start-Sleep -Seconds 15
    }
} while ($s.state -in @("starting","running","stopping"))
$s | ConvertTo-Json -Depth 10
```

Watch actual Programme (red panel) in GodwinMix. Wide is full-frame/safe fallback, Two frames two selected people and Close frames one selected person when stable. Source shots and safety guards influence decisions. Scene verification confirms the API readback, not perfect composition.

On normal timeout, expect top-level `state=completed`, `automation=READ ONLY`, and reason `duration reached`. Nested `status.automation` may still say AUTO ON because it describes the last frame, not current permission to write.

## 5. Stop or recover

```powershell
Invoke-Lane1 "stop"
Invoke-Lane1 "status" | ConvertTo-Json -Depth 10
```

Use stop for manual override. No new automation writes after cancellation is observed; an already in-flight request can finish. Wait for the worker to stop before manually taking a different scene. Last Programme stays as-is; it is not automatically restored. Ctrl+C on the polling loop only stops polling, not the native worker.

If `RECOVERY WAIT` / `Source stalled; stop writes` appears, the service stops writes. If it ends with `MJPEG reconnect attempts exhausted`, restore the source playback in GodwinMix, check service status and use a new read-only run. After it completes successfully, explicitly start a new enabled run if desired. Automatic reconnection after actual source restart failed once in validation; manual restart of the Lane 1 worker succeeded.

## 6. Optional fixed ROI calibration

Use normalized coordinates [left, top, right, bottom] between 0 and 1. Optional example from the controlled two-person test, NOT a universal stage region:

```powershell
Invoke-Lane1 "start" @{
    enable = $true
    seconds = 60
    roi = @(0.63, 0.08, 0.88, 0.40)
    fixed_roi = $true
}
```

This selects a spatial region, not a speaker identity. Prefer default adaptive mode for changing camera shots. Fixed ROI can lose a person on a cut or include a different person later.

## 7. Find logs and screenshots

```powershell
$s = (Invoke-Lane1 "status").structured_content
$s | ConvertTo-Json -Depth 10
if ($s.log_directory -and (Test-Path $s.log_directory)) {
    explorer.exe "$($s.log_directory)"
}
```

Evidence lives in `%LOCALAPPDATA%\GodwinMix-Lane1\runs\native_<epoch>\`. Preserve events.jsonl and Programme JPEGs. Use `crop_verified` and `take_verified` for confirmed readback, and `stopped` for termination reason. Snapshot capture is throttled and not guaranteed for every switch. Inspect real frames, not just scene names.

## 8. Developer reference — rebuild only if required

Existing source: `%USERPROFILE%\GodwinMix\lane1_rust_stage1\` (folder name retained through all three Rust stages).
Requirements: Rust MSVC/Cargo, C++ toolchain and Windows SDK; the user's GodwinMix checkout including crates/godwinmix-sdk and crates/godwinmix-protocol; local YOLOX Nano model; matching CPU ONNX Runtime DLL used by the validated build (1.32.0). Python is used below only to locate the DLL, not to run the native detector.

```powershell
cd "$HOME\GodwinMix\lane1_rust_stage1"
$env:Path = "$HOME\.cargo\bin;$env:Path"
cargo test --features native-service --bin lane1_service -j 2
if ($LASTEXITCODE -eq 0) {
    cargo build --features native-service --bin lane1_service -j 2
}
```

Only after a successful build, prepare a local bundle (this does not yet update the installed service):

```powershell
New-Item -ItemType Directory -Force -Path .\native_bundle\bin,.\native_bundle\models,.\native_bundle\runtime | Out-Null
Copy-Item .\target\debug\lane1_service.exe .\native_bundle\bin\ -Force
Copy-Item ..\yolox_nano.onnx .\native_bundle\models\ -Force
$dll = python -c "from pathlib import Path; import onnxruntime as o; print(Path(o.__file__).parent/'capi'/'onnxruntime.dll')"
Copy-Item -LiteralPath "$dll" -Destination .\native_bundle\runtime\ -Force
.\native_bundle\bin\lane1_service.exe --check-manifest .\native_bundle\gmx-plugin.toml
```

Bundle contains manifest, schemas, executable, model and runtime. Model SHA-256: c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d.

Installed version: `%APPDATA%\mix.godwin.desktop\plugins\lane1-director\0.1.0\`. The already completed installation used POST /api/v1/plugins with JSON source = absolute bundle path and GET /api/v1/tasks/<task_id> until completed. For a fresh test installation only (not an in-place upgrade), after manifest PASS and the helper setup in section 2:

```powershell
$bundle = (Resolve-Path .\native_bundle).Path
$t = Invoke-RestMethod -Method Post `
    -Uri "http://127.0.0.1:$port/api/v1/plugins" `
    -Headers $headers -ContentType "application/json" `
    -Body (@{source=$bundle} | ConvertTo-Json)
$t
```

Read the returned task ID and poll that task at the advertised interval until terminal. Then read status and repeat the read-only validation. Do not repeatedly install; follow the host's version/update policy for existing deployments. Local install trust was custom/unreviewed. No security scope bypass, broadcast, Git push or app binary modification.

## 9. Handover and limitations

Retain the existing Python V3 reference, all Rust source/Cargo.lock, SDK revision, native bundle, model, evidence ZIPs, and this guide. Do not include core-token, scoped credentials or unrelated private files. The system is a real SDK-managed Rust service, not an in-process DLL and not a UI-embedded toggle. Tested on one Windows CPU/browser source with pre-edited shots. The final 5-minute run passed; long unattended runs, automatic recovery, broad camera/scene configurations and general person-detection accuracy remain unverified. Use supervised tests until those production gates pass. Lane 2 requires separate owner approval.
