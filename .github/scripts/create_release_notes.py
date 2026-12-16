import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGES = {
    "library": {"crate_name": "socha", "changelog_path": ROOT / "CHANGELOG.md"},
    "cli": {"crate_name": "socha-cli", "changelog_path": ROOT / "cli" / "CHANGELOG.md"},
}


def main() -> int:
    if len(sys.argv) not in (3, 4) or sys.argv[1] not in PACKAGES:
        print(
            "Usage: create_release_notes.py PACKAGE CHANGELOG_VERSION [CRATE_VERSION]",
            file=sys.stderr,
        )
        return 2

    package = sys.argv[1]
    crate_name = PACKAGES[package]["crate_name"]
    changelog_path = PACKAGES[package]["changelog_path"]
    changelog_version = sys.argv[2]
    crate_version = sys.argv[3] if len(sys.argv) == 4 else changelog_version
    changelog = changelog_path.read_text(encoding="utf-8")
    sections = list(re.finditer(r"(?m)^## \[([^\]]+)\]\s*$", changelog))
    matches = [section for section in sections if section.group(1) == changelog_version]
    if len(matches) != 1:
        print(
            f"Expected exactly one {changelog_path.relative_to(ROOT)} section for version {changelog_version}.",
            file=sys.stderr,
        )
        return 1

    section = matches[0]
    next_section = next((item for item in sections if item.start() > section.start()), None)
    notes = changelog[section.end():next_section.start() if next_section else None].strip()
    entries = [
        line for line in notes.splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    if not entries:
        print(
            f"{changelog_path.relative_to(ROOT)} section for version {changelog_version} has no release notes.",
            file=sys.stderr,
        )
        return 1

    release_notes = f"[Crate](https://crates.io/crates/{crate_name}/{crate_version})\n\n{notes}\n"
    (ROOT / "release-notes.md").write_text(release_notes, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
