# K Studios VQ3.6 Ground Fix

Root cause: radial lines were intentional PlatformJoint geometry —
12 full-length 4.3u raised strips crossing at centre, thin (0.035)
enough to alias near-black, casting own shadow lines, stone-block
pattern stretched over 0..1 UV, albedo 0.34 vs platform 0.52
(~half brightness in linear space). Side dark patches: editor
terrain slope (d>6) poking through castle ground disc.

Fix: flush segmented inlay joints between paving rings (6mm proud,
no z-fight/shadow line), plain matte stone close to platform albedo,
flattened paving rings, terrain rise moved to d>9.
Arena geometry preserved. No arbitrary brightness hiding.

Tests: 165 pass. Gate PASS. Wide clip 0.00%, luma 0.292.
Before/after: output/benchmark_vq36_before_after.png

Honest limits: joints still visible as paving lines (intentional),
stylized CPU prototype, not photorealistic.
