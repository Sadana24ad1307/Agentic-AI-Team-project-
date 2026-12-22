# Lane 1 native service candidate

Native SDK service sidecar for the Windows GodwinMix 0.3.37 core (API 1).
Uses the SDK's service lifecycle, not a source pretending to be an automation
plugin. Reuses the validated CPU detector and geometry from Stage 1 and the
Stage 2 live controller. No changes to existing GodwinMix repository source
files, no GStreamer feature, no app rebuild. Only the standalone Lane 1 crate
and native bundle are changed. The previously tested CLI remains intact.

From the existing lane1_rust_stage1 folder:
```powershell
cargo test --features native-service --bin lane1_service -j 2
if ($LASTEXITCODE -eq 0) { cargo build --features native-service --bin lane1_service -j 2 }
```
Then use the preparation commands in the chat. The plugin executable, model
and local CPU ONNX Runtime DLL are assembled into native_bundle locally.

The plugin uses the core-issued GMX_TOKEN and GMX_RPC; no desktop admin token
fallback. The manifest requests only read and operate. An installed plugin
is idle until an operator calls its start tool. The first test should use
enable=false. An explicit enable=true authorizes verified writes only to the
three existing isolated Lane 1 AI scenes. Duration 30–600 seconds. A stop
request prevents new POST calls; an in-flight call can finish. SDK shutdown
also requests stop. A core permission/API mismatch stops control; do not
bypass scopes or disable signature verification. No broadcast or stream
output controls. Model SHA-256 verified by detector.

Tool names: lane1-director/start, lane1-director/status, lane1-director/stop.
Optional start inputs: seconds, roi [x1,y1,x2,y2], fixed_roi.
Evidence: %LOCALAPPDATA%\GodwinMix-Lane1\runs\native_<epoch>\events.jsonl.
Manifest private license marker; no public distribution license selected.

Limitations: source/API restricted to youtube-com and GodwinMix 0.3.37.
Native compilation and actual host installation/loading not yet tested in
the authoring environment. Host token permissions and MJPEG access must be
verified with the read-only run before enabling writes. Close and recovery
require live validation. Existing other project scenes remain untouched
except Programme selection when the operator explicitly enables automation.
