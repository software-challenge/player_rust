import argparse
import os
import re
import subprocess
import urllib.error
import urllib.request
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGES = {
    "library": {
        "cargo_path": ROOT / "Cargo.toml",
        "crate_name": "socha",
        "tag_prefix": "v",
        "changelog_path": ROOT / "CHANGELOG.md",
    },
    "cli": {
        "cargo_path": ROOT / "cli" / "Cargo.toml",
        "crate_name": "socha-cli",
        "tag_prefix": "cli-v",
        "changelog_path": ROOT / "cli" / "CHANGELOG.md",
    },
}
# The CLI was already published before package-specific GitHub release tags existed.
INITIAL_RELEASES = {"cli": "1.0.0"}


def parse_package_version(package: str) -> str:
    text = PACKAGES[package]["cargo_path"].read_text(encoding="utf-8")
    match = re.search(r"(?ms)^\[package\]\s*\n(.*?)^(?=\[|\Z)", text)
    if match is None:
        raise SystemExit("Could not find the [package] block in Cargo.toml.")

    version_match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', match.group(1))
    if version_match is None:
        raise SystemExit("Could not find the package version in Cargo.toml.")
    return version_match.group(1)


def latest_full_release(package: str) -> str | None:
    tag_prefix = PACKAGES[package]["tag_prefix"]
    tag_output = subprocess.run(
        ["git", "tag", "--list", f"{tag_prefix}*", "--sort=-version:refname"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    for tag in tag_output.splitlines():
        match = re.fullmatch(rf"{re.escape(tag_prefix)}([0-9]+\.[0-9]+\.[0-9]+)", tag)
        if match:
            return match.group(1)
    return INITIAL_RELEASES.get(package)


def parse_semver(version: str) -> tuple[int, int, int]:
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit(f"Unexpected full release version: {version}")
    return tuple(map(int, version.split(".")))


def get_changelog_notes(package: str, version: str) -> str:
    changelog_path = PACKAGES[package]["changelog_path"]
    changelog = changelog_path.read_text(encoding="utf-8")
    sections = list(re.finditer(r"(?m)^## \[([^\]]+)\]\s*$", changelog))
    matches = [section for section in sections if section.group(1) == version]
    if len(matches) != 1:
        raise SystemExit(
            f"Expected exactly one {changelog_path.relative_to(ROOT)} section for version {version}; "
            f"found {len(matches)}."
        )

    section = matches[0]
    next_section = next((item for item in sections if item.start() > section.start()), None)
    notes = changelog[section.end():next_section.start() if next_section else None].strip()
    entries = [line for line in notes.splitlines() if line.strip() and not line.lstrip().startswith("#")]
    if not entries:
        raise SystemExit(f"{changelog_path.relative_to(ROOT)} section for version {version} has no release notes.")
    return notes


def write_release_notes(package: str, section_version: str, crate_version: str) -> None:
    crate_name = PACKAGES[package]["crate_name"]
    notes = get_changelog_notes(package, section_version)
    release_notes = f"[Crate](https://crates.io/crates/{crate_name}/{crate_version})\n\n{notes}\n"
    (ROOT / "release-notes.md").write_text(release_notes, encoding="utf-8")


def check_crate_unused(package: str, version: str, kind: str) -> None:
    crate_name = PACKAGES[package]["crate_name"]
    crate_url = f"https://crates.io/api/v1/crates/{crate_name}/{version}"
    request = urllib.request.Request(crate_url, headers={"User-Agent": f"player_rust-{kind}"})
    try:
        urllib.request.urlopen(request, timeout=20)
    except urllib.error.HTTPError as error:
        if error.code != 404:
            raise SystemExit(f"Could not check crates.io (HTTP {error.code}).")
    except Exception as error:
        raise SystemExit(f"Could not check crates.io: {error}")
    else:
        raise SystemExit(f"{crate_name} {version} is already published on crates.io.")


def check_github_tag_unused(tag: str) -> None:
    repository = os.environ["GITHUB_REPOSITORY"]
    token = os.environ["GH_TOKEN"]
    tag_url = f"https://api.github.com/repos/{repository}/git/ref/tags/{tag}"
    request = urllib.request.Request(
        tag_url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    try:
        urllib.request.urlopen(request, timeout=20)
    except urllib.error.HTTPError as error:
        if error.code != 404:
            raise SystemExit(f"Could not check GitHub tag (HTTP {error.code}).")
    except Exception as error:
        raise SystemExit(f"Could not check GitHub tag: {error}")
    else:
        raise SystemExit(f"GitHub tag {tag} already exists.")


def require_bumped(package: str, version: str, latest: str | None) -> None:
    if latest is not None and parse_semver(version) <= parse_semver(latest):
        manifest = PACKAGES[package]["cargo_path"].relative_to(ROOT)
        raise SystemExit(f"{manifest} version {version} is not newer than the newest full release {latest}.")


def require_changelog_changed(package: str) -> None:
    changelog_path = PACKAGES[package]["changelog_path"]
    changelog_name = changelog_path.relative_to(ROOT).as_posix()
    base_name = os.environ.get("GITHUB_BASE_REF", "main")
    candidates = (
        f"refs/remotes/origin/{base_name}",
        f"origin/{base_name}",
        base_name,
    )

    base = next(
        (
            candidate
            for candidate in candidates
            if subprocess.run(
                ["git", "rev-parse", "--verify", "--quiet", candidate],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            ).returncode == 0
        ),
        None,
    )
    if base is None:
        raise SystemExit(f"Could not find the pull request base branch {base_name!r}.")

    result = subprocess.run(
        ["git", "diff", "--quiet", base, "HEAD", "--", changelog_name],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    if result.returncode == 0:
        raise SystemExit(f"{changelog_name} has no changes compared to {base_name}.")
    if result.returncode != 1:
        raise SystemExit(
            result.stderr.strip() or f"Could not compare {changelog_name} with the pull request base branch."
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=("pull-request", "release", "nightly"))
    parser.add_argument("--package", choices=tuple(PACKAGES), default="library")
    parser.add_argument("--nightly-date")
    parser.add_argument("--check-unused", action="store_true")
    args = parser.parse_args()

    subprocess.run(["git", "fetch", "--tags", "--force"], check=True)
    package = args.package
    version = parse_package_version(package)
    latest = latest_full_release(package)

    if args.mode == "nightly":
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
            raise SystemExit(f"Unexpected package version format: {version}")
        base = parse_semver(version)
        if latest is not None and base <= parse_semver(latest):
            raise SystemExit(
                f"Cargo.toml version {version} is not newer than the newest full release {latest}. "
                "Nightly publication is not allowed until the version is bumped."
            )
        if not args.nightly_date or not re.fullmatch(r"[0-9]{8}", args.nightly_date):
            raise SystemExit("A valid --nightly-date is required in nightly mode.")
        nightly_version = f"{version}-nightly.{args.nightly_date}"
        write_release_notes(package, version, nightly_version)
        print(nightly_version)
        if args.check_unused:
            check_crate_unused(package, nightly_version, "nightly")
            nightly_tag = (
                f"nightly-{args.nightly_date}"
                if package == "library"
                else f"{PACKAGES[package]['tag_prefix']}nightly-{args.nightly_date}"
            )
            check_github_tag_unused(nightly_tag)
        return 0

    parse_semver(version)
    require_bumped(package, version, latest)

    if args.mode == "release":
        write_release_notes(package, version, version)
        print(version)
        if args.check_unused:
            check_crate_unused(package, version, "release")
            check_github_tag_unused(f"{PACKAGES[package]['tag_prefix']}{version}")
    else:
        require_changelog_changed(package)
        changelog = PACKAGES[package]["changelog_path"].relative_to(ROOT)
        manifest = PACKAGES[package]["cargo_path"].relative_to(ROOT)
        print(
            f"Version in {manifest} and {changelog} checks passed for {version}; "
            f"previous full release was {latest or 'none'}."
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
