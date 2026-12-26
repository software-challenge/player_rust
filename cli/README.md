# CLI (`socha-cli`)

Die CLI baut und paketiert Spieler für die Software-Challenge. Sie cross-kompiliert den Spieler für x86_64 Linux und legt ein Zip-Archiv mit dem Binary und einem `start.sh`-Startskript an, das direkt für das Contest-System hochgeladen werden kann.

## Installation

### Über crates.io

```sh
cargo install socha-cli
```

Damit wird die aktuellste veröffentlichte Version installiert. Eine bestimmte Version lässt sich mit `--version` festlegen:

```sh
cargo install socha-cli --version 1.0.0
```

### Aus dem Quellcode

Die CLI liegt im Unterordner `cli/` dieses Repositories. Sie lässt sich direkt aus dem Workspace ausführen:

```sh
cargo run --locked --package socha-cli -- <Argumente>
```

oder als Binary bauen:

```sh
cargo build --release --package socha-cli
# Binary: target/release/socha-cli
```

## Verwendung

```sh
socha-cli [OPTIONEN]
```

| **Option** | **Beschreibung** | **Standard** |
| :--- | :--- | :---: |
| **-i, --input** | Pfad zum Root-Verzeichnis des Spieler-Projekts | `.` |
| **-o, --output** | Verzeichnis (oder Pfad), in das das Zip-Archiv geschrieben wird | `.` |
| **-f, --features** | Features, die an `cargo build` weitergegeben werden (siehe [Cargo-Doku](https://doc.rust-lang.org/cargo/reference/features.html#command-line-feature-options)) | / |
| **-s, --strategy** | Build-Strategie erzwingen: `gnu-dynamic`, `gnu-static` oder `musl-static`. Überspringt die automatische Host-Erkennung. | automatisch |
| **--auto-install-target** | Installiert das fehlende Rust-Target und den Cross-Toolchain automatisch. Auf Linux ARM64 nutzt dies `apt-get` (ggf. mit `sudo`); auf Windows wird Zig heruntergeladen. | aus |

### Beispiele

```sh
# Spieler im aktuellen Verzeichnis bauen und das Zip nach ~/Downloads legen
socha-cli -o ~/Downloads

# Bestimmtes Projekt und eine bestimmte Strategie
socha-cli -i ~/my_player -s musl-static -o ~/Downloads

# Mit zusätzlichen Features
socha-cli -i ~/my_player -f "feature_a,feature_b"
```

### Ablauf

Die CLI führt folgende Schritte aus:

1. **Binärname bestimmen:** Aus dem `Cargo.toml` des Projekts — ein explizit definiertes `[[bin]]` mit `path = "src/main.rs"`, sonst der Paketname.
2. **Strategie bestimmen:** Ohne `-s` wird die Strategie aus dem Host abgeleitet (GNU → `gnu-dynamic`, musl → `musl-static`).
3. **Target und Cross-Toolchain prüfen:** Das Rust-Target wird bei Bedarf installiert (mit `--auto-install-target` auch der Cross-Linker; siehe [Unterstützte Systeme](#unterstuetzte-systeme)).
4. **Builden:** `cargo build --release --target x86_64-unknown-linux-gnu` (bzw. das passende musl-Target).
5. **Prüfen:** Bei `gnu-dynamic` wird geprüft, ob das Binary korrekt dynamisch gegen die x86_64-glibc-Loader-Bibliothek gelinkt ist. Ist das nicht der Fall, wird automatisch mit `gnu-static` erneut gebaut.
6. **Paketieren:** Es wird ein Zip-Archiv mit dem Binary und einem `start.sh`-Skript angelegt, das das Binary ausführbar macht und startet.

Das Ergebnis kann direkt als Client-Datei beim Contest-System eingereicht werden.

## Unterstützte Systeme

Die CLI baut aktuell x86_64-Linux-Clients.

- Linux x86_64 mit GNU/glibc
- Linux x86_64 mit musl (benötigt musl-Tooling, z. B. `musl-tools musl-dev`)
- Linux ARM64 mit GNU/glibc (`--auto-install-target` installiert die x86_64-Cross-Toolchain über `apt-get`; benötigt Root- oder `sudo`-Rechte)
- Windows x86_64 (`--auto-install-target` lädt Zig für den ersten GNU-Build herunter; benötigt Internetzugriff)
- Windows ARM64 (`--auto-install-target` lädt Zig für den ersten GNU-Build herunter; benötigt Internetzugriff)

Für ein manuelles Linux-ARM64-Setup müssen `x86_64-linux-gnu-gcc` und ein x86_64-glibc-Development-Sysroot mit Startup-Dateien wie `Scrt1.o` und `crti.o` vorhanden sein. Auf Debian/Ubuntu liefern das die Pakete `gcc-x86-64-linux-gnu` und `libc6-dev-amd64-cross`. Für eine an anderer Stelle installierte Toolchain genügt es, `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER` auf den Pfad des Compilers zu setzen.

Für statische Builds wird musl empfohlen, da `gnu-static` (`-C target-feature=+crt-static`) auf manchen Systemen Probleme bereiten kann:

- Debian / Ubuntu: `sudo apt install musl-tools musl-dev`
- Alpine: `sudo apk add musl-dev gcc`
- Fedora: `sudo dnf install musl-gcc musl-devel`
- Arch Linux: `sudo pacman -S musl`
