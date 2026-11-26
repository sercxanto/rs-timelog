# Etappe 1 „Fundament“ – Arbeitsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Ziel:** Am Ende gibt es eine installierbare Testversion von rs-timelog für alle drei Systeme. Sie liest die gtimelog-Datei, zeigt Tage mit Summen, hängt Einträge sicher an, öffnet die Datei im Editor und liest sie bei Änderungen neu ein. Dazu kommen ein Abgleich-Programm für die Summen sowie eine CI mit Kompatibilitätstest gegen gtimelog und allen Paketen.

**Architektur:**
- Die Fachlogik liegt in `timelog-core`. Das Crate ist rein, ohne Ein- und Ausgabe, und bekommt die Zeit hineingereicht.
- Ein dünnes Crate `timelog-file` liest die Datei und hängt sicher an. CLI und App nutzen es gemeinsam, deshalb gibt es diese Logik nur einmal.
- Die Tauri-App (`app/src-tauri`) baut aus den Daten des Cores fertige Ansichtsobjekte. Die React-Oberfläche (`app/src`) stellt sie nur dar.

**Tech-Stack:**
- Rust (Edition 2024, stable), chrono, serde, toml, clap, notify-debouncer-mini, ts-rs
- Tauri 2 mit den Plugins `opener` und `dialog`
- React + TypeScript + Vite, Vitest + Testing Library, ESLint + Prettier
- GitHub Actions

**Spec:** [docs/superpowers/specs/2026-11-26-rs-timelog-design.md](../specs/2026-11-26-rs-timelog-design.md) zusammen mit [rs-timelog-briefing.md](../../../rs-timelog-briefing.md), Abschnitt „Fakten zu gtimelog“. Beide sind Pflichtlektüre für jede Aufgabe.

## Global Constraints

- **Clean Room:** Kein Code und keine Testdaten aus gtimelog (GPL-2) übernehmen. Alle Fixtures in diesem Plan sind selbst geschrieben. gtimelog darf nur im Kompatibilitätstest zur Laufzeit als Prüfinstanz geladen werden.
- **Die Logdatei wird nur durch Anhängen am Ende verändert.** Es gibt kein Umschreiben, Kürzen oder Neuschreiben, auch nicht beim Reparieren.
- **Keine neue Syntax** im Dateiformat.
- **Zeitstempel** haben die Form `YYYY-MM-DD HH:MM`, ohne Sekunden und ohne Zeitzone. Für „jetzt“ wird die lokale Zeit genommen, die Sekunden werden **abgeschnitten**.
- **Standardwerte:** virtuelle Mitternacht 02:00, die Woche beginnt am Montag, Tagesziel 8 h, Anwesenheit 9 h.
- **Namen:**
  - Crates `timelog-core`, `timelog-file` und `timelog-cli` (Binary `rs-timelog-cli`)
  - App-Crate `rs-timelog`, `productName` `rs-timelog`
  - Bundle-ID `io.github.sercxanto.rs-timelog`
  - Lizenz Apache-2.0
- **Version:** Die einzige Quelle ist `[workspace.package] version` in der Wurzel-`Cargo.toml`, Startwert `0.1.0`. `tauri.conf.json` enthält **kein** `version` und übernimmt sie damit aus Cargo.
- **Oberfläche:** Sie rechnet nichts, auch keine Datumsarithmetik. Formatieren von Minuten als `H:MM` ist erlaubt. In Etappe 1 sind die Texte englisch, ohne i18n-Bibliothek (die kommt in Etappe 4).
- **Lint:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm run lint`, `npm run format:check`, `npm run typecheck` müssen sauber durchlaufen.
- **Commits:**
  - Nachrichten auf Englisch im Conventional-Commits-Stil.
  - Jede Nachricht endet mit der Zeile `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
  - **Kein Push** und kein Anlegen des GitHub-Repositorys ohne ausdrückliche Freigabe des Auftraggebers.
- **DevContainer:**
  - Build-Ausgaben landen in `$CARGO_TARGET_DIR` (`/var/cache/cargo-target`), nicht in `./target`.
  - macOS lässt sich hier nicht bauen. Windows geht nur als Cross-Check mit `cargo xwin`.
- **Doku:** README, CONTRIBUTING, AGENTS und CLAUDE werden auf Englisch geschrieben, weil das Repository öffentlich ist. *(Planentscheidung)*

## Review Focus

1. **Die Datei ändert sich zwischen Anzeige und Eintragen**, etwa weil gtimelog einen Eintrag ergänzt oder jemand im Editor speichert. Leerzeile und Zeilenumbruch müssen sich dann nach dem **frischen** Inhalt richten. Test: Aufgabe 4, `append_uses_fresh_file_content`.
2. **Text mit Zeilenumbruch**, zum Beispiel mehrzeilig eingefügt. Er darf keine zweite Zeile in die Datei schmuggeln: Die App weist ihn ab, und die Datei bleibt unverändert. Tests: Aufgabe 3, `rejects_line_breaks`, und Aufgabe 4, `line_break_leaves_file_untouched`.
3. **Die Logdatei liegt in einem Ordner, den es nicht mehr gibt**, zum Beispiel verschoben oder ein abgezogenes Laufwerk. Dann gibt es eine Fehlermeldung, der Ordner wird nicht angelegt, und der Text bleibt im Eingabefeld. Tests: Aufgabe 4, `append_into_missing_directory_fails`, und Aufgabe 9, `keeps_text_when_submit_fails`.
4. **Eine Einstellungsdatei mit Tippfehler**, von Hand bearbeitet. Sie wird nie überschrieben, es gelten die Standardwerte mit einem sichtbaren Hinweis, und es gibt keinen Dialog für den ersten Start. Tests: Aufgabe 9, `invalid_settings_file_is_reported_and_kept`, und Aufgabe 10, `invalid_settings_is_not_first_start`.
5. **Enter bei leerem Feld oder nur Leerzeichen** schreibt nichts. Tests: Aufgabe 3, `rejects_empty_text`, und Aufgabe 9, `ignores_blank_submit`.

---

## Dateistruktur

```
Cargo.toml                         Workspace (members: crates/*, app/src-tauri)
.gitignore  LICENSE  README.md  CONTRIBUTING.md  AGENTS.md  CLAUDE.md
.cargo/config.toml                 TS_RS_EXPORT_DIR → app/src/bindings
crates/timelog-core/src/
  lib.rs           Re-Exporte
  time.rs          Zeitstempel, virtuelle Mitternacht, Fenster Tag/Woche/Monat, HH:MM
  entry.rs         Titel/Tags trennen, Art des Eintrags
  parse.rs         Datei-Bytes → Einträge + Diagnosen + Dateieigenschaften
  timeline.rs      Dauern und Summen in einem Fenster
  append.rs        Text der neuen Zeile(n) berechnen
  paths.rs         gtimelog-Ordner und bekannte Orte
  settings.rs      Einstellungen (TOML)
  gtimelog_import.rs  gtimelogrc und GSettings-Werte auswerten
crates/timelog-file/src/lib.rs     read_log, append_entry, create_log_file
crates/timelog-cli/src/main.rs     totals, append
crates/timelog-cli/tests/cli.rs
tests/compat/                      Kompatibilitätstest gegen gtimelog (Python)
  fetch_gtimelog.py  compare.py  run.sh  fixtures/*.txt
app/                               Vite + React (package.json, index.html, vite.config.ts, eslint, prettier)
  src/main.tsx  App.tsx  api.ts  format.ts  styles.css
  src/bindings/                    von ts-rs erzeugt, eingecheckt
  src/components/  MainWindow.tsx  EntryList.tsx  EntryInput.tsx  DiagnosticsBanner.tsx  FirstStart.tsx
  src-tauri/  Cargo.toml  tauri.conf.json  capabilities/default.json  icons/
  src-tauri/src/  main.rs  lib.rs  state.rs  settings_store.rs  view.rs  dto.rs
                  commands.rs  first_start.rs  gtimelog_env.rs  watch.rs
.github/workflows/ci.yml  .github/dependabot.yml
```

---

### Aufgabe 1: Workspace und Zeitrechnung

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `LICENSE`, `crates/timelog-core/Cargo.toml`, `crates/timelog-core/src/lib.rs`, `crates/timelog-core/src/time.rs`
- Test: Unit-Tests in `time.rs`

**Interfaces:**
- Produces (in `timelog_core::time`, re-exportiert aus `lib.rs`):
  - `parse_timestamp(s: &str) -> Option<NaiveDateTime>`
  - `format_timestamp(ts: NaiveDateTime) -> String` (Form `YYYY-MM-DD HH:MM`)
  - `parse_hhmm(s: &str) -> Option<NaiveTime>`, `format_hhmm(t: NaiveTime) -> String`
  - `virtual_day(ts: NaiveDateTime, vm: NaiveTime) -> NaiveDate`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Window { pub start: NaiveDateTime, pub end: NaiveDateTime }`, halboffen `[start, end)`, mit `Window::day(date, vm)`, `Window::week(date, vm)`, `Window::month(date, vm)` und `contains(&self, ts) -> bool`
  - `pub const DEFAULT_VIRTUAL_MIDNIGHT: NaiveTime` (02:00)

- [ ] **Schritt 1: Workspace anlegen**
  - In der Wurzel-`Cargo.toml` stehen `resolver = "3"`, `members = ["crates/*", "app/src-tauri"]` und `[workspace.package] version = "0.1.0", edition = "2024", license = "Apache-2.0", repository = "https://github.com/sercxanto/rs-timelog"`.
  - Weil `app/src-tauri` erst in Aufgabe 9 entsteht, steht dort vorerst nur `members = ["crates/*"]`.
  - Gemeinsame Abhängigkeiten kommen unter `[workspace.dependencies]`, zum Beispiel `chrono` ohne Default-Features, mit `std`.
  - `.gitignore`: `target/`, `app/node_modules/`, `app/dist/`, `tests/compat/.cache/`.
  - `LICENSE`: Apache-2.0-Text von `https://www.apache.org/licenses/LICENSE-2.0.txt`.

- [ ] **Schritt 2: Failing Tests schreiben** (Hilfsfunktionen `dt(y,m,d,h,min)`, `d(y,m,d)`, `hm(h,m)`)

```rust
#[test] fn parses_valid_timestamp() {
    assert_eq!(parse_timestamp("2026-11-26 08:30"), Some(dt(2026,11,26,8,30)));
}
#[test] fn rejects_wrong_shape() {
    for s in ["2026-11-26 8:30", "2026-11-26 08:30:00", "2026/11/26 08:30", "2026-11-26T08:30", ""] {
        assert_eq!(parse_timestamp(s), None, "{s:?}");
    }
}
#[test] fn rejects_out_of_range() {
    for s in ["2026-13-01 08:00", "2026-02-30 08:00", "2026-11-26 24:00", "2026-11-26 08:60"] {
        assert_eq!(parse_timestamp(s), None, "{s:?}");
    }
}
#[test] fn accepts_python_int_quirks_in_fields() {
    // gtimelog wandelt jedes Feld mit Pythons int(): Leerraum und ein Vorzeichen sind erlaubt.
    assert_eq!(parse_timestamp("2026- 1-05 09:05"), Some(dt(2026,1,5,9,5)));
    assert_eq!(parse_timestamp("2026-+1-05 09:05"), Some(dt(2026,1,5,9,5)));
}
#[test] fn virtual_day_switches_exactly_at_virtual_midnight() {
    assert_eq!(virtual_day(dt(2026,11,26,1,59), hm(2,0)), d(2026,11,25));
    assert_eq!(virtual_day(dt(2026,11,26,2,0), hm(2,0)), d(2026,11,26));
    assert_eq!(virtual_day(dt(2026,11,26,0,0), hm(0,0)), d(2026,11,26));
}
#[test] fn windows_start_at_virtual_midnight() {
    let vm = hm(2,0);
    assert_eq!(Window::day(d(2026,11,26), vm), Window { start: dt(2026,11,26,2,0), end: dt(2026,11,27,2,0) });
    assert_eq!(Window::week(d(2026,11,26), vm), Window { start: dt(2026,11,23,2,0), end: dt(2026,11,30,2,0) }); // Do → Mo
    assert_eq!(Window::month(d(2026,12,15), vm), Window { start: dt(2026,12,1,2,0), end: dt(2027,1,1,2,0) });
    let w = Window::day(d(2026,11,26), vm);
    assert!(w.contains(dt(2026,11,26,2,0)) && !w.contains(dt(2026,11,27,2,0)));
}
#[test] fn parses_hhmm_like_gtimelog() {
    assert_eq!(parse_hhmm("02:00"), Some(hm(2,0)));
    assert_eq!(parse_hhmm("2:5"), Some(hm(2,5)));
    for s in ["24:00", "02:60", "ab", "02:00:00", ""] { assert_eq!(parse_hhmm(s), None, "{s:?}"); }
    assert_eq!(format_hhmm(hm(2,5)), "02:05");
}
```

- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-core`. Expected: Kompilierfehler, weil die Funktionen noch nicht existieren.

- [ ] **Schritt 4: `time.rs` implementieren**
  - `parse_timestamp`:
    - Der String muss genau 16 Zeichen haben (gezählt als `chars()`).
    - An Position 4 und 7 steht `-`, an 10 ein Leerzeichen, an 13 `:`.
    - Die Felder `[0..4]`, `[5..7]`, `[8..10]`, `[11..13]` und `[14..16]` werden wie Pythons `int()` gelesen: Leerraum abschneiden, dann optional `+` oder `-`, dann ASCII-Ziffern.
    - Danach prüft `NaiveDate::from_ymd_opt` bzw. `and_hms_opt` die Wertebereiche.
  - `parse_hhmm` folgt dem Muster `^\d+:\d+$` mit ASCII-Ziffern, ohne Längenbegrenzung. Gültigkeit über `NaiveTime::from_hms_opt`.

- [ ] **Schritt 5: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-core`. Expected: alle PASS.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(core): timestamps, virtual midnight and day/week/month windows"`

---

### Aufgabe 2: Datei parsen mit Diagnose

**Files:**
- Create: `crates/timelog-core/src/entry.rs`, `crates/timelog-core/src/parse.rs`
- Test: Unit-Tests in beiden Dateien

**Interfaces:**
- Consumes: `parse_timestamp`
- Produces:
  - `pub enum EntryKind { Work, Slack, Ignored }`
  - `pub struct SplitEntry { pub title: String, pub tags: Vec<String> }`
  - `split_entry(text: &str) -> SplitEntry`, `classify(title: &str) -> EntryKind`
  - `pub enum LineEnding { Lf, CrLf }` mit `as_str()`
  - `pub struct Entry { pub line: usize /*1-basiert*/, pub timestamp: NaiveDateTime, pub text: String }`
  - `pub enum DiagnosticKind { InvalidLine, OutOfOrder, InvalidUtf8, ByteOrderMark }`
  - `pub struct Diagnostic { pub line: usize, pub kind: DiagnosticKind, pub text: String /*Inhalt der Zeile*/ }`
  - `pub struct ParsedLog { pub entries: Vec<Entry> /*stabil nach Zeit sortiert*/, pub diagnostics: Vec<Diagnostic> /*nach Zeile sortiert*/, pub line_ending: Option<LineEnding>, pub needs_newline_before_append: bool }`
  - `ParsedLog::last_entry(&self) -> Option<&Entry>`, das ist der Eintrag mit dem spätesten Zeitstempel
  - `parse_log(bytes: &[u8]) -> ParsedLog`

- [ ] **Schritt 1: Failing Tests für `entry.rs`**

```rust
#[test] fn splits_tags_after_first_double_dash() {
    assert_eq!(split_entry("Projekt A: Review -- urgent team"), SplitEntry { title: "Projekt A: Review".into(), tags: vec!["urgent".into(), "team".into()] });
    assert_eq!(split_entry("no tags").tags, Vec::<String>::new());
}
#[test] fn restores_star_markers_from_tags_into_title() {
    assert_eq!(split_entry("Mittag -- ** essen"), SplitEntry { title: "Mittag **".into(), tags: vec!["essen".into()] });
    assert_eq!(split_entry("x -- *** a").title, "x ***");
    // Nur eine Markierung wandert, *** hat Vorrang.
    assert_eq!(split_entry("a -- *** **"), SplitEntry { title: "a ***".into(), tags: vec!["**".into()] });
}
#[test] fn classifies_by_substring_of_title() {
    assert_eq!(classify("Kaffee **"), EntryKind::Slack);
    assert_eq!(classify("Urlaub ***"), EntryKind::Ignored);
    assert_eq!(classify("a***b"), EntryKind::Ignored);
    assert_eq!(classify("Projekt"), EntryKind::Work);
}
```

- [ ] **Schritt 2: Failing Tests für `parse.rs`**

```rust
#[test] fn parses_entries_and_properties() {
    let log = parse_log(b"2026-11-26 08:30: arrived\n2026-11-26 09:15: Projekt A: Review\n");
    assert_eq!(log.entries.len(), 2);
    assert_eq!((log.entries[1].line, log.entries[1].text.as_str()), (2, "Projekt A: Review"));
    assert!(log.diagnostics.is_empty());
    assert_eq!(log.line_ending, Some(LineEnding::Lf));
    assert!(!log.needs_newline_before_append);
}
#[test] fn comments_and_blank_lines_are_silent_other_invalid_lines_are_reported() {
    let log = parse_log(b"# note\n\n   \nfoo\n2026-11-26 08:30 arrived\n## 2026-11-26 08:00: old\n2026-11-26 08:30: ok\n");
    assert_eq!(log.entries.iter().map(|e| e.line).collect::<Vec<_>>(), vec![7]);
    assert_eq!(kinds_and_lines(&log), vec![(DiagnosticKind::InvalidLine, 4), (DiagnosticKind::InvalidLine, 5)]);
    assert_eq!(log.diagnostics[0].text, "foo");
}
#[test] fn splits_at_first_colon_space_and_trims_text() {
    assert_eq!(parse_log(b"2026-11-26 09:00:   A: B  \n").entries[0].text, "A: B");
}
#[test] fn sorts_stably_and_reports_out_of_order() {
    let log = parse_log(b"2026-11-26 09:00: a\n2026-11-26 08:00: b\n2026-11-26 09:00: c\n");
    assert_eq!(log.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);
    assert_eq!(kinds_and_lines(&log), vec![(DiagnosticKind::OutOfOrder, 2)]);
}
#[test] fn handles_crlf_and_lone_cr() {
    let log = parse_log(b"2026-11-26 08:30: a\r\n2026-11-26 09:00: b\r\n");
    assert_eq!(log.line_ending, Some(LineEnding::CrLf));
    assert_eq!(log.entries[0].text, "a");
    assert_eq!(parse_log(b"2026-11-26 08:30: a\r2026-11-26 09:00: b\r").entries.len(), 2);
}
#[test] fn ignores_bom_but_reports_it() {
    let log = parse_log(b"\xEF\xBB\xBF2026-11-26 08:30: arrived\n");
    assert_eq!(log.entries.len(), 1);
    assert_eq!(kinds_and_lines(&log), vec![(DiagnosticKind::ByteOrderMark, 1)]);
}
#[test] fn tolerates_invalid_utf8_per_line() {
    let log = parse_log(b"2026-11-26 08:30: caf\xE9\n2026-11-26 09:00: ok\n");
    assert_eq!(log.entries[0].text, "caf\u{FFFD}");
    assert_eq!(kinds_and_lines(&log), vec![(DiagnosticKind::InvalidUtf8, 1)]);
}
#[test] fn detects_missing_final_newline() {
    assert!(parse_log(b"2026-11-26 08:30: a").needs_newline_before_append);
    assert!(!parse_log(b"").needs_newline_before_append);
    assert_eq!(parse_log(b"2026-11-26 08:30: a").line_ending, None);
    assert_eq!(parse_log(b"").line_ending, None);
}
#[test] fn last_entry_is_latest_timestamp() {
    let log = parse_log(b"2026-11-26 09:00: late\n2026-11-25 17:00: early\n");
    assert_eq!(log.last_entry().unwrap().text, "late");
}
```

- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-core`. Expected: FAIL (Kompilierfehler).

- [ ] **Schritt 4: `entry.rs` und `parse.rs` implementieren**
  - Zeilen werden an `\r\n`, `\n` oder einem einzelnen `\r` getrennt.
  - `line_ending` richtet sich nach dem ersten Zeilenende in der Datei: `\r\n` ergibt `CrLf`, sonst `Lf`.
  - Ein BOM wird nur am Dateianfang erkannt.
  - Jede Zeile wird einzeln mit `String::from_utf8_lossy` dekodiert, damit `InvalidUtf8` die richtige Zeilennummer bekommt.
  - **Still** übersprungen werden leere Zeilen (nach `trim`) und Zeilen, deren erstes Nicht-Leerzeichen `#` ist. Alle anderen Zeilen ohne gültigen Zeitstempel ergeben `InvalidLine`.
  - `OutOfOrder` bekommt jede gültige Zeile, deren Zeitstempel früher ist als der späteste aller vorherigen gültigen Zeilen.
  - `Diagnostic.text` enthält die dekodierte Zeile ohne Zeilenende.

- [ ] **Schritt 5: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-core`. Expected: PASS.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(core): parse log with diagnostics, tags and entry kinds"`

---

### Aufgabe 3: Dauern, Summen und neue Zeilen

**Files:**
- Create: `crates/timelog-core/src/timeline.rs`, `crates/timelog-core/src/append.rs`
- Test: Unit-Tests in beiden Dateien

**Interfaces:**
- Consumes: `Entry`, `ParsedLog`, `Window`, `virtual_day`, `split_entry`, `classify`, `format_timestamp`, `LineEnding`
- Produces:
  - `pub struct TimedEntry { pub line: usize, pub start: NaiveDateTime, pub end: NaiveDateTime, pub duration: TimeDelta, pub is_day_start: bool, pub text: String, pub title: String, pub tags: Vec<String>, pub kind: EntryKind }`
  - `timed_entries(entries: &[Entry], window: Window, vm: NaiveTime) -> Vec<TimedEntry>`
  - `#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)] pub struct Totals { pub work: TimeDelta, pub slack: TimeDelta }` mit `work_minutes()` und `slack_minutes()` als `i64`
  - `totals(entries: &[TimedEntry]) -> Totals`
  - `pub enum AppendError { EmptyText, ContainsLineBreak }`, implementiert `std::error::Error`
  - `append_text(log: &ParsedLog, now: NaiveDateTime, text: &str, vm: NaiveTime, default_ending: LineEnding) -> Result<String, AppendError>`
  - `platform_line_ending() -> LineEnding` (`CrLf` bei `cfg!(windows)`, sonst `Lf`)

**Fixture `SAMPLE`** (auch in Aufgabe 6 verwendet):

```
2026-11-25 17:00: Projekt A: Abschluss
2026-11-26 01:30: spät noch was
2026-11-26 08:30: arrived
2026-11-26 09:15: Projekt A: Review
2026-11-26 10:00: Mail
2026-11-26 10:20: Kaffee **
2026-11-26 10:30: Urlaubsplanung ***
2026-11-26 11:00: Projekt B
```

- [ ] **Schritt 1: Failing Tests für `timeline.rs`**

```rust
#[test] fn durations_follow_previous_entry_of_same_virtual_day() {
    let log = parse_log(SAMPLE.as_bytes());
    let day = timed_entries(&log.entries, Window::day(d(2026,11,26), hm(2,0)), hm(2,0));
    assert_eq!(day.iter().map(|e| e.duration.num_minutes()).collect::<Vec<_>>(), vec![0, 45, 45, 20, 10, 30]);
    assert_eq!(day.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![Work, Work, Work, Slack, Ignored, Work]);
    assert!(day[0].is_day_start && !day[1].is_day_start);
    assert_eq!(day[5].start, dt(2026,11,26,10,30)); // auch ein ***-Eintrag gilt als Startpunkt
}
#[test] fn totals_exclude_ignored_and_split_slack() {
    let log = parse_log(SAMPLE.as_bytes());
    let vm = hm(2,0);
    let t = |w| totals(&timed_entries(&log.entries, w, vm));
    assert_eq!((t(Window::day(d(2026,11,26), vm)).work_minutes(), t(Window::day(d(2026,11,26), vm)).slack_minutes()), (120, 20));
    assert_eq!(t(Window::day(d(2026,11,25), vm)).work_minutes(), 510); // 01:30 zählt noch zum 25.
    assert_eq!((t(Window::week(d(2026,11,26), vm)).work_minutes(), t(Window::week(d(2026,11,26), vm)).slack_minutes()), (630, 20));
}
#[test] fn virtual_midnight_changes_day_assignment() {
    let log = parse_log(SAMPLE.as_bytes());
    let vm = hm(0,0);
    let day = totals(&timed_entries(&log.entries, Window::day(d(2026,11,26), vm), vm));
    assert_eq!((day.work_minutes(), day.slack_minutes()), (540, 20));
}
```

- [ ] **Schritt 2: Failing Tests für `append.rs`** (`p(bytes)` steht für `parse_log`)

```rust
const VM: NaiveTime = DEFAULT_VIRTUAL_MIDNIGHT; // 02:00
#[test] fn first_line_in_empty_file_truncates_seconds() {
    let now = dt(2026,11,26,8,30).with_second(45).unwrap();
    assert_eq!(append_text(&p(b""), now, "arrived", VM, LineEnding::Lf).unwrap(), "2026-11-26 08:30: arrived\n");
}
#[test] fn same_virtual_day_has_no_blank_line() {
    assert_eq!(append_text(&p(b"2026-11-26 08:30: arrived\n"), dt(2026,11,26,9,15), "Review", VM, LineEnding::Lf).unwrap(), "2026-11-26 09:15: Review\n");
}
#[test] fn new_virtual_day_gets_blank_line() {
    assert_eq!(append_text(&p(b"2026-11-25 17:00: a\n"), dt(2026,11,26,8,30), "arrived", VM, LineEnding::Lf).unwrap(), "\n2026-11-26 08:30: arrived\n");
    let late = p(b"2026-11-26 01:30: late\n");
    assert_eq!(append_text(&late, dt(2026,11,26,1,50), "x", VM, LineEnding::Lf).unwrap(), "2026-11-26 01:50: x\n");
    assert_eq!(append_text(&late, dt(2026,11,26,2,0), "x", VM, LineEnding::Lf).unwrap(), "\n2026-11-26 02:00: x\n");
}
#[test] fn adds_missing_final_newline_first() {
    assert_eq!(append_text(&p(b"2026-11-26 08:30: a"), dt(2026,11,26,9,0), "b", VM, LineEnding::Lf).unwrap(), "\n2026-11-26 09:00: b\n");
    assert_eq!(append_text(&p(b"2026-11-25 17:00: a"), dt(2026,11,26,8,0), "b", VM, LineEnding::Lf).unwrap(), "\n\n2026-11-26 08:00: b\n");
}
#[test] fn keeps_existing_line_ending_else_uses_default() {
    assert_eq!(append_text(&p(b"2026-11-26 08:30: a\r\n"), dt(2026,11,26,9,0), "b", VM, LineEnding::Lf).unwrap(), "2026-11-26 09:00: b\r\n");
    assert_eq!(append_text(&p(b""), dt(2026,11,26,9,0), "b", VM, LineEnding::CrLf).unwrap(), "2026-11-26 09:00: b\r\n");
}
#[test] fn blank_line_decision_uses_latest_entry_not_last_line() {
    assert_eq!(append_text(&p(b"2026-11-26 09:00: x\n2026-11-25 17:00: y\n"), dt(2026,11,26,10,0), "z", VM, LineEnding::Lf).unwrap(), "2026-11-26 10:00: z\n");
}
#[test] fn comment_only_file_gets_no_blank_line() {
    assert_eq!(append_text(&p(b"# notes\n"), dt(2026,11,26,9,0), "x", VM, LineEnding::Lf).unwrap(), "2026-11-26 09:00: x\n");
}
#[test] fn trims_text() {
    assert_eq!(append_text(&p(b""), dt(2026,11,26,9,0), "  Mail  ", VM, LineEnding::Lf).unwrap(), "2026-11-26 09:00: Mail\n");
}
#[test] fn rejects_empty_text() {
    assert_eq!(append_text(&p(b""), dt(2026,11,26,9,0), "   ", VM, LineEnding::Lf), Err(AppendError::EmptyText));
}
#[test] fn rejects_line_breaks() {
    for t in ["a\nb", "a\rb"] {
        assert_eq!(append_text(&p(b""), dt(2026,11,26,9,0), t, VM, LineEnding::Lf), Err(AppendError::ContainsLineBreak));
    }
}
```

- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-core`. Expected: FAIL.

- [ ] **Schritt 4: `timeline.rs` und `append.rs` implementieren**
  - `timed_entries` durchläuft die Einträge im Fenster in sortierter Reihenfolge. Der Startpunkt ist der vorherige Eintrag **im Fenster**, egal welcher Art.
  - Gibt es keinen vorherigen Eintrag oder liegt er an einem anderen virtuellen Tag, gilt: Dauer 0, `start = end`, `is_day_start = true`.
  - `append_text` arbeitet in dieser Reihenfolge:
    1. Zeilenumbrüche im Rohtext prüfen, aber Zeilenenden am Rand, die `trim` entfernt, sind erlaubt.
    2. `trim`, dann auf leeren Text prüfen.
    3. `now` auf die Minute abschneiden.
    4. Ein fehlendes Zeilenende am Dateiende ergänzen.
    5. Eine Leerzeile einfügen, wenn `last_entry` an einem anderen virtuellen Tag liegt als `now`.
    6. Die Zeile schreiben.

- [ ] **Schritt 5: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-core`. Expected: PASS.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(core): durations, totals and append line computation"`

---

### Aufgabe 4: Dateizugriff (`timelog-file`)

**Files:**
- Create: `crates/timelog-file/Cargo.toml` (abhängig von `timelog-core`, dev-dependency `tempfile`), `crates/timelog-file/src/lib.rs`
- Test: `crates/timelog-file/tests/file.rs`

**Interfaces:**
- Consumes: `parse_log`, `append_text`, `platform_line_ending`, `AppendError`
- Produces:
  - `read_log(path: &Path) -> io::Result<ParsedLog>`. Fehlt die Datei, kommt `Ok` mit einem leeren `ParsedLog`.
  - `append_entry(path: &Path, now: NaiveDateTime, text: &str, vm: NaiveTime) -> Result<(), AppendFileError>`
  - `pub enum AppendFileError { Text(AppendError), Io(io::Error) }`, implementiert `Error` und `Display`
  - `create_log_file(path: &Path) -> io::Result<()>`: legt die Ordner an und erzeugt eine leere Datei. Gibt es die Datei schon, kommt `AlreadyExists`.

- [ ] **Schritt 1: Failing Tests**

```rust
#[test] fn read_missing_file_is_empty() { /* read_log(tmp/"nope.txt") → Ok, entries leer */ }
#[test] fn append_creates_file_in_existing_directory() {
    // append_entry(tmp/"t.txt", 2026-11-26 08:30, "arrived", 02:00) → Datei == "2026-11-26 08:30: arrived" + platform_line_ending
}
#[test] fn append_into_missing_directory_fails() {
    // Pfad tmp/"missing"/"t.txt" → Err(Io(_)); tmp/"missing" existiert danach NICHT
}
#[test] fn append_preserves_existing_bytes_exactly() {
    let original = b"\xEF\xBB\xBF2026-11-26 08:30: caf\xE9\r\n";
    // schreiben, anhängen um 09:00 "x" → Datei beginnt mit `original` und endet mit "2026-11-26 09:00: x\r\n"
}
#[test] fn append_uses_fresh_file_content() {
    // Datei "2026-11-26 08:30: a\n" → append 09:00 "b"
    // dann von außen KOMPLETT ersetzen durch "2026-11-25 17:00: other\n" (ohne Newline-Problem)
    // append 2026-11-26 10:00 "c" → Datei == "2026-11-25 17:00: other\n\n2026-11-26 10:00: c\n"
}
#[test] fn line_break_leaves_file_untouched() {
    // Datei mit Inhalt X → append "a\nb" → Err(Text(ContainsLineBreak)); Inhalt bytegleich X
}
#[test] fn create_log_file_makes_directories_and_refuses_existing() {
    // create_log_file(tmp/"a"/"b"/"timelog.txt") → Ok, Datei leer; zweiter Aufruf → ErrorKind::AlreadyExists
}
```

- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-file`. Expected: FAIL.

- [ ] **Schritt 3: Implementieren**
  - `append_entry` liest die Datei bei **jedem** Aufruf frisch mit `read_log` und berechnet den neuen Text mit `append_text`.
  - Geöffnet wird mit `OpenOptions::new().append(true).create(true)`, den Ordner legt die Funktion **nicht** an.
  - Geschrieben wird mit einem einzigen `write_all`, danach folgt `sync_all`.
  - `create_log_file` nutzt `create_dir_all` und `create_new(true)`.

- [ ] **Schritt 4: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-file`. Expected: PASS.

- [ ] **Schritt 5: Committen**
  `git add -A && git commit -m "feat(file): safe append-only log file access"`

---

### Aufgabe 5: Ordner von gtimelog und bekannte Orte

**Files:**
- Create: `crates/timelog-core/src/paths.rs`
- Test: Unit-Tests in `paths.rs`

**Interfaces:**
- Produces:
  - `pub const LOG_FILE_NAME: &str = "timelog.txt"`, `pub const RC_FILE_NAME: &str = "gtimelogrc"`
  - `pub struct Env<'a> { pub var: &'a dyn Fn(&str) -> Option<OsString>, pub home: &'a Path, pub is_dir: &'a dyn Fn(&Path) -> bool }`
  - `pub struct GtimelogDirs { pub data_dir: PathBuf, pub config_dir: PathBuf }`
  - `gtimelog_dirs(env: &Env) -> GtimelogDirs`
  - `known_log_locations(env: &Env) -> Vec<PathBuf>`
  - `default_new_log_path(env: &Env) -> PathBuf`

- [ ] **Schritt 1: Failing Tests** (Fake-Env mit HashMap und einer Menge vorhandener Ordner, `home = /h`)
  - `GTIMELOG_HOME=~/tl` → `data_dir == config_dir == /h/tl`. `GTIMELOG_HOME=/g` → `/g`.
  - `GTIMELOG_HOME` leer oder nicht gesetzt, `/h/.gtimelog` ist ein Ordner → beide `/h/.gtimelog`.
  - Kein alter Ordner, `XDG_DATA_HOME=/x/d`, `XDG_CONFIG_HOME=/x/c` → `/x/d/gtimelog` und `/x/c/gtimelog`.
  - Nichts gesetzt → `/h/.local/share/gtimelog` und `/h/.config/gtimelog`. Leere XDG-Variablen zählen als nicht gesetzt.
  - `known_log_locations` mit `GTIMELOG_HOME=/g` ergibt `[/g/timelog.txt, /h/.gtimelog/timelog.txt, /h/.local/share/gtimelog/timelog.txt]`. Doppelte fallen weg, die Reihenfolge bleibt. Ob die Dateien existieren, prüft die Funktion nicht.
  - `default_new_log_path` → `/h/.local/share/gtimelog/timelog.txt`, also der XDG-Ort, unabhängig vom alten Ordner.

- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-core paths`. Expected: FAIL.

- [ ] **Schritt 3: Implementieren.** `~` wird nur als `~` oder `~/…` am Anfang ersetzt, wie bei Pythons `expanduser`.

- [ ] **Schritt 4: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-core paths`. Expected: PASS.

- [ ] **Schritt 5: Committen**
  `git add -A && git commit -m "feat(core): gtimelog directory lookup and known log locations"`

---

### Aufgabe 6: Abgleich-Programm `rs-timelog-cli`

**Files:**
- Create: `crates/timelog-cli/Cargo.toml` (`[[bin]] name = "rs-timelog-cli"`, Abhängigkeiten `clap` mit derive, `serde_json`, `dirs`; dev-dependencies `assert_cmd`, `tempfile`), `crates/timelog-cli/src/main.rs`
- Test: `crates/timelog-cli/tests/cli.rs`

**Interfaces:**
- Consumes: `read_log`, `append_entry`, `timed_entries`, `totals`, `Window`, `virtual_day`, `parse_timestamp`, `parse_hhmm`, `gtimelog_dirs`, `LOG_FILE_NAME`
- Produces: die Kommandozeile, die der Kompatibilitätstest in Aufgabe 7 und die README nutzen:

```
rs-timelog-cli totals [--file PATH] [--date YYYY-MM-DD] [--virtual-midnight HH:MM] [--json]
rs-timelog-cli append [--file PATH] [--at "YYYY-MM-DD HH:MM"] [--virtual-midnight HH:MM] TEXT
```

  - `--file` ist standardmäßig `gtimelog_dirs(..).data_dir/timelog.txt`, also die Datei, die gtimelog selbst nehmen würde.
  - `--date` ist standardmäßig der virtuelle heutige Tag.
  - `--virtual-midnight` ist standardmäßig 02:00.
  - `--at` ist standardmäßig die lokale Zeit.
  - JSON-Ausgabe von `totals`:
    `{"file": "...", "date": "2026-11-26", "virtual_midnight": "02:00", "day": {"work_minutes": 120, "slack_minutes": 20}, "week": {...}, "month": {...}, "diagnostics": [{"line": 3, "kind": "invalid-line"}]}`
  - `kind` hat die Werte `invalid-line`, `out-of-order`, `invalid-utf8` und `byte-order-mark`.
  - Ohne `--json` gibt es eine Tabelle mit den Zeilen `Day`, `Week`, `Month` und den Spalten `Work`, `Slacking` im Format `H:MM`, darüber Datei, Datum und virtuelle Mitternacht.
  - Diagnosen gehen bei beiden Formaten zusätzlich als `line N: <kind>: <text>` nach stderr.
  - Fehlt die Datei, endet `totals` mit Exit-Code 1 und der Meldung `file not found: PATH`.

- [ ] **Schritt 1: Failing Tests** (die Fixture `SAMPLE` aus Aufgabe 3 in ein Temp-Verzeichnis schreiben)
  - `totals --json --date 2026-11-26` → day 120/20, week 630/20, month 630/20.
  - Dasselbe mit `--virtual-midnight 00:00` → day 540/20.
  - Text-Ausgabe für 26.11.: Die Zeile `Day` enthält `2:00` und `0:20`.
  - Datei mit einer ungültigen Zeile 3 → stderr enthält `line 3: invalid-line`, Exit-Code 0.
  - `append --at "2026-11-26 11:30" Mail` → die Datei endet mit `2026-11-26 11:30: Mail\n`.
  - `append --at "26.11.2026 11:30" Mail` → Exit-Code ungleich 0, Datei unverändert.
  - `totals --file <fehlt>` → Exit-Code 1, stderr enthält `file not found`.

- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-cli`. Expected: FAIL.

- [ ] **Schritt 3: `main.rs` mit clap-Subcommands implementieren**

- [ ] **Schritt 4: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-cli`. Expected: PASS.

- [ ] **Schritt 5: Committen**
  `git add -A && git commit -m "feat(cli): totals and append commands for comparing with gtimelog"`

---

### Aufgabe 7: Kompatibilitätstest gegen gtimelog

**Files:**
- Create: `tests/compat/fetch_gtimelog.py`, `tests/compat/compare.py`, `tests/compat/run.sh`, `tests/compat/fixtures/*.txt`

**Interfaces:**
- Consumes: die CLI aus Aufgabe 6. `run.sh` bekommt den Pfad zum Binary als erstes Argument.
- Produces: `tests/compat/run.sh <path-to-rs-timelog-cli>` beendet sich mit Exit-Code 0, wenn alles übereinstimmt. Die CI ruft das in Aufgabe 12 auf.

- [ ] **Schritt 1: Fixtures schreiben**, alle selbst ausgedacht und mit Einträgen über mehrere Tage:
  - `basic.txt`: mehrere Tage mit `arrived`, Kategorien und Tags
  - `virtual-midnight.txt`: Einträge um 00:30, 01:59, 02:00 und 02:01
  - `slack-ignored.txt`: `**` und `***` im Text, `-- ** tag`, `-- *** tag`, `a***b`
  - `unsorted.txt`: zwei vertauschte Zeilen und gleiche Zeitstempel
  - `crlf.txt`: mit CRLF-Zeilenenden geschrieben
  - `no-final-newline.txt`
  - `invalid-lines.txt`: Kommentare, `##`-Zeilen, Zeilen ohne `": "`, falsche Länge, `2026-13-01 08:00: x`
  - `month-year.txt`: Wechsel 30.11./1.12. und 31.12./1.1. sowie eine Woche über den Monatswechsel
  - **Bewusst nicht dabei:** BOM und ungültiges UTF-8. Bei einem BOM verwirft gtimelog die erste Zeile, bei ungültigem UTF-8 bricht es ab. rs-timelog ist dort absichtlich robuster. Das steht als Kommentar in `compare.py`.

- [ ] **Schritt 2: `fetch_gtimelog.py` schreiben**
  - Das Skript holt `https://pypi.org/pypi/gtimelog/0.12.0/json`.
  - Es nimmt das Wheel, oder das sdist, falls es kein Wheel gibt, und prüft die `sha256` aus den Metadaten.
  - Das Archiv landet in `tests/compat/.cache/`. Daraus wird nur `gtimelog/timelog.py` nach `tests/compat/.cache/timelog.py` extrahiert.
  - Es braucht nur die Standardbibliothek, kein pip.

- [ ] **Schritt 3: `compare.py` schreiben**
  - Aufruf: `python3 -I compare.py <cli> <gtimelog_timelog.py> <fixtures-dir>`.
  - `timelog.py` wird über `importlib.util.spec_from_file_location` geladen, ohne das Paket `gtimelog` zu importieren.
  - Für jede Fixture und jede virtuelle Mitternacht (`02:00` und `00:00`):
    - `TimeLog(path, time(h, m))` aufrufen.
    - Für jeden virtuellen Tag, an dem es Einträge gibt, `window_for_day`, `window_for_week` und `window_for_month(date).totals()` mit `cli totals --json --file … --date … --virtual-midnight …` vergleichen. Die timedelta-Werte werden in Minuten umgerechnet.
  - **Test fürs Anhängen:**
    - Jede Fixture in ein Temp-Verzeichnis kopieren.
    - Mit `cli append --at` drei Einträge anhängen: am nächsten Kalendertag 09:00 `arrived`, 10:30 `Projekt: Test`, 10:45 `Pause **`.
    - gtimelog neu laden. Die Zahl der `items` muss um 3 gestiegen sein, die letzten drei `(Zeitstempel, Text)` müssen stimmen, und die Tagessummen müssen mit der CLI übereinstimmen.
  - Jede Abweichung wird mit Fixture, Datum und Fenster ausgegeben. Bei Abweichungen endet das Skript mit Exit-Code 1.

- [ ] **Schritt 4: `run.sh` schreiben** (`set -euo pipefail`)
  `python3 -I tests/compat/fetch_gtimelog.py && python3 -I tests/compat/compare.py "$1" tests/compat/.cache/timelog.py tests/compat/fixtures`

- [ ] **Schritt 5: Lokal ausführen**
  Run: `cargo build -p timelog-cli && tests/compat/run.sh "$CARGO_TARGET_DIR/debug/rs-timelog-cli"`
  Expected: Ausgabe `all N comparisons match`, Exit-Code 0.
  Weicht etwas ab, liegt der Fehler zuerst im Rust-Code. Es gilt die Beschreibung im Briefing, und das Verhalten von gtimelog wird nachgelesen, nicht kopiert.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "test: compare totals and appends against gtimelog"`

---

### Aufgabe 8: Einstellungen und Übernahme aus gtimelog

**Files:**
- Create: `crates/timelog-core/src/settings.rs`, `crates/timelog-core/src/gtimelog_import.rs`
- Test: Unit-Tests in beiden Dateien

**Interfaces:**
- Consumes: `parse_hhmm`, `format_hhmm`
- Produces:
  - `#[serde(rename_all = "kebab-case", default)] pub struct Settings` mit diesen Feldern und Standardwerten:
    `hours: f64 = 8.0`, `office_hours: f64 = 9.0`, `virtual_midnight: NaiveTime = 02:00` (in TOML als `"HH:MM"`), `detail_level: DetailLevel = Chronological`, `log_order: String = "start-time"`, `report_style: ReportStyle = Plain`, `name: String = ""`, `completion: bool = true`, `log_file: Option<PathBuf> = None`, `language: Option<String> = None`, `autostart: bool = false`, `close_to_tray: bool = false`
  - `pub enum DetailLevel { Chronological, Grouped, Summary }`, `pub enum ReportStyle { Plain, Categorized }`, beide kebab-case
  - `Settings::from_toml(s: &str) -> Result<Settings, SettingsError>`, `Settings::to_toml(&self) -> String`
  - `pub struct GtimelogValues { pub hours: Option<f64>, pub office_hours: Option<f64>, pub virtual_midnight: Option<NaiveTime>, pub detail_level: Option<DetailLevel>, pub log_order: Option<String>, pub report_style: Option<ReportStyle>, pub name: Option<String>, pub completion: Option<bool> }` (Default: alles `None`)
  - `parse_gtimelogrc(text: &str) -> GtimelogValues`
  - `pub const GSETTINGS_SCHEMA: &str = "org.gtimelog"`
  - `parse_gsettings(get: &dyn Fn(&str) -> Option<String>) -> Option<GtimelogValues>`
  - `GtimelogValues::apply_to(&self, s: &mut Settings) -> Vec<&'static str>` liefert die Namen der übernommenen Einstellungen, also die Schlüssel aus der Tabelle in Abschnitt 9 der Spec.

- [ ] **Schritt 1: Failing Tests für `settings.rs`**
  - `from_toml("") == Settings::default()`.
  - `from_toml("hours = 7.5\nvirtual-midnight = \"03:30\"")` → `hours` 7.5, `virtual_midnight` 03:30, alles andere Standard.
  - `virtual-midnight = "25:00"`, `hours = 30` und `detail-level = "foo"` ergeben je `Err`.
  - Ein unbekannter Schlüssel `future = 1` wird ignoriert und ergibt `Ok`.
  - Round-Trip: `from_toml(&s.to_toml()) == s` für Settings mit allen Feldern gesetzt.

- [ ] **Schritt 2: Failing Tests für `gtimelog_import.rs`**

```rust
#[test] fn reads_legacy_rc() {
    let v = parse_gtimelogrc("[gtimelog]\nHours = 7.5\noffice-hours: 8.5\nvirtual_midnight = 03:00\nreport_style = categorized\nname = Max\nchronological = False\nsummary_view = no\ngtk-completion = off\n");
    assert_eq!(v.hours, Some(7.5)); assert_eq!(v.office_hours, Some(8.5));
    assert_eq!(v.virtual_midnight, Some(hm(3,0))); assert_eq!(v.report_style, Some(ReportStyle::Categorized));
    assert_eq!(v.name.as_deref(), Some("Max")); assert_eq!(v.detail_level, Some(DetailLevel::Grouped));
    assert_eq!(v.completion, Some(false));
}
#[test] fn rc_edge_cases() {
    assert_eq!(parse_gtimelogrc("[gtimelog]\nname = Anonymous\n").name.as_deref(), Some(""));
    assert_eq!(parse_gtimelogrc("[gtimelog]\nsummary_view = 1\n").detail_level, Some(DetailLevel::Summary));
    assert_eq!(parse_gtimelogrc("[gtimelog]\nhours = abc\n").hours, None);
    assert_eq!(parse_gtimelogrc("[other]\nhours = 7\n").hours, None);
    assert_eq!(parse_gtimelogrc("# c\n; c\n[gtimelog]\nhours=6\n").hours, Some(6.0));
}
#[test] fn gsettings_only_counts_after_migration() {
    let map = HashMap::from([("settings-migrated", "false")]);
    assert!(parse_gsettings(&|k| map.get(k).map(|s| s.to_string())).is_none());
}
#[test] fn reads_gsettings_values() {
    let map = HashMap::from([("settings-migrated","true"),("hours","8.0"),("office-hours","9.5"),
        ("virtual-midnight","(3, 30)"),("detail-level","'grouped'"),("log-order","'start-time'"),
        ("report-style","'plain'"),("name","'Max'"),("gtk-completion","false")]);
    let v = parse_gsettings(&|k| map.get(k).map(|s| s.to_string())).unwrap();
    assert_eq!((v.hours, v.office_hours, v.virtual_midnight), (Some(8.0), Some(9.5), Some(hm(3,30))));
    assert_eq!((v.detail_level, v.completion), (Some(DetailLevel::Grouped), Some(false)));
    assert_eq!(v.name.as_deref(), Some("Max"));
}
#[test] fn apply_reports_applied_keys() {
    let mut s = Settings::default();
    let v = GtimelogValues { hours: Some(7.0), ..Default::default() };
    assert_eq!(v.apply_to(&mut s), vec!["hours"]); assert_eq!(s.hours, 7.0);
}
```

- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p timelog-core`. Expected: FAIL.

- [ ] **Schritt 4: Implementieren**
  - **INI-Parser** im Stil von RawConfigParser:
    - Abschnitt `[gtimelog]`, Trenner `=` oder `:`, je nachdem, was zuerst kommt.
    - Kommentarzeilen beginnen mit `#` oder `;`.
    - Schlüssel werden kleingeschrieben, `_` wird zu `-`.
    - Wahrheitswerte: `1/yes/true/on` und `0/no/false/off`, ohne Rücksicht auf Groß- und Kleinschreibung.
  - **Detailstufe:** `summary-view` wahr ergibt `Summary`. Sonst ergibt `chronological` wahr `Chronological` und falsch `Grouped`. Fehlen beide, ist der Wert `None`.
  - **GSettings-Werte:** Zahlen wie `8` oder `8.0`, Paare wie `(h, m)`, Strings in `'…'` oder `"…"` mit Backslash-Escapes, Wahrheitswerte `true` und `false`.
  - **Wertebereiche:** Werte außerhalb von 0–24 bei `hours` und `office-hours` werden als `None` verworfen. `Anonymous` als Name wird zu `""`.

- [ ] **Schritt 5: Tests ausführen, sie laufen durch**
  Run: `cargo test -p timelog-core`. Expected: PASS.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(core): settings and read-only import of gtimelog settings"`

---

### Aufgabe 9: App-Gerüst und Tagesansicht

**Files:**
- Create: das Frontend unter `app/` (`package.json`, `index.html`, `vite.config.ts`, `tsconfig*.json`, `eslint.config.js`, `.prettierrc`, `src/main.tsx`, `src/App.tsx`, `src/api.ts`, `src/format.ts`, `src/styles.css`, `src/components/MainWindow.tsx`, `EntryList.tsx`, `EntryInput.tsx`, `DiagnosticsBanner.tsx`)
- Create: das Backend unter `app/src-tauri/` (`Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `icons/`, `src/main.rs`, `src/lib.rs`, `src/state.rs`, `src/settings_store.rs`, `src/dto.rs`, `src/view.rs`, `src/commands.rs`), dazu `.cargo/config.toml`
- Modify: Wurzel-`Cargo.toml` (Member `app/src-tauri` ergänzen)
- Test: Unit-Tests in `view.rs` und `settings_store.rs`, `app/src/format.test.ts`, `app/src/components/EntryInput.test.tsx`, `app/src/components/MainWindow.test.tsx`

**Interfaces:**
- Consumes: `timelog_file::{read_log, append_entry, AppendFileError}`, `timed_entries`, `totals`, `Window`, `virtual_day`, `Settings`, `gtimelog_dirs`, `LOG_FILE_NAME`
- Produces:
  - **Rust in `app/src-tauri`:**
    - `settings_store::load(path: &Path) -> SettingsLoad` mit `pub enum SettingsLoad { Missing, Loaded(Settings), Invalid(String) }`
    - `settings_store::save(path: &Path, s: &Settings) -> io::Result<()>` schreibt zuerst eine Temp-Datei und benennt sie dann um. Gemeint ist nur die Einstellungsdatei, nie die Logdatei.
    - `view::build_day_view(log: &ParsedLog, date: NaiveDate, today: NaiveDate, vm: NaiveTime, log_path: &Path, settings_error: Option<String>) -> DayView`
    - `state::AppState` (`Mutex` um `settings: Settings`, `settings_path: PathBuf`, `settings_error: Option<String>`), dazu `AppState::log_path(&self) -> PathBuf`: `settings.log_file` oder, wenn nicht gesetzt, `gtimelog_dirs(..).data_dir/timelog.txt`
    - Die Einstellungsdatei liegt unter `app.path().app_config_dir()/settings.toml`.
  - **Tauri-Befehle:**
    - `get_day_view(date: Option<String /*YYYY-MM-DD*/>) -> Result<DayView, CommandError>`. Ohne Datum gilt der virtuelle heutige Tag.
    - `add_entry(text: String) -> Result<DayView, CommandError>` liefert die Ansicht von heute.
  - **DTOs** (`dto.rs`, `#[derive(Serialize, TS)] #[serde(rename_all = "camelCase")] #[ts(export)]`), exportiert nach `app/src/bindings/`:

```
DayView { date: string, prevDate: string, nextDate: string, isToday: boolean, logPath: string,
          entries: DayEntryView[], totals: TotalsView, diagnostics: DiagnosticView[], settingsError: string | null }
DayEntryView { line: number, time: string /*HH:MM, Ende*/, durationMinutes: number | null /*null bei Tagesanfang*/,
               text: string, kind: "work" | "slack" | "ignored" }
TotalsView { workMinutes: number, slackMinutes: number }
DiagnosticView { line: number, kind: "invalidLine" | "outOfOrder" | "invalidUtf8" | "byteOrderMark", text: string /*max. 200 Zeichen*/ }
CommandError { kind: "emptyText" | "containsLineBreak" | "io", message: string }
```

  - **TypeScript:**
    - `api.ts` exportiert `getDayView(date?: string): Promise<DayView>`, `addEntry(text: string): Promise<DayView>`, `onLogChanged(cb: () => void): Promise<() => void>` (Ereignis `log-changed`, wird in Aufgabe 11 gesendet) und `onWindowFocus(cb: () => void): Promise<() => void>`.
    - `format.ts` exportiert `formatMinutes(min: number): string`.

- [ ] **Schritt 1: Gerüst anlegen**
  - `npm create vite@latest app -- --template react-ts` ausführen, Tauri mit `cargo tauri init` in `app/` hinzufügen und die Tauri-Plugins `opener` und `dialog` (Rust und npm) einbinden.
  - **`tauri.conf.json`:**
    - `productName` `rs-timelog`, `identifier` `io.github.sercxanto.rs-timelog`, **kein** `version`
    - Fenster `rs-timelog`, 850×550 (die Standardgröße von gtimelog)
    - `bundle.targets` `["deb", "appimage", "nsis", "app", "dmg"]`, `bundle.license` `Apache-2.0`, `bundle.category` `Productivity`
    - `bundle.macOS.signingIdentity` `"-"`, `bundle.windows.webviewInstallMode` `{ "type": "downloadBootstrapper" }`
  - **Rechte:** Die Capabilities erlauben `core:default` und `dialog:allow-open`.
  - **Icon:** eine schlichte Uhr als `app/icon.svg`, daraus `npx tauri icon icon.svg`.
  - **npm-Skripte:** `dev`, `build` (`tsc -b && vite build`), `lint` (`eslint .`), `format:check` (`prettier --check .`), `typecheck` (`tsc -b --noEmit`), `test` (`vitest run`) und `tauri`.
  - **ts-rs:** `.cargo/config.toml` setzt `TS_RS_EXPORT_DIR = { value = "app/src/bindings", relative = true }`.

- [ ] **Schritt 2: Failing Tests in Rust**
  - In `view.rs` mit `SAMPLE` und `date` = `today` = 26.11.:
    - `prevDate` ist `2026-11-25`, `nextDate` ist `2026-11-27`, `isToday` ist wahr.
    - Die erste Zeile hat `durationMinutes` `None` und `time` `08:30`.
    - Die Werte für `kind` sind work, work, work, slack, ignored, work.
    - Die Summen sind 120 und 20.
  - Eine Diagnose mit 300 Zeichen langem Text wird auf 200 Zeichen gekürzt.
  - `settings_store`:
    - `missing_file_is_missing`
    - `valid_file_loads`
    - `invalid_settings_file_is_reported_and_kept`: Eine Datei mit `hours = "x"` ergibt `Invalid(_)`, und ihr Inhalt ist danach bytegleich.

- [ ] **Schritt 3: Failing Tests im Frontend** (Vitest mit jsdom und `@testing-library/react`, `api.ts` wird mit `vi.mock` ersetzt)
  - `format.test.ts`: `formatMinutes(0) === "0:00"`, `formatMinutes(90) === "1:30"`, `formatMinutes(605) === "10:05"`.
  - `EntryInput.test.tsx`:
    - `submits_on_enter_and_clears`: `onSubmit` wird mit dem Rohtext aufgerufen und löst sich auf, danach ist das Feld leer.
    - `keeps_text_when_submit_fails`: `onSubmit` wird abgelehnt, der Text bleibt, und die Fehlermeldung `message` ist sichtbar.
    - `ignores_blank_submit`: Enter bei `"   "` ruft `onSubmit` nicht auf.
    - `has_focus_on_mount`
  - `MainWindow.test.tsx`:
    - Zeigt die Einträge, also Uhrzeit, Dauer (leer bei Tagesanfang) und Text.
    - Die Fußzeile zeigt `Work 2:00` und `Slacking 0:20`.
    - Bei Diagnosen erscheint ein Banner `2 lines need attention`, ausgeklappt mit Zeilennummer und Text.
    - Ist `settingsError` gesetzt, erscheint ein Banner `Settings file is invalid – using defaults: …`.
    - Die Knöpfe ◀ und ▶ rufen `getDayView` mit `prevDate` bzw. `nextDate` auf, `Today` ruft es ohne Datum auf.
    - Nach dem Eintragen wird die zurückgegebene Ansicht angezeigt.

- [ ] **Schritt 4: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p rs-timelog` und `cd app && npm test`. Expected: FAIL.

- [ ] **Schritt 5: Implementieren**
  - **Start:** `lib.rs` lädt beim Start die Einstellungen.
    - `Missing` und `Loaded` laufen normal weiter. Bei `Missing` gelten vorerst die Standardwerte, den Dialog für den ersten Start ergänzt Aufgabe 10.
    - `Invalid(msg)` ergibt die Standardwerte und `settings_error = Some(msg)`, die Datei wird **nicht** gespeichert.
  - **Zeit:** „jetzt“ ist `chrono::Local::now().naive_local()`.
  - **Layout** wie in der Skizze in Abschnitt 7 der Spec:
    - Kopfzeile mit ◀ Datum ▶ und „Today“
    - darunter die Liste, das Eingabefeld mit „Add“ und die Fußzeile mit den Summen des angezeigten Tages
    - Ansichtswahl und Suche gibt es erst in Etappe 3.
  - **Eingabefeld:** Nach dem Eintragen bekommt es wieder den Fokus.

- [ ] **Schritt 6: Tests ausführen, sie laufen durch, Bindings und Build prüfen**
  - Run: `cargo test -p rs-timelog` → PASS, und die Dateien in `app/src/bindings/` sind erzeugt.
  - Run: `cd app && npm test && npm run lint && npm run format:check && npm run typecheck && npm run build` → alles grün.
  - Run: `cargo clippy --workspace --all-targets -- -D warnings` → keine Warnungen.
  - Run: `cd app && npm run tauri build -- --bundles deb,appimage` → `.deb` und `.AppImage` unter `$CARGO_TARGET_DIR/release/bundle/`.
  - Run: `cargo tauri dev` im DevContainer. Unter http://localhost:6080 (noVNC) zeigt das Fenster die Datei. Ein Eintrag landet in der Datei.
  - Optionaler Cross-Check: `cargo xwin clippy --target x86_64-pc-windows-msvc -p rs-timelog`.

- [ ] **Schritt 7: Committen**
  `git add -A && git commit -m "feat(app): Tauri app with day view and entry input"`

---

### Aufgabe 10: Erster Start

**Files:**
- Create: `app/src-tauri/src/first_start.rs`, `app/src-tauri/src/gtimelog_env.rs`, `app/src/components/FirstStart.tsx`
- Modify: `app/src-tauri/src/{lib.rs,commands.rs,dto.rs,state.rs}`, `app/src/{App.tsx,api.ts}`
- Test: Unit-Tests in `first_start.rs`, `app/src/components/FirstStart.test.tsx`

**Interfaces:**
- Consumes: `known_log_locations`, `default_new_log_path`, `gtimelog_dirs`, `RC_FILE_NAME`, `parse_gtimelogrc`, `parse_gsettings`, `GtimelogValues::apply_to`, `settings_store`, `create_log_file`
- Produces:
  - `gtimelog_env::read_gsettings() -> Option<GtimelogValues>`
    - Startet `gsettings list-keys org.gtimelog`. Schlägt das fehl oder fehlt das Programm, kommt `None`.
    - Sonst wird jeder Schlüssel mit `gsettings get org.gtimelog <key>` gelesen.
    - Gelesen wird nur, nie geschrieben.
  - `first_start::detect_import(gsettings: Option<GtimelogValues>, rc_path: &Path, read: &dyn Fn(&Path) -> Option<String>) -> (ImportSource, GtimelogValues)`
    - Reihenfolge: GSettings, dann `gtimelogrc`, dann die Standardwerte.
    - `pub enum ImportSource { GSettings, Gtimelogrc(PathBuf), Defaults }`
  - `first_start::first_start_info(candidates: &[PathBuf], exists: &dyn Fn(&Path) -> bool, default_new: PathBuf, source: ImportSource, applied: Vec<&'static str>, preview: &Settings) -> FirstStartInfo`
  - **DTOs:**

```
StartupState = { kind: "firstStart", info: FirstStartInfo } | { kind: "ready" }
FirstStartInfo { candidates: string[] /*nur existierende*/, defaultNewPath: string, importSource: "gsettings" | "gtimelogrc" | "defaults",
                 importPath: string | null, importedKeys: string[], hours: number, officeHours: number, virtualMidnight: string }
FirstStartChoice = { kind: "useExisting", path: string } | { kind: "createNew", path: string }
```

  - `first_start::startup_state_for(load: &SettingsLoad) -> StartupKind` mit `pub enum StartupKind { FirstStart, Ready }`. `FirstStart` gibt es **nur** bei `SettingsLoad::Missing`.
  - `api.ts`: `getStartupState(): Promise<StartupState>`, `completeFirstStart(choice: FirstStartChoice): Promise<void>`
  - **Befehle:**
    - `get_startup_state() -> StartupState`, aufgebaut über `startup_state_for` und `first_start_info`.
    - `complete_first_start(choice: FirstStartChoice) -> Result<(), CommandError>`:
      - Bei `createNew` wird `create_log_file` aufgerufen. Gibt es die Datei schon, wird sie einfach benutzt, ohne Fehler.
      - Danach werden die übernommenen Werte und `log_file` gespeichert. Die Einstellungsdatei wird **nur hier** gespeichert.

- [ ] **Schritt 1: Failing Tests in Rust**
  - `detect_import`:
    - Mit `Some(gsettings)` ist die Quelle `GSettings`.
    - Bei `None` und einer vorhandenen rc-Datei ist die Quelle `Gtimelogrc(path)`, mit den Werten aus der Datei.
    - Bei `None` ohne Datei ist die Quelle `Defaults`, mit leeren Werten.
  - `first_start_info`: Nur existierende Kandidaten erscheinen, in der gegebenen Reihenfolge. `importedKeys` entspricht `applied`.
  - `invalid_settings_is_not_first_start`: `startup_state_for(&SettingsLoad::Invalid(..))` ergibt `Ready`, `Missing` ergibt `FirstStart`, `Loaded` ergibt `Ready`.

- [ ] **Schritt 2: Failing Tests im Frontend** (`FirstStart.test.tsx`, `api` gemockt)
  - Mit Kandidaten ist der erste vorausgewählt. „Continue“ ruft `completeFirstStart({kind: "useExisting", path})` auf.
  - Ohne Kandidaten ist „Create new file at <defaultNewPath>“ vorausgewählt.
  - „Choose other file…“ ruft den Dateidialog auf, gemockt über `@tauri-apps/plugin-dialog`. Der gewählte Pfad wird als `useExisting` übergeben.
  - Die Herkunft der Einstellungen wird angezeigt, zum Beispiel `Settings taken from gtimelog (GSettings): hours, virtual-midnight` oder `No gtimelog settings found – using defaults`.

- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p rs-timelog` und `cd app && npm test`. Expected: FAIL.

- [ ] **Schritt 4: Implementieren**
  - `App.tsx` fragt beim Start `getStartupState()` ab und zeigt `FirstStart` oder `MainWindow`.
  - `known_log_locations` und `gtimelog_dirs` bekommen ihre `Env` aus `std::env::var_os`, `dirs::home_dir()` und `Path::is_dir`.
  - Auf allen Systemen wird erst GSettings versucht, dann `gtimelog_dirs(..).config_dir/gtimelogrc`.

- [ ] **Schritt 5: Tests ausführen, sie laufen durch, dann manuell prüfen**
  - Run: `cargo test -p rs-timelog && cd app && npm test` → PASS.
  - Manuell im DevContainer:
    1. Die Einstellungsdatei löschen und eine `~/.local/share/gtimelog/timelog.txt` anlegen.
    2. `cargo tauri dev` starten. Die Datei wird vorgeschlagen.
    3. Weiter klicken. Die Einstellungsdatei entsteht, und das Hauptfenster zeigt die Datei.

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(app): first start with log file detection and gtimelog settings import"`

---

### Aufgabe 11: Live-Aktualisierung und Editor

**Files:**
- Create: `app/src-tauri/src/watch.rs`
- Modify: `app/src-tauri/src/{lib.rs,commands.rs,state.rs}`, `app/src/components/MainWindow.tsx`, `app/src/api.ts`
- Test: `app/src-tauri/src/watch.rs` (Integrationstest mit Temp-Verzeichnis), `app/src/components/MainWindow.test.tsx` (erweitert)

**Interfaces:**
- Produces:
  - `watch::watch_log(path: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<LogWatcher>`
    - Überwacht den **Elternordner** nicht-rekursiv mit `notify-debouncer-mini` und 250 ms Entprellung.
    - `on_change` wird nur bei Ereignissen aufgerufen, deren Dateiname gleich dem Dateinamen der Logdatei ist.
    - Wird `LogWatcher` gedroppt, endet die Überwachung.
  - Ereignis `log-changed` ohne Nutzdaten, gesendet über `app.emit`
  - Befehl `open_in_editor() -> Result<(), CommandError>`: `tauri_plugin_opener::OpenerExt::opener().open_path(log_path, None::<&str>)`. Fehlt die Datei, kommt `CommandError` vom Typ `io` mit der Meldung `Log file does not exist: PATH`.
  - `api.ts`: `openInEditor(): Promise<void>`

- [ ] **Schritt 1: Failing Tests**
  - `watch.rs`:
    - `notifies_on_append`: Watcher auf `tmp/timelog.txt`, die Datei anhängen. Innerhalb von 3 s kommt mindestens ein Aufruf.
    - `notifies_on_replace_by_rename`: `tmp/.timelog.txt.swp` schreiben und nach `tmp/timelog.txt` umbenennen. Ein Aufruf kommt.
    - `ignores_other_files`: `tmp/other.txt` schreiben. Innerhalb von 1 s kommt kein Aufruf.
  - `MainWindow.test.tsx`:
    - `refetches_on_log_changed`: Der Callback von `onLogChanged` wird ausgelöst. `getDayView` wird erneut mit dem aktuell angezeigten Datum aufgerufen.
    - `refetches_on_focus`: dasselbe mit `onWindowFocus`.
    - Der Knopf „Open in editor“ ruft `openInEditor` auf. Bei einem Fehler erscheint die Meldung.
    - Der Knopf „Reload“ ruft `getDayView` auf.

- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl**
  Run: `cargo test -p rs-timelog watch` und `cd app && npm test`. Expected: FAIL.

- [ ] **Schritt 3: Implementieren**
  - `lib.rs` startet den Watcher nach dem Laden der Einstellungen und nach `complete_first_start`. Bei einem neuen Pfad ersetzt er den alten Watcher.
  - Fehlt der Ordner, gibt es keinen Watcher. Es wird ein Eintrag mit `log::warn` geschrieben, und das Fokus-Neuladen bleibt als Rückfallebene.
  - Das Frontend hört auf `log-changed` und auf Fensterfokus (`getCurrentWindow().onFocusChanged` mit `focused`).

- [ ] **Schritt 4: Tests ausführen, sie laufen durch**
  Run: `cargo test -p rs-timelog && cd app && npm test`. Expected: PASS.

- [ ] **Schritt 5: Manuell prüfen** (DevContainer, noVNC)
  1. `cargo tauri dev` starten.
  2. Im Terminal `echo "$(date '+%F %H:%M'): from shell" >> <logdatei>` ausführen. Der Eintrag erscheint ohne Klick.
  3. „Open in editor“ klicken. Das Standardprogramm öffnet sich, wenn eins eingerichtet ist (`xdg-open`).

- [ ] **Schritt 6: Committen**
  `git add -A && git commit -m "feat(app): reload on file change and focus, open log in editor"`

---

### Aufgabe 12: CI, Pakete, Release und Dependabot

**Files:**
- Create: `.github/workflows/ci.yml`, `.github/dependabot.yml`

**Interfaces:**
- Consumes: `tests/compat/run.sh <cli>`, die npm-Skripte aus Aufgabe 9 und die Bundle-Konfiguration aus Aufgabe 9
- Produces:
  - Artefakte mit diesen Namen (`<v>` ist die Version aus Cargo):
    - `rs-timelog_<v>_amd64.deb`, `rs-timelog_<v>_amd64.AppImage`
    - `rs-timelog_<v>_x64-setup.exe`, `rs-timelog_<v>_x64-portable.exe`
    - `rs-timelog_<v>_universal.dmg`, `rs-timelog_<v>_universal.app.zip`
  - Ein Tag `v<v>` erzeugt ein GitHub-Release mit genau diesen sechs Dateien.

- [ ] **Schritt 1: `ci.yml` schreiben.** Auslöser sind `push` auf `main`, `pull_request` und `push` auf Tags `v*`. Jobs:
  - **`rust`** (Matrix `ubuntu-22.04`, `windows-latest`, `macos-latest`):
    - Unter Linux die apt-Pakete für Tauri installieren: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf`.
    - Dann `npm ci && npm run build` in `app/`, nötig für `generate_context!`.
    - Dann `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` und `cargo test --workspace`.
    - Nur unter Linux zusätzlich `git diff --exit-code app/src/bindings`, damit die Bindings aktuell sind.
  - **`frontend`** (ubuntu): `npm ci`, `lint`, `format:check`, `typecheck` und `test`.
  - **`gtimelog-compat`** (ubuntu): `cargo build -p timelog-cli`, dann `tests/compat/run.sh target/debug/rs-timelog-cli`. Python 3 bringt der Runner mit.
  - **`bundle`** (gleiche Matrix, braucht `rust`, `frontend` und `gtimelog-compat`):
    - **Linux:** `npm run tauri build -- --bundles deb,appimage`
    - **Windows:** `--bundles nsis`, dazu `target/release/rs-timelog.exe` als `…_x64-portable.exe` kopieren.
    - **macOS:** `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, dann `--target universal-apple-darwin --bundles app,dmg`, dazu `ditto -c -k --keepParent rs-timelog.app rs-timelog_<v>_universal.app.zip`.
    - Die Version liest `cargo metadata --no-deps --format-version 1` aus dem Paket `rs-timelog` aus.
    - Alle sechs Dateien werden als Artefakt `rs-timelog-<os>` hochgeladen.
  - **`release`** (nur bei Tags `v*`, braucht `bundle`, `permissions: contents: write`):
    - Prüft, dass der Tag gleich `v<v>` ist. Sonst schlägt der Job fehl.
    - Lädt alle Artefakte herunter und erstellt das Release mit `gh release create "$TAG" --title "rs-timelog $v" --generate-notes <dateien>`.
  - Rust-Caching mit `Swatinem/rust-cache`, Node mit `actions/setup-node` und `cache: npm`.

- [ ] **Schritt 2: `dependabot.yml` schreiben**
  - Wöchentlich für `cargo` (`/`), `npm` (`/app`) und `github-actions` (`/`).
  - Je Ökosystem eine Gruppe für Minor- und Patch-Updates.

- [ ] **Schritt 3: Lokal prüfen**
  - Run: `npx --yes @action-validator/cli .github/workflows/ci.yml` (oder `actionlint`, falls installiert). Expected: keine Fehler.
  - Run: alle Befehle des Jobs `rust` lokal im DevContainer. Expected: grün.

- [ ] **Schritt 4: Committen**
  `git add -A && git commit -m "ci: lint, test, gtimelog compat, bundles for all platforms and tag releases"`

- [ ] **Schritt 5: Übergabe an den Auftraggeber.** Der Auftraggeber muss den ersten Push nach `github.com/sercxanto/rs-timelog` ausdrücklich freigeben. Erst danach läuft die CI. Danach:
  - Alle Jobs sind grün.
  - Die macOS-Artefakte gehen an den Auftraggeber zum Testen. Ein Probe-Tag `v0.1.0` erzeugt ein Release, ebenfalls erst nach Freigabe.

---

### Aufgabe 13: Dokumentation

**Files:**
- Create: `README.md`, `CONTRIBUTING.md`, `AGENTS.md`, `CLAUDE.md`

**Interfaces:**
- Consumes: CLI-Syntax (Aufgabe 6), Artefaktnamen (Aufgabe 12), `tests/compat/run.sh` (Aufgabe 7)

- [ ] **Schritt 1: `README.md` schreiben** (für Nutzer, auf Englisch)
  - Was rs-timelog ist und der Hinweis, dass es kompatibel zu gtimelog ist und dieselbe Datei nutzt.
  - Ein Satz zur Abgrenzung: `rtimelog` nutzt ebenfalls eine `timelog.txt`, aber in einem inkompatiblen Format (`+project @task`).
  - Stand: Etappe 1 und was schon geht.
  - Installation je System anhand der sechs Dateien:
    - **Windows:** SmartScreen, „Weitere Informationen → Trotzdem ausführen“. Die portable Exe braucht WebView2, das bei Windows 11 und aktuellem Windows 10 dabei ist.
    - **macOS:** Seit macOS 15 öffnet man die App über Systemeinstellungen → Datenschutz & Sicherheit → „Trotzdem öffnen“, weil sie unsigniert ist und nur eine Ad-hoc-Signatur hat.
    - **Linux:** `.deb` empfohlen, damit sich die App im Dock anheften lässt. AppImage: `chmod +x`, die Einbindung ins Menü z. B. mit „Gear Lever“.
  - Wo die Logdatei gesucht wird und wie der erste Start abläuft.
  - Summen mit gtimelog abgleichen: `rs-timelog-cli totals --date YYYY-MM-DD`. Die Werte stehen dann neben denen von gtimelog für Tag, Woche und Monat.
  - Lizenz.

- [ ] **Schritt 2: `CONTRIBUTING.md` schreiben** (die einzige Mitwirkenden-Doku, auf Englisch)
  - Aufbau des Repositorys und die Aufgabe jedes Crates
  - Grundregel: im Zweifel wie gtimelog
  - Die Dateiregeln: nur anhängen, frisch lesen, Zeilenende beibehalten, BOM und ungültiges UTF-8 tolerieren, Diagnosen statt Schweigen
  - Clean-Room-Regel für gtimelog (GPL-2)
  - Befehle für Build, Test, Lint, Bindings, Kompatibilitätstest, `cargo tauri dev` mit noVNC und den Windows-Cross-Check
  - Release per Tag
  - Pfade zu Spec und Plänen
- [ ] **Schritt 3: `AGENTS.md` und `CLAUDE.md` schreiben.** Beide enthalten nur `See [CONTRIBUTING.md](CONTRIBUTING.md).` und keine weiteren Inhalte.
- [ ] **Schritt 4: Prüfen.** Jeder Befehl in README und CONTRIBUTING ist einmal lokal ausgeführt und funktioniert, mit Ausnahme der macOS- und Windows-Befehle.
- [ ] **Schritt 5: Committen**
  `git add -A && git commit -m "docs: README for users and single CONTRIBUTING guide"`
