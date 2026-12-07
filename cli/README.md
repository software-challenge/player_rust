# CLI

## Supported systems

The CLI currently builds x86_64 Linux clients.

- Linux x86_64 with GNU/glibc
- Linux x86_64 with musl (requires musl tooling)
- Linux ARM64 with GNU/glibc (`--auto-install-target` installs the x86_64 cross-linker using `apt-get`, requiring root or `sudo`)