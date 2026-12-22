# Lane 1 Rust checkpoint 1 — ONNX inference and geometry

A standalone Rust **development checkpoint**, not a native GodwinMix plugin and not a live controller. The source is ported from the operator's verified Python detector, tracker and V3 planner. The original model stays in the parent GodwinMix folder; it is SHA-256 checked. No calls to GodwinMix are made at this checkpoint.

## Windows validation

Extract the folder into `C:\Users\sandj\GodwinMix` alongside the existing Python scripts and ONNX model. In normal PowerShell (not Git Bash):

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
cd "$HOME\GodwinMix\lane1_rust_stage1"
cargo test -j 2
if ($LASTEXITCODE -eq 0) { cargo build -j 2 }
if ($LASTEXITCODE -eq 0) { python .\verify.py }
```

Only run one build at a time. The initial Cargo build needs dependency downloads. `verify.py` obtains the local Python ONNX Runtime DLL automatically, compares the native Rust detector against the existing Python detector on the three provided saved real Programme images, and reports results to `stage1_result.json`. It does not use Python for Rust model inference; Python is solely the comparison harness. The unit tests exercise preprocessing, grid decoding, geometric stage filtering, track continuity and crop planner safety. The per-image preview is **not** evidence of live tracking or automatic switching.

Expected: five unit tests pass, native inference prints 3 image reports, and `TASK 13 INFERENCE COMPARISON: PASS` if the criteria are satisfied. Detection agreement requires identical stage counts and all stage boxes matched with at least 0.70 IoU; raw detector match ratio at least 0.75. Different resize/decoder rounding may change marginal detections. A REVIEW result is not a pass and must be investigated. Performance timings are offline inference only.

The Cargo project is isolated from the GodwinMix workspace using an empty `[workspace]`. It uses the repository's identified `ort` 2.0.0-rc.13 with dynamic loading and does not download a second ONNX runtime or invoke a full GodwinMix compilation. Source was authored against publicly documented APIs; Windows Rust compilation and real inference have not been run in the authoring environment. Do not claim runtime success until the local check passes.

Next: extend the same detector and geometry modules with live MJPEG and API integration after acceptance; inspect the actual SDK plugin template before claiming native plugin support. Do not run alongside the Python Auto Director.
