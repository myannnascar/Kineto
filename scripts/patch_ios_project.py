"""Patch Tauri's generated XcodeGen spec with the official MPVUI SwiftPM package.

Run on the macOS CI runner right after `tauri ios init`, before `xcodegen
generate`. Editing the generated spec (instead of shipping a Handlebars
template) keeps Tauri's own template whitespace handling out of the picture —
its `{{~ ... }}` trimming joins adjacent YAML mapping lines when optional
dependency lists are empty.

MPVUI 0.11.0 declares `swift-tools-version: 6.3`, which the Xcode 27 toolchain
on the arm64 `xcode-27` runner supports natively. No vendored source copy or
manifest downgrade is needed.
"""

import sys
from pathlib import Path

SPEC = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("src-tauri/gen/apple/project.yml")
MPVUI_PACKAGE = """packages:
  MPVUI:
    url: https://github.com/LePips/MPVUI
    exactVersion: 0.11.0

"""
PACKAGE_DEPENDENCY = """      - package: MPVUI
        product: MPVUI
"""


def replace_once(text: str, old: str, new: str) -> str:
    if text.count(old) != 1:
        raise SystemExit(f"expected exactly one occurrence of {old!r}, got {text.count(old)}")
    return text.replace(old, new, 1)


def main() -> None:
    spec = SPEC.read_text(encoding="utf-8")

    # tauri.conf.json already raises minimumSystemVersion to 18.0; older
    # scaffold versions still emit 15.0, so normalize either case.
    if "    iOS: 15.0\n" in spec:
        spec = replace_once(spec, "    iOS: 15.0\n", "    iOS: 18.0\n")
    elif "    iOS: 18.0\n" not in spec:
        raise SystemExit("unexpected iOS deployment target in generated spec")
    spec = replace_once(spec, "configs:\n", MPVUI_PACKAGE + "configs:\n")
    spec = replace_once(
        spec, "      - sdk: WebKit.framework\n",
        "      - sdk: WebKit.framework\n" + PACKAGE_DEPENDENCY,
    )

    SPEC.write_text(spec, encoding="utf-8")
    print("patched", SPEC, "with MPVUI 0.11.0 (iOS 18.0)")


if __name__ == "__main__":
    main()
