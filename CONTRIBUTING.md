# Entwicklerdokumentation

## Contributing

Wir arbeiten mit Feature-Branches.

Wenn etwas verändert oder ergänzt werden soll, wird ein neuer Branch angelegt, der sich an die Namenskonvention der [Commits](#commits) anlehnt.

Ein Feature-Branch sollte möglichst nur Änderungen enthalten, die sich aus dem Namen des Branches ableiten lassen. Für kleine Änderungen kann es sinnvoll sein, diese zusammen mit anderen Änderungen im selben Branch zu machen, damit nicht unnötig viel Aufwand entsteht.

In einem Feature-Branch muss die Versionsnummer in `Cargo.toml` nach den Regeln der [Versionierung](#versionierung) angepasst werden. Zusätzlich muss ein Eintrag für diese Version im `Changelog.md` erstellt werden.

Das sorgt dafür, dass manuelle Veröffentlichungen und Nightly-Releases sauber funktionieren.

Ein Draft-Pull-Request sollte zeitnah nach der Erstellung eines Feature-Branches geöffnet werden, weil nur dann die [CI](#ci) auf dem Branch ausgeführt wird.

### Commits

Commits sollten in folgendem Format geschrieben werden: `prefix: Kurze Beschreibung`.
Der Prefix wird vollständig kleingeschrieben. Die Beschreibung beginnt mit einem Großbuchstaben.

Wir verwenden folgende Prefixe. Wenn keiner passt, verwende den am besten passenden oder ergänze einen neuen Prefix im gleichen Format.

| **Prefix** | **Beschreibung** |
| :--- | :--- | 
| feat | Ergänzt eine neue Funktion oder Funktionalität. |
| fix | Behebt einen Fehler oder eine Warnung im Code. |
| refactor | Strukturiert oder verbessert den Code, ohne dessen Verhalten zu ändern. |
| perf | Verbessert die Performance des betroffenen Codes, ohne dessen Verhalten zu ändern. |
| test | Fügt Tests hinzu, ändert oder entfernt sie. |
| build | Ändert den Build-Prozess, Abhängigkeiten oder die CI-Konfiguration. |
| docs | Änderungen an der Readme, der Dokumentation oder ähnlichem. |
| chore | Umfasst sonstige Wartungsarbeiten und Änderungen, die keinem anderen Prefix zuzuordnen sind. |

*Dies muss nicht perfekt eingehalten werden. Sich daran zu orientieren, hilft aber, den Überblick zu behalten und Änderungen rückblickend einfacher nachzuvollziehen.*

### Programmierstil

#### Datenkapselung

Bei neuen Structs sollten Felder grundsätzlich privat bleiben und Zugriffe über eine passende öffentliche API erfolgen. So können wir Prüfungen und Regeln auch dann in den Methoden ergänzen, wenn sie heute noch nicht erforderlich sind. Die API-Nutzung in bestehenden Projekten muss dadurch voraussichtlich nicht stark verändert werden. Öffentliche Felder sollten eine bewusste Ausnahme bleiben, etwa bei einfachen Werttypen, bei denen direkter Zugriff Teil der gewünschten API ist.

Beispiele aus Blokus 2027:

- `Board` verbirgt sein Spielfeld und bietet Methoden zum Lesen und Ändern an.
- `GameState` und `Piece` haben private Felder, stellen aber auch Setter bereit, die Werte derzeit ungeprüft ändern. Die Methoden bieten einen zentralen Ansatzpunkt, falls solche Änderungen künftig geprüft werden müssen.
- `Coordinate` und `Move` haben öffentliche Felder und erlauben damit direkten Feldzugriff. Bei `Coordinate` ist das für einen einfachen Werttyp eine mögliche bewusste Ausnahme.

Der Rust-Compiler ist ziemlich gut darin, solche Fehler zu erkennen. Das sollte keinesfalls zu einer geringeren Effizienz führen und ermöglicht zugleich, Datenveränderungen bei Bedarf im Verlauf einer Saison zu kontrollieren, ohne die API ändern zu müssen.

## Ordnerstruktur

```
src/
├── lib.rs            # deklariert die Module, sonst nichts
├── client.rs         # das Client-Trait + die Spielschleife (spielunabhängig)
├── prelude.rs        # re-exportiert die öffentliche API für einfachen Import
├── error.rs          # ClientError: Fehlertyp des Clients mit Kontext (Backtrace mit RUST_BACKTRACE=1)
│
├── connection/       # alles rund um die Kommunikation mit dem Server
│   ├── mod.rs
│   ├── handler.rs    # ConnectionHandler (TCP, Verbinden, Lesen, Senden)
│   └── parser/       # die Protokoll-Parser (spielunabhängig)
│       ├── mod.rs
│       ├── message.rs         # das Enum Message
│       ├── parser_strategy.rs # das Trait ParserStrategy
│       ├── parse_error.rs     # verarbeitet Fehlermeldungen des Servers (ServerError)
│       ├── parse_joined.rs    # verarbeitet die Join-/Welcome-Nachricht
│       └── parse_result.rs    # verarbeitet die Spiel-Ergebnisnachricht
│
├── common/           # gemeinsam genutzte, spielunabhängige Bausteine
│   ├── mod.rs
│   ├── direction.rs  # z. B. Rotation / Richtung
│   ├── coordinate.rs # z. B. Coordinate
│   └── ...           # alles, das von den meisten (aber nicht allen) Spielen wiederverwendet wird
│
├── games/            # Spielimplementierungen; nur das aktivierte Spiel wird gebaut
│   ├── mod.rs
│   └── <spielname>/  # alles, das für dieses Spiel spezifisch ist (Beispiel Blokus 27)
│       ├── mod.rs
│       ├── parser.rs* # der konkrete ParserStrategy für dieses Spiel
│       ├── board.rs
│       ├── piece.rs
│       ├── color.rs
│       ├── team.rs
│       ├── move.rs
│       ├── gamestate.rs*
│       ├── gamerulelogic.rs*
│       └── constants.rs
│
└── util/             # entwicklerorientierte Werkzeuge, kein Teil des Spiels
    ├── mod.rs
    └── cmdl_args.rs  # Analyse der Befehlszeilenargumente
```
*muss in jedem Spiel vorhanden sein

Unter `games/` können mehrere Spielimplementierungen liegen. Für den Release wird jeweils nur das aktivierte Spiel verwendet.

## Ein neues Spiel implementieren

Für die Implementierung eines neuen Spiels werden die Dateien im jeweiligen Unterordner von `games` angelegt (siehe [Ordnerstruktur](#ordnerstruktur)).

Die Datei `parser.rs` enthält den Parser, der die Kommunikation mit dem Server in Spieldaten umwandelt. Weitere Informationen dazu stehen im Abschnitt [Parser](#parser).

Neue spielbezogene Typen und Funktionen, die Teil der öffentlichen API sein sollen, müssen außerdem in `prelude.rs` exportiert werden, damit sie über `socha::prelude::*` verfügbar sind.
Es sollte bei Anpassungen an dieser Datei überprüft werden, ob die Teilnehmer wie gewünscht Zugriff auf die API haben.

Für alle Anpassungen an ein neues Spiel sollten unbedingt passende Tests hinzugefügt werden.

### Parser

TBD

## Ordnerstruktur der CLI

Die CLI (`socha-cli` im Unterordner `cli/`) baut und paketiert Spieler. Sie ist ein eigenständiges Crate im selben Workspace und wird unabhängig von der Bibliothek versioniert.

```
cli/
├── Cargo.toml
└── src/
    ├── lib.rs            # deklariert die Module und re-exportiert die öffentliche API
    ├── main.rs           # Einstiegspunkt: Argumente parsen, Build-Ablauf steuern
    ├── cliargs.rs        # die Befehlszeilenargumente (clap)
    ├── error.rs          # der SochaError-Typ, den die gesamte CLI verwendet
    ├── strategy.rs       # Build-Strategien (gnu-dynamic/gnu-static/musl-static) + Host-Erkennung
    ├── build.rs          # cargo build, Binärdatei aufsuchen, Zip-Paket erzeugen
    ├── verify.rs         # prüft das dynamische Linking des gebauten Binaries
    └── linker/           # Vorbereitung des Cross-Linkers
        ├── mod.rs        # platformunabhängig: apply_cross_linker
        ├── linux.rs      # Linux: GNU-Cross-Compiler, Installation via apt-get
        └── windows.rs    # Windows: Zig-Download und Linker-Wrapper
```

Die plattformabhängigen Teile liegen in `linker/linux.rs` bzw. `linker/windows.rs` und werden per `#[cfg]` jeweils nur auf der passenden Plattform kompiliert (`windows.rs` zusätzlich im Testmodus). Tests liegen direkt neben dem jeweiligen Code, nicht in `lib.rs`.

## Beispiele ausführen

Da es sich bei diesem Projekt um eine Bibliothek handelt, lässt es sich nicht direkt ausführen.
Im Ordner `examples` befinden sich Beispielimplementierungen von Spielern. Sie können mit `cargo run --example example_name` ausgeführt werden.

## Testen

Allgemeine Informationen zum Testen in Rust finden sich in der [Cargo-Dokumentation](https://doc.rust-lang.org/cargo/commands/cargo-test.html).
Der CI-Workflow führt folgenden Testbefehl aus. Er testet alle Pakete im Workspace (`--workspace`) mit den Standard-Features; `--verbose` zeigt detailliertere Ausgaben an.

```sh
cargo test --workspace --verbose
```

## Was wird zum Entwickeln benötigt?

Zum entwickeln dieser Bibliothek wird nur Rust und Cargo (wird automatisch mit installiert) benötigt.
Es wird mindestens die Rust-Version <!-- rust-version -->1.88<!-- /rust-version --> benötigt, alle Versionen darüber, die zur <!-- edition -->2024<!-- /edition --> Edition gehören, sollten auch funktionieren.
Ob die Rust-Version ausreicht wird durch den [MSRV CI Job](#ci) bei jeder Pull Request und jeden Commit auf main überprüft.

## Versionierung

Das Versionsformat lautet:

`saison.breaking-changes.fixes-features-and-co`

Beispiel für `27.1.2`:
- `27`: Saison 2026/27
- `1`: Es wurde eine Änderung an der Schüler-API vorgenommen.
- `2`: Nach dieser Änderung wurden zwei Versionen mit normalen Änderungen veröffentlicht.

## Workflows

Die Versionen von Ubuntu und Java sind fest gesetzt, damit neue Versionen nicht unvorhergesehen bestehende Workflows beschädigen.
Das heißt aber auch: Es sollte regelmäßig geprüft werden, ob diese Versionen aktualisiert werden müssen.

### CI

Die CI ist in mehrere Workflows aufgeteilt. Der Einstiegspunkt ist `ci.yml`, der anhand der geänderten Dateien nur die betroffene Crate prüft.

**Auswahl der betroffenen Crate.** Der erste Job `select-packages` bestimmt anhand der geänderten Dateien, welche Crate betroffen ist:

| **Geänderte Dateien** | **Betroffene Crate** |
| :--- | :--- |
| `.github/`, `Cargo.toml` oder `Cargo.lock` | `socha` + `socha-cli` |
| nur Dateien unter `cli/` | `socha-cli` |
| alle anderen Dateien | `socha` |

Damit laufen für Library-Änderungen keine CLI-Jobs und umgekehrt — die CI bleibt schnell und die Jobs sind sauber in library-spezifische und cli-spezifische Teile getrennt.

#### CI-Shared (`ci-shared.yml`)

Dieser Workflow läuft für jedes betroffene Crate und führt aus:

- **Test**: `cargo test` mit den Standard-Features.
- **Code quality**: [Clippy](https://doc.rust-lang.org/clippy/), eine Code-Analyse für Rust — Warnungen werden wie Fehler behandelt. (Der Format-Check ist deaktiviert, bis die bestehende Formatierung bereinigt ist.)
- **Build**: Build des Crates (Debug) sowie ein Doku-Build mit `cargo doc` — auch hier werden Warnungen wie Fehler behandelt.

#### CI-Socha (`ci-socha.yml`)

Zusätzliche Checks, die nur für die Bibliothek relevant sind:

- **Test (Debug-Features)**: Test mit den Debug-Features.
- **MSRV**: Mit [MSRV](https://crates.io/crates/cargo-msrv) wird geprüft, ob die angegebene minimale Rust-Version korrekt ist. Wenn nicht, wird die tatsächlich erforderliche Mindestversion automatisch ermittelt. Diese ist dem fehlgeschlagenen Workflow zu entnehmen.
- **README**: Es wird geprüft, ob die in `README.md` und `CONTRIBUTING.md` angegebene minimale Rust-Version, die Rust-Edition und die Beispielcodes zu den Angaben in `Cargo.toml` und den Beispielen passen.
- **Example Integration Test**: Siehe unten.

#### CI-CLI (`ci-cli.yml`)

Zusätzliche Checks, die nur für die CLI relevant sind. Die Build-Jobs bauen den Beispielspieler aus `.github/fixtures/cli-client` mit der CLI und laden das Ergebnis als Artifact hoch.

- **Build (Matrix)**: Der Beispielspieler wird mit der CLI (`--strategy gnu-dynamic`, `--auto-install-target`) auf vier Plattformen gebaut: Linux x86_64, Linux ARM64, Windows x86_64 und Windows ARM64. Der Zig-Download (Windows) und die Cross-Toolchain-Pakete (Linux ARM64) werden gecacht, damit die Runs nicht jedes Mal neu herunterladen müssen.
- **Build (musl)**: Der Beispielspieler wird innerhalb einer Alpine-Container-Umgebung gebaut. Damit wird geprüft, dass die CLI auf einem musl-Host funktioniert und einen musl-Client erzeugt.
- **Build (alternativer glibc-Loader)**: Der Beispielspieler wird bewusst mit einem nicht-standardmäßigen dynamischen Loader-Pfad gebaut, um den Fallback auf `gnu-static` auszulösen und zu überprüfen, dass dieser funktioniert.
- **Test**: Alle erfolgreich gebauten Clients werden nacheinander gegen den Java-Testserver gespielt. Die Backend-Assets (Server und Random Player) werden wie beim [Example Integration Test](#example-integration-test) heruntergeladen und gecacht. Test- und Server-Logs werden als Workflow-Artefakt hochgeladen, auch wenn ein Test fehlschlägt.
  - Sind die Backend-Assets nicht verfügbar, wird der Test mit einer Warnung übersprungen — die CI schlägt dann nicht fehl.

#### Release-Metadaten

Bei Pull Requests auf `main` prüft die CI die Version und den Changelog-Eintrag der Crate, deren Quellcode oder Paketmanifest geändert wurde:

| **Änderungen** | **Version und Changelog aktualisieren** |
| :--- | :--- |
| `src/`, `examples/`, `benches/` oder paketbezogene Abschnitte in `Cargo.toml` | Bibliothek: `Cargo.toml` und `CHANGELOG.md` |
| Dateien unter `cli/` (außer alleinige Änderungen an `cli/README.md` oder `cli/CHANGELOG.md`) | CLI: `cli/Cargo.toml` und `cli/CHANGELOG.md` |

Änderungen nur im `[workspace]`-Abschnitt der root `Cargo.toml`, in `Cargo.lock`, in Dokumentation, Changelogs oder Workflows lösen keine Release-Metadatenprüfung aus. Änderungen an `Cargo.toml` oder `Cargo.lock` führen weiterhin CI für beide Crates aus; die Lockfile-Änderung allein erzwingt aber keinen Release.

Bibliothek und CLI werden unabhängig versioniert und veröffentlicht. Der manuelle Release-Workflow verlangt die Auswahl der zu veröffentlichenden Crate; Bibliotheks-Releases verwenden `v<version>`-Tags, CLI-Releases `cli-v<version>`-Tags. Dry Runs können von jedem Branch gestartet werden und prüfen das Paket, veröffentlichen aber nichts; tatsächliche Releases müssen von `main` gestartet werden.

#### Example Integration Test

Dieser Job lässt alle in Cargo definierten Examples nacheinander gegen den [Java-Server und den Java Random Player](https://github.com/software-challenge/backend/releases) spielen. Der Server wird einmal gestartet; für jedes Example wird ein Random Player gestartet und das Example mit `cargo run --locked --all-features` ausgeführt.

Der Backend-Assets-Job stellt zunächst den zuletzt gespeicherten Backend-Assets-Cache wieder her und prüft über die GitHub API, ob dessen Release-ID mit der ID des neuesten Backend-Releases übereinstimmt. Ist das der Fall, werden die Assets aus dem Cache verwendet. Andernfalls lädt der Job das Server-ZIP und die Random-Player-JAR herunter, prüft sie und speichert sie im Cache. Schlagen API-Abfrage, Download oder Prüfung fehl, verwendet der Job vorhandene gültige Cache-Assets und gibt eine Warnung aus. Verfügbare Assets werden als Artifact an den Integrationstest-Job übergeben.

Sind keine gültigen Cache-Assets verfügbar, führt ein 4xx-HTTP-Status bei der API-Abfrage oder beim Download zum Fehlschlag des Backend-Assets-Jobs. Bei anderen HTTP-Fehlern oder fehlenden beziehungsweise unvollständigen Assets wird der Job mit einer Warnung abgeschlossen und der Integration-Test übersprungen.

Der Integration-Test hat ein Zeitlimit von fünf Minuten. Test- und Server-Logs werden am Ende als Workflow-Artefakt hochgeladen, auch wenn ein Test fehlschlägt.

### Veröffentlichen

Eine neue Version wird über den Workflow "Release" in GitHub Actions veröffentlicht.
Dabei läuft die CI durch. Außerdem wird geprüft, ob die Versionsnummer in `Cargo.toml` aktualisiert wurde und ob ein passender Eintrag im Changelog vorhanden ist.

### Nightly-Veröffentlichung

> [!WARNING]
>
> Aktuell deaktiviert, weil es keinen Sinn dadrinn gibt und zu viele Probleme macht.

Wenn es Änderungen auf `main` gibt, die noch nicht in einer vollständigen Release-Version oder einer Nightly-Version enthalten sind, wird automatisch um 4 Uhr eine Nightly-Version veröffentlicht.