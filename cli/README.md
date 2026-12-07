# CLI

## Supported systems

The CLI currently builds x86_64 Linux clients.

- Linux x86_64 with GNU/glibc
- Linux x86_64 with musl (requires musl tooling)
- Linux ARM64 with GNU/glibc (`--auto-install-target` installs the x86_64 cross-toolchain using `apt-get`, requiring root or `sudo`)
- Windows x86_64 (`--auto-install-target` downloads Zig for the first GNU build; requires internet access)
- Windows ARM64 (`--auto-install-target` downloads Zig for the first GNU build; requires internet access)

For a manual Linux ARM64 setup, provide `x86_64-linux-gnu-gcc` and an x86_64 glibc development sysroot containing startup files such as `Scrt1.o` and `crti.o`. On Debian/Ubuntu these are provided by `gcc-x86-64-linux-gnu` and `libc6-dev-amd64-cross`. For a toolchain installed elsewhere, set `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER` to the compiler's path.