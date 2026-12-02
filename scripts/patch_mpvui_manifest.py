"""Make MPVUI resolvable by the Xcode 26 toolchain on GitHub's Intel runner.

MPVUI 0.11.0 declares `swift-tools-version: 6.3`, which Xcode 26.x rejects
(`incompatible tools version (6.3.0)`). Its source itself only needs ordinary
Swift concurrency/Observation features, so lowering the manifest tools version
and dropping the Swift-6-only `swiftLanguageModes` key is enough for the PoC.

Run on the CI runner after extracting the 0.11.0 source tarball.
"""

import sys
from pathlib import Path

manifest = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("vendor/MPVUI/Package.swift")
text = manifest.read_text(encoding="utf-8")

if "// swift-tools-version: 6.3" not in text:
    raise SystemExit("unexpected MPVUI manifest tools version")
# 6.0 is the minimum version that supports `.iOS(.v18)` / `.macOS(.v15)`
# while still being accepted by the Xcode 26.3 toolchain on the runner.
text = text.replace("// swift-tools-version: 6.3", "// swift-tools-version: 6.0", 1)
text = text.replace(",\n    swiftLanguageModes: [.v6]", "")
text = text.replace("]) + binaryTargets,\n)", "]) + binaryTargets\n)")

manifest.write_text(text, encoding="utf-8")
print("patched", manifest, "to swift-tools-version 6.0")
