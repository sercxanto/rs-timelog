# Etappe 2 „Eingabe komplett“ – Arbeitsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Ziel:** Am Ende trägt man in rs-timelog so schnell ein wie in gtimelog: mit Vorschlagsliste, Bild↑/Bild↓, Zeitkorrektur (`10:30`, `-15`, `+N`) und einer Fußzeile mit allen Werten. Die App läuft nur einmal, holt beim Nach-vorn-Kommen den Cursor ins Eingabefeld und ist mit Ende-zu-Ende-Tests auf Linux und Windows abgesichert. Dazu kommen die offenen Punkte, die [docs/open-points.md](../../open-points.md) der Etappe 2 zuordnet.

**Architektur:**
- Die Fachlogik kommt in drei neue Module von `timelog-core`: `correction.rs` (Zeitkorrektur), `completion.rs` (Kandidaten, Subsequenz-Suche, Verlauf) und `footer.rs` (Werte der Fußzeile). `append_text` wendet die Zeitkorrektur selbst an. Damit gilt sie für App und CLI gleich und wird immer auf dem frisch gelesenen Stand geprüft.
- Die App hält den zuletzt gelesenen Stand der Logdatei in einem Zwischenspeicher (`LogCache`). Vorschläge, Verlauf und Fußzeile werden je Tastendruck daraus berechnet, ohne die Datei zu lesen. Jedes Lesen für die Tagesansicht erneuert ihn. Angehängt wird weiter nur nach frischem Lesen.
- Die Oberfläche ruft für jede Änderung des Textes die Befehle `get_suggestions` und `get_footer` auf und zeigt die Ergebnisse nur an.

**Tech-Stack:** wie Etappe 1, dazu `tauri-plugin-single-instance` (nur Rust), für die Ende-zu-Ende-Tests `tauri-driver`, WebdriverIO mit Mocha, `WebKitWebDriver` (Linux) und `msedgedriver` (Windows).

**Spec:** [docs/superpowers/specs/2026-11-26-rs-timelog-design.md](../specs/2026-11-26-rs-timelog-design.md), vor allem die Abschnitte 6, 7, 10 und 12, zusammen mit [rs-timelog-briefing.md](../../../rs-timelog-briefing.md), Abschnitt „Fakten zu gtimelog“, Unterabschnitt „Bedienung“. Dazu [CONTRIBUTING.md](../../../CONTRIBUTING.md) mit den Regeln für die Logdatei. Alle drei sind Pflichtlektüre für jede Aufgabe.

## Global Constraints

- **Grundregel:** Im Zweifel verhält sich rs-timelog wie gtimelog 0.12. Abweichungen gibt es nur, wo Spec oder dieser Plan sie nennen (Abschnitt „Planentscheidungen“).
- **Clean Room:** Kein Code und keine Testdaten aus gtimelog. Das Verhalten darf in `timelog.py` und `main.py` von gtimelog 0.12 nachgelesen werden. Dieser Plan beschreibt es bereits in eigenen Worten. gtimelog wird nur im Kompatibilitätstest zur Laufzeit geladen.
- **Logdatei:** Alle Regeln aus CONTRIBUTING, Abschnitt „Rules for the log file“, gelten unverändert. Insbesondere wird sie nur angehängt, und zwar direkt nach frischem Lesen. Der Zwischenspeicher der App wird **nie** zum Anhängen benutzt.
- **Zeit:** „jetzt“ ist die lokale Zeit, Sekunden werden abgeschnitten. Standardwerte: virtuelle Mitternacht 02:00, Woche ab Montag, `hours` 8, `office-hours` 9, höchstens 1000 Kandidaten zur Vervollständigung.
- **Oberfläche:** Sie rechnet nichts, auch keine Datumsarithmetik. Minuten als `H:MM` formatieren ist erlaubt, ebenso Gleichheit von Zeichenketten und das Mitzählen einer Position im Verlauf. Texte bleiben englisch und ohne i18n-Bibliothek (die kommt in Etappe 4).
- **Bindings:** Nach jeder Änderung an `app/src-tauri/src/dto.rs` die Bindings neu erzeugen und mitcommitten. Nach Entfernen oder Umbenennen eines Typs oder Felds: `rm -r app/src/bindings && cargo test -p rs-timelog`.
- **Tauri-Versionen:** Crates `tauri` und `tauri-plugin-*` und die npm-Pakete `@tauri-apps/*` bleiben auf derselben Minor-Version (CONTRIBUTING). `tauri-plugin-single-instance` hat kein npm-Gegenstück.
- **Prüfungen:** Alle Befehle aus CONTRIBUTING, Abschnitt „Build, test and lint“, müssen grün sein, Testausgaben ohne Warnungen. Nach Änderungen an Parsen, Summen oder Anhängen läuft der Kompatibilitätstest.
- **Git:**
  - Gearbeitet wird auf dem Branch `stage-2-input`, abgezweigt von `main`.
  - Commit-Nachrichten auf Englisch im Conventional-Commits-Stil, jede endet mit `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
  - **Kein Push**, kein Pull Request und kein Tag ohne ausdrückliche Freigabe des Auftraggebers.
- **Sprache:** Code, Bezeichner, Kommentare und neue Doku auf Englisch. Testnamen im Frontend in `snake_case` wie in `EntryInput.test.tsx`.

## Planentscheidungen

Diese Punkte legt der Plan fest. Sie weichen von gtimelog ab oder füllen eine Lücke der Spec. Der Auftraggeber sieht sie bei der Abnahme des Plans und kann sie ändern.

1. **Reihenfolge der Vorschläge:** zuletzt benutzte zuerst, höchstens 50 in der Liste. gtimelog zeigt alle passenden in der Reihenfolge der Datei, die ältesten oben. Grund: Die gesuchten Einträge sind fast immer die jüngsten.
2. **Subsequenz:** Jedes getippte Zeichen braucht eine eigene Stelle im Kandidaten. In gtimelog darf dieselbe Stelle mehrfach passen, „ll“ passt dort auf „Mail“. Das Briefing beschreibt die strenge Subsequenz.
3. **Präfix zur Zeitkorrektur:** gtimelog 0.12 behält es beim Vervollständigen nicht (die Suche läuft dort über den ganzen Text). Die Spec verlangt es. Es gilt hier für die Vorschlagsliste **und** für Bild↑/Bild↓, vom Auftraggeber am 2026-11-28 so bestätigt.
4. **Ziffern und Leerraum in der Zeitkorrektur:** nur ASCII-Ziffern, Leerraum nach `char::is_whitespace`. gtimelog nimmt jede Unicode-Ziffer und Pythons Leerraum (auch U+001C bis U+001F). Das passt zu den entsprechenden Abweichungen beim Zeitstempel, die in open-points stehen.
5. **Beim Eintragen** wird das Feld schon mit dem Enter geleert, und man kann sofort weitertippen. Schlägt das Eintragen fehl, kommt der Text zurück, falls das Feld noch leer ist. Hat man inzwischen etwas getippt, bleibt das stehen, und die Fehlermeldung nennt den nicht eingetragenen Text. So ist eindeutig, welcher Text eingetragen wurde, und keine Taste geht verloren (offener Punkt zu `EntryInput`). Vom Auftraggeber am 2026-11-28 so gewählt.
6. **Laufende Zeit:** Liegt der letzte Eintrag von heute in der Zukunft, zählt die Zeit seit ihm als 0 und nicht negativ.
7. **Aktualisierung der Fußzeile:** Die Oberfläche fragt sie bei jeder Textänderung und alle 5 Sekunden neu ab. Die Uhr bleibt dabei in Rust.
8. **Ende-zu-Ende-Tests unter Windows** schreiben in den echten Konfigurationsordner (`%APPDATA%`), weil sich die Known Folders nicht umleiten lassen. Sie laufen deshalb unter Windows nur mit `CI=true`.

## Review Focus

1. **Eine große Logdatei mit Einträgen aus Jahren:** Jeder Tastendruck muss sich verzögerungsfrei anfühlen (Anti-Ziel „Eintragen langsamer als in gtimelog“). Vorschläge und Fußzeile dürfen die Datei nicht je Tastendruck lesen. Test: Aufgabe 7, `suggestions_come_from_the_cache_without_reading_the_file`.
2. **Die Datei ändert sich zwischen Tippen und Enter**, etwa weil gtimelog oder ein Editor einen Eintrag ergänzt. Eine Korrektur `+N` richtet sich dann nach dem frischen letzten Eintrag, nicht nach dem Zwischenspeicher. Test: Aufgabe 1, `correction_uses_fresh_file_content`.
3. **Das Fenster bleibt über Nacht offen.** Nach der virtuellen Mitternacht zeigen Liste und Fußzeile den neuen Tag, ohne Klick. Test: Aufgabe 9, `switches_to_the_new_day_when_the_footer_says_so`.
4. **Umlaute über Tottasten oder eine Eingabemethode**, unter macOS z. B. „ü“ mit Wahl+u. Das Enter, das die Komposition abschließt, trägt nichts ein. Test: Aufgabe 8, `enter_confirming_a_composition_does_not_submit`.
5. **Ein Eintrag mit Zeitstempel in der Zukunft**, etwa ein Tippfehler im Editor. Die Fußzeile zeigt keine negativen Zeiten, und jede Korrektur ist dann ungültig wie in gtimelog. Tests: Aufgabe 4, `running_time_is_never_negative`, und Aufgabe 1, `a_future_entry_makes_every_correction_invalid`.

---

## Dateistruktur

```
crates/timelog-core/src/
  correction.rs     NEU  Zeitkorrektur auswerten, Präfix abtrennen
  completion.rs     NEU  Kandidaten, Subsequenz-Suche, Verlauf für Bild↑/Bild↓
  footer.rs         NEU  Werte der Fußzeile
  append.rs         ÄND  wendet die Zeitkorrektur an
  settings.rs       ÄND  salvage_log_file: mehrzeilige Inline-Tabellen und Arrays
  lib.rs            ÄND  Re-Exporte
crates/timelog-file/src/lib.rs        ÄND  fehlgeschlagenes Schreiben einordnen
crates/timelog-file/tests/file.rs     ÄND
crates/timelog-cli/src/main.rs        ÄND  Hilfetext zu --at
tests/compat/compare.py               ÄND  Zeitkorrekturen gegen gtimelog
app/src-tauri/
  Cargo.toml                          ÄND  tauri-plugin-single-instance
  src/log_cache.rs  NEU  zuletzt gelesener Stand der Logdatei
  src/input.rs      NEU  Befehle get_suggestions, browse_history, get_footer
  src/state.rs  src/commands.rs  src/dto.rs  src/first_start.rs  src/lib.rs   ÄND
app/src/
  api.ts  App.tsx  useDayView.ts  styles.css  testData.ts             ÄND
  useFooter.ts                         NEU
  components/EntryInput.tsx            ÄND  Vorschläge, Verlauf, IME, Einfügen, Fokus
  components/SuggestionList.tsx        NEU
  components/Footer.tsx                NEU
  components/MainWindow.tsx  SettingsWarning.tsx  LogFileNotice.tsx   ÄND
app/e2e/                               NEU  wdio.conf.ts, sandbox.ts, tsconfig.json, specs/main.e2e.ts
app/package.json  app/tsconfig.json  app/eslint.config.js             ÄND
.github/workflows/ci.yml  .devcontainer/Dockerfile                    ÄND
README.md  CONTRIBUTING.md  docs/open-points.md                       ÄND
```

---

### Aufgabe 1: Zeitkorrektur im Core

**Files:**
- Create: `crates/timelog-core/src/correction.rs`
- Modify: `crates/timelog-core/src/append.rs`, `crates/timelog-core/src/lib.rs`, `crates/timelog-cli/src/main.rs` (nur der Hilfetext von `--at`)
- Test: Unit-Tests in `correction.rs` und `append.rs`, `crates/timelog-file/tests/file.rs`

**Interfaces:**
- Consumes: `ParsedLog::{entries, last_entry}`, `virtual_day`, `Window::day`
- Produces (re-exportiert aus `lib.rs`):
  - `pub struct Corrected<'a> { pub text: &'a str, pub timestamp: NaiveDateTime }`
  - `pub fn apply_correction<'a>(log: &ParsedLog, text: &'a str, now: NaiveDateTime, vm: NaiveTime) -> Corrected<'a>`. `text` ist getrimmt, `now` hat keine Sekunden.
  - `pub fn split_correction_prefix(text: &str) -> (&str, &str)` liefert Präfix und Rest. Rein syntaktisch, ohne Gültigkeitsprüfung. Führender Leerraum gehört zum Präfix. Ohne Präfix ist der erste Teil leer.
  - `append_text` behält seine Signatur und schreibt den korrigierten Zeitstempel und Text.

**Regeln** (aus gtimelog in eigenen Worten; Aufgabe 2 prüft sie gegen gtimelog):
- **Absolut:** Der Text beginnt mit zwei ASCII-Ziffern, `:`, zwei ASCII-Ziffern und mindestens einem Leerraumzeichen. Stunde 00–23 und Minute 00–59, sonst ist es keine Korrektur. Zeitpunkt ist der virtuelle heutige Tag (`virtual_day(now, vm)`) zu dieser Uhrzeit. Liegt die Uhrzeit vor der virtuellen Mitternacht, kommt ein Kalendertag dazu.
- **Relativ:** `+` oder `-`, dann eine Folge von 1 bis 3 ASCII-Ziffern ohne führende Null mit dem Wert 1–199, dann mindestens ein Leerraumzeichen. `-N` heißt `now` minus N Minuten. `+N` heißt der letzte Eintrag im Fenster des virtuellen heutigen Tages plus N Minuten. Ohne einen solchen Eintrag ist es keine Korrektur.
- **Gültig** ist ein Zeitpunkt, der nicht nach `now` und nicht vor dem spätesten Eintrag der ganzen Datei liegt. Gleichheit mit beiden ist erlaubt.
- **Gültige Korrektur:** Der Text ist der Rest nach dem Leerraum. **Sonst:** der ganze Text unverändert, Zeitpunkt `now`.
- Weil `text` getrimmt ist und ein Präfix mit Leerraum endet, ist der Rest nie leer.

- [ ] **Schritt 1: Branch anlegen.** `git switch -c stage-2-input`

- [ ] **Schritt 2: Failing Tests in `correction.rs`.** Grundlage ist `LOG = "2026-11-26 08:30: arrived\n2026-11-26 09:15: Mail\n"`, `now` = 2026-11-26 10:00 und `vm` = 02:00. Notiert ist jeweils Eingabe → (Text, Zeitstempel).
  - `absolute_time_sets_the_timestamp`: `"09:30 Review"` → `("Review", 09:30)`
  - `absolute_time_may_equal_now_or_the_last_entry`: `"10:00 a"` → 10:00, `"09:15 a"` → 09:15
  - `absolute_time_in_the_future_or_before_the_last_entry_is_no_correction`: `"10:01 a"` und `"09:14 a"` → unverändert, 10:00
  - `absolute_time_before_virtual_midnight_is_on_the_next_calendar_day`: Letzter Eintrag 2026-11-26 23:50, `now` 2026-11-27 01:40. `"01:30 late"` → 2026-11-27 01:30, `"23:55 x"` → 2026-11-26 23:55.
  - `absolute_time_needs_two_digits_each_and_whitespace`: `"9:30 a"`, `"09:30a"`, `"09:30"`, `"24:00 a"`, `"09:60 a"` → unverändert, 10:00
  - `minus_counts_back_from_now`: `"-15 Mail"` → `("Mail", 09:45)`, `"-45 x"` → 09:15, `"-46 x"` → unverändert
  - `plus_counts_on_from_the_last_entry_of_today`: `"+10 x"` → 09:25, `"+45 x"` → 10:00, `"+46 x"` → unverändert
  - `plus_without_an_entry_today_is_no_correction`: Log nur mit `2026-11-25 17:00: a`, `"+5 x"` → unverändert, 10:00
  - `relative_minutes_go_from_1_to_199`: leeres Log. `"-1 x"` → 09:59, `"-199 x"` → 06:41. Unverändert bleiben `"-200 x"`, `"-0 x"`, `"-05 x"`, `"-1999 x"`, `"+5x"`.
  - `any_whitespace_separates_and_is_removed`: `"09:30\t  Review"` → `"Review"`, `"-15\u{a0}Mail"` → `"Mail"`
  - `a_future_entry_makes_every_correction_invalid`: Log mit `2026-11-26 12:00: later`. `"09:30 a"`, `"-5 a"` und `"+5 a"` → unverändert, 10:00.
  - `splits_off_the_prefix`: `"-15 rev"` → `("-15 ", "rev")`, `"10:30  Mail"` → `("10:30  ", "Mail")`, `"  +5 x"` → `("  +5 ", "x")`, `"rev"` → `("", "rev")`, `"+200 x"` → `("", "+200 x")`, `"99:99 x"` → `("99:99 ", "x")` (syntaktisch ein Präfix)

- [ ] **Schritt 3: Failing Tests in `append.rs`**
  - `appends_the_corrected_entry`: `at_nine(b"2026-11-26 08:30: arrived\n", "08:45 Review")` → `"2026-11-26 08:45: Review\n"`.
  - `correction_decides_the_blank_line`:
    - Log `2026-11-25 17:00: a`, `now` 2026-11-26 09:00, `"08:30 arrived"` → `"\n2026-11-26 08:30: arrived\n"`.
    - Log `2026-11-26 01:50: late` (gehört zum 25.), `now` 2026-11-26 02:05, `"-10 x"` → `"2026-11-26 01:55: x\n"`, also ohne Leerzeile.
  - `invalid_correction_is_entered_as_typed`: `"25:00 Mail"` → `"2026-11-26 09:00: 25:00 Mail\n"`.

- [ ] **Schritt 4: Failing Test in `crates/timelog-file/tests/file.rs`**
  - `correction_uses_fresh_file_content`: Die Datei hat `09:15: Mail`. Von außen wird `2026-11-26 09:40: outside\n` angehängt. Dann `append_entry(path, 10:00, "+10 x", vm)`. Die letzte Zeile ist `2026-11-26 09:50: x`.

- [ ] **Schritt 5: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p timelog-core -p timelog-file`. Expected: Kompilierfehler.

- [ ] **Schritt 6: Implementieren**
  - `correction.rs` nach den Regeln oben. Eine private Funktion erkennt das Präfix und liefert Art, Zahlenwerte und Länge in Bytes. `apply_correction` und `split_correction_prefix` benutzen sie beide.
  - `append_text` ruft nach Trimmen, Prüfen und Abschneiden der Sekunden `apply_correction` auf. Die Leerzeile vor einem neuen Tag richtet sich nach dem korrigierten Zeitstempel.
  - In der CLI heißt es in der Hilfe zu `--at` jetzt: „Current time, from which a time correction at the start of the text counts [default: now, in local time]“.

- [ ] **Schritt 7: Tests ausführen, sie laufen durch.** Run: `cargo test --workspace`. Expected: PASS.

- [ ] **Schritt 8: Committen.** `git commit -am "feat(core): time corrections 10:30, -15 and +N when appending"`, mit dem neuen Modul vorher per `git add`.

---

### Aufgabe 2: Kompatibilitätstest für Zeitkorrekturen

**Files:**
- Modify: `tests/compat/compare.py`

**Interfaces:**
- Consumes: `rs-timelog-cli append --file P --virtual-midnight HH:MM --at "YYYY-MM-DD HH:MM" TEXT` (Aufgabe 1), `TimeLog.parse_correction` und `TimeLog.append` des heruntergeladenen gtimelog
- Produces: einen weiteren Prüfblock, der in `main` nach den Fixtures läuft und in die Zählung der Vergleiche eingeht

- [ ] **Schritt 1: Prüfung schreiben**
  - Ein selbst geschriebenes Log steht als Text in `compare.py`. Es enthält einen Eintrag am Vortag sowie heute 08:30 und 09:15, mit LF und abschließendem Zeilenumbruch, weil gtimelog LF schreibt.
  - Fälle sind Paare aus `now` und Text. Sie decken alle Regeln aus Aufgabe 1 ab, auch die Grenzen: gleich `now`, gleich dem letzten Eintrag, `-199`, `-200`, `+0`, `-05`, `9:30`, `24:00`, Tab als Trenner, `+N` ohne Eintrag heute und eine Uhrzeit vor der virtuellen Mitternacht.
  - Je Fall wird das Log zweimal kopiert, nach A und B:
    - Auf A läuft `rs-timelog-cli append --at NOW TEXT`.
    - Auf B wird gtimelogs `datetime.datetime.now` durch eine Unterklasse ersetzt, die `NOW` liefert. Gesetzt wird sie über das Attribut `datetime` des geladenen Moduls, ein Modulobjekt mit `datetime` als Unterklasse und `date`, `time` und `timedelta` unverändert. Danach wird `TimeLog(B, vm)` geöffnet, `parse_correction(TEXT)` aufgerufen und das Ergebnis mit `append` geschrieben.
    - Verglichen werden die Bytes von A und B: `check(f"correction {TEXT!r} at {NOW}", B, A)`.
  - Jeder Fall läuft für jede der `VIRTUAL_MIDNIGHTS`, die schon in `compare.py` stehen.

- [ ] **Schritt 2: Ausführen.** Run: `cargo build -p timelog-cli && tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"`. Expected: keine fehlgeschlagenen Vergleiche, die Zahl der Vergleiche ist gestiegen. Weicht ein Fall ab, liegt der Fehler in Aufgabe 1, es sei denn, er betrifft Planentscheidung 4.

- [ ] **Schritt 3: Gegenprobe.** In `correction.rs` vorübergehend die Gleichheit mit `now` als ungültig werten. Der Test meldet dann Abweichungen. Danach zurücknehmen.

- [ ] **Schritt 4: Committen.** `git commit -am "test(compat): compare time corrections with gtimelog"`

---

### Aufgabe 3: Vervollständigung und Verlauf im Core

**Files:**
- Create: `crates/timelog-core/src/completion.rs`
- Modify: `crates/timelog-core/src/lib.rs`
- Test: Unit-Tests in `completion.rs`

**Interfaces:**
- Consumes: `ParsedLog::entries` (nach Zeit sortiert, stabil), `split_correction_prefix`
- Produces (re-exportiert):
  - `pub const COMPLETION_LIMIT: usize = 1000`
  - `pub struct Completion` mit privaten Feldern: `candidates: Vec<String>` mit dem zuletzt benutzten zuerst, ohne Doppelte, höchstens `COMPLETION_LIMIT`, und `history: Vec<String>` mit allen Texten in der Reihenfolge der Einträge, Doppelte eingeschlossen
  - `Completion::new(log: &ParsedLog) -> Self`, `Completion::candidates(&self) -> &[String]`
  - `pub struct Suggestion { pub text: String /*Feldinhalt nach der Auswahl*/, pub label: String /*der frühere Eintrag*/ }`
  - `Completion::suggest(&self, typed: &str, limit: usize) -> Vec<Suggestion>`
  - `pub struct HistoryStep { pub position: usize, pub text: Option<String> /*None: das Getippte wiederherstellen*/ }`
  - `Completion::browse_history(&self, typed: &str, position: usize, delta: isize) -> HistoryStep`

**Regeln:**
- Kandidaten sind die ganzen Texte der Einträge mit Tags, auch die mit `***`.
- `suggest` trennt mit `split_correction_prefix` ab. Ist der Rest leer, gibt es nichts.
  - Ein Kandidat passt, wenn die Zeichen des Rests, beide mit `to_lowercase` verglichen, in dieser Reihenfolge und jeweils an einer eigenen, späteren Stelle vorkommen.
  - Die Reihenfolge ist die der Kandidaten, gekürzt auf `limit`. `text` ist Präfix plus Kandidat.
- `browse_history` arbeitet wie gtimelog, nur mit Präfix (Planentscheidung 3):
  - Gefiltert werden die Verlaufstexte, die mit dem Rest beginnen, mit Groß- und Kleinschreibung. Aufeinanderfolgende gleiche Texte zählen einmal.
  - Die neue Position ist `position + delta`, begrenzt auf `0..=Anzahl`.
  - Position 0 ergibt `text: None`. Position k ergibt Präfix plus den k-jüngsten Treffer.

- [ ] **Schritt 1: Failing Tests**
  - `candidates_are_unique_and_most_recent_first`: Texte a, b, a, c → `["c", "a", "b"]`
  - `keeps_the_latest_1000_candidates`: 1001 verschiedene Texte. Es sind 1000, der älteste fehlt.
  - `suggests_by_subsequence_ignoring_case`: Kandidaten `Projekt A: Review`, `Mail`, `Kaffee **`, `Überstunden`. `"pjr"` → `[Projekt A: Review]`, `"MAIL"` → `[Mail]`, `"üb"` → `[Überstunden]`, `"xyz"` → `[]`.
  - `each_typed_character_needs_its_own_place`: `"ll"` passt nicht auf `Mail`, `"aa"` nicht auf `Kaffee **`, `"ff"` passt auf `Kaffee **`.
  - `keeps_a_correction_prefix`: `"-15 mai"` → `[Suggestion { text: "-15 Mail", label: "Mail" }]`
  - `suggests_nothing_without_text_after_the_prefix`: `""` und `"-15 "` → `[]`
  - `suggestions_are_limited`: 10 passende, `limit` 3 → die 3 jüngsten
  - `pages_back_through_entries_starting_with_the_text`: Verlauf Mail, Review, Mail, Mail, Mittag. Getippt `"M"`. Von Position 0 nach +1: Position 1, `Some("Mittag")`. +1: Position 2, `Mail`. +1: bleibt Position 2. −1: Position 1, `Mittag`. −1: Position 0, `None`.
  - `pages_case_sensitively`: `"m"` → Position 0, `None`
  - `pages_with_a_correction_prefix`: `"-15 Mi"` +1 → `Some("-15 Mittag")`
  - `pages_through_nothing_in_an_empty_log`: Position 0, `None`

- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p timelog-core completion`. Expected: Kompilierfehler.
- [ ] **Schritt 3: Implementieren** nach den Regeln oben. Doppelte erkennt ein `HashSet<&str>` beim Rückwärtslauf über die Einträge.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `cargo test -p timelog-core`. Expected: PASS.
- [ ] **Schritt 5: Committen.** `git commit -m "feat(core): completion candidates, subsequence search and history"` (mit `git add` des neuen Moduls)

---

### Aufgabe 4: Fußzeile im Core

**Files:**
- Create: `crates/timelog-core/src/footer.rs`
- Modify: `crates/timelog-core/src/lib.rs`
- Test: Unit-Tests in `footer.rs`

**Interfaces:**
- Consumes: `timed_entries`, `totals`, `Totals`, `Window::{day, week}`, `virtual_day`
- Produces (re-exportiert):
  - `pub struct FooterSettings { pub hours: f64, pub office_hours: f64, pub vm: NaiveTime }`
  - `pub enum TimeLeft { Left { left: TimeDelta, until: NaiveDateTime }, Overtime { overtime: TimeDelta, finished_at: NaiveDateTime } }`
  - `pub enum AtOffice { Left { present: TimeDelta, left: TimeDelta }, Overtime { present: TimeDelta, overtime: TimeDelta } }`
  - `pub struct Footer { pub is_today: bool, pub day: Totals, pub week: Totals, pub week_days: u32, pub per_day: Option<Totals>, pub since_last: Option<TimeDelta>, pub time_left: Option<TimeLeft>, pub at_office: Option<AtOffice> }`
  - `pub fn footer(log: &ParsedLog, date: NaiveDate, now: NaiveDateTime, typed: &str, settings: FooterSettings) -> Footer`

**Regeln** (wie die Fußzeile von gtimelog in der Tagesansicht):
- `now` ohne Sekunden. `is_today` ist wahr, wenn `date == virtual_day(now, vm)`.
- `day` sind die Summen von `Window::day(date)`, `week` die von `Window::week(date)`.
- `week_days` ist die Zahl der virtuellen Tage dieser Woche mit mindestens einem Eintrag. `per_day` ist `week` geteilt durch `week_days`, abgerundet auf ganze Minuten. Bei `week_days == 0` ist es `None`.
- Nur wenn `is_today` gilt, gibt es `since_last`, `time_left` und `at_office`. Sonst sind sie `None`.
  - `since_last` ist `now` minus der letzte Eintrag von heute, mindestens 0 (Planentscheidung 6). Ohne Eintrag heute ist es `None`.
  - Die laufende Zeit ist `since_last` oder 0. Die laufende Arbeitszeit ist dieselbe, aber 0, wenn `typed` `**` enthält.
  - `time_left` gibt es nur bei `hours > 0`. Ziel ist `TimeDelta::microseconds((hours * 3.6e9).round() as i64)`, `rest` ist Ziel minus (`day.work` + laufende Arbeitszeit).
    - Ist `rest` ≥ 0, gilt `Left { left: rest, until: now + rest }`.
    - Sonst gilt `Overtime { overtime: −rest, finished_at: now + rest }`.
  - `at_office` gibt es nur bei `office_hours > 0`. `present` ist `day.work` + `day.slack` + laufende Zeit, ohne Ausnahme für `**`.
    - Ist `present` größer als das Ziel, gilt `Overtime`, sonst `Left`.
- Ignorierte Einträge (`***`) zählen in keiner Summe.

- [ ] **Schritt 1: Failing Tests.** Grundlage ist `SAMPLE` aus `timeline.rs`, hierher kopiert. Am 26.11. sind das 120 min Arbeit und 20 min Pause. Der 25.11. hat 510 min Arbeit, nämlich 17:00 bis 01:30 am 26. Woche: Arbeit 630 und Pause 20 an 2 Tagen.
  - `sums_up_day_and_week`, mit `now` 2026-11-26 11:25:40, `typed ""` und den Standardwerten:
    - `day` (120, 20), `week` (630, 20), `week_days` 2, `per_day` (315, 10)
    - `since_last` 25
    - `time_left == Left { left: 335 min, until: 17:00 }`
    - `at_office == Left { present: 165, left: 375 }`
  - `running_time_does_not_count_as_work_with_two_stars`: `typed "Kaffee **"` → `Left { left: 360, until: 17:25 }`, `present` bleibt 165.
  - `reports_overtime`: `hours` 2 → `Overtime { overtime: 25, finished_at: 11:00 }`. `office_hours` 2 → `AtOffice::Overtime { present: 165, overtime: 45 }`.
  - `zero_goals_hide_their_lines`: `hours` 0 und `office_hours` 0 → beide `None`.
  - `another_day_has_no_running_values`: `date` 25.11. → `is_today` falsch, `day` (510, 0), und `since_last`, `time_left` und `at_office` sind `None`.
  - `today_without_entries`: `now` 2026-11-27 09:00, `date` 27.11. → `since_last` `None`, `Left { left: 480, until: 17:00 }`, `present` 0, `week_days` 2.
  - `empty_week_has_no_average`: `per_day` `None`, `week_days` 0.
  - `running_time_is_never_negative`: zusätzlicher Eintrag `2026-11-26 12:00: later`, `now` 11:25 → `since_last` 0.
  - `fractional_hours`: `hours` 7.5 und ein leerer Tag → `left` 450 min.
  - `today_follows_the_virtual_midnight`: `now` 2026-11-27 01:30, `date` 26.11. → `is_today` wahr.
- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p timelog-core footer`. Expected: Kompilierfehler.
- [ ] **Schritt 3: Implementieren** nach den Regeln oben.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `cargo test -p timelog-core`. Expected: PASS.
- [ ] **Schritt 5: Committen.** `git commit -m "feat(core): footer values with week average, time left and office time"`

---

### Aufgabe 5: Fehlgeschlagenes Schreiben einordnen

Offener Punkt: „After a failed write or sync part of the entry may be in the file; the app only says to check.“

**Files:**
- Modify: `crates/timelog-file/src/lib.rs`
- Test: Unit-Tests in `lib.rs` (für die private Funktion), `crates/timelog-file/tests/file.rs`

**Interfaces:**
- Produces:
  - `AppendFileError` bekommt diese Varianten:
    - `Text(AppendError)` und `Utf16`, beide unverändert
    - `Io(io::Error)`: Lesen oder Öffnen schlug fehl, **nichts** wurde geschrieben
    - `Write { error: io::Error, outcome: WriteOutcome }`
    - `NotSynced(io::Error)`: alles geschrieben, nur `sync_all` schlug fehl
  - `pub enum WriteOutcome { NothingWritten, Partial, Unknown }`
  - `fn classify_failed_write(len_before: u64, after: io::Result<Vec<u8>>, appended: &[u8]) -> WriteOutcome` (privat)
- Die Doku von `append_entry` beschreibt die Varianten.

- [ ] **Schritt 1: Failing Tests**
  - `classify_failed_write`:
    - Lesefehler → `Unknown`
    - gleiche Länge → `NothingWritten`
    - die neuen Bytes sind ein Anfang von `appended` (auch alles davon) → `Partial`
    - andere neue Bytes oder eine kürzere Datei → `Unknown`
  - `file.rs`: `append_into_missing_directory_fails` erwartet jetzt `AppendFileError::Io`.
- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p timelog-file`. Expected: FAIL.
- [ ] **Schritt 3: Implementieren**
  - `len_before` kommt aus `file.metadata()` direkt nach dem Öffnen. Schlägt das fehl, gilt die Länge der zuvor gelesenen Bytes.
  - Schlägt `write_all` fehl, wird die Datei neu gelesen und eingeordnet.
  - Schlägt `sync_all` fehl, kommt `NotSynced`.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `cargo test --workspace`. Expected: PASS. Die App kompiliert noch, weil `append_error` in `commands.rs` ein `_`-Arm vorläufig auf die alte Meldung abbildet. Aufgabe 10 ersetzt ihn.
- [ ] **Schritt 5: Committen.** `git commit -am "feat(file): tell how much of a failed append reached the file"`

---

### Aufgabe 6: `log-file` in mehrzeiligen Inline-Tabellen

Offener Punkt: Bei einer Einstellungsdatei mit Syntaxfehler wird ein `log-file` in einer mehrzeiligen Inline-Tabelle für den Schlüssel der obersten Ebene gehalten.

**Files:**
- Modify: `crates/timelog-core/src/settings.rs` (`salvage_from_lines`, `is_log_file_entry`)
- Test: Unit-Tests in `settings.rs`

**Interfaces:** unverändert, `salvage_log_file(content: &str) -> LogFileEntry`

- [ ] **Schritt 1: Failing Tests.** Jeder Inhalt enthält zusätzlich `hours = \n`, damit das Ganze kein TOML ist.
  - `a_log_file_key_in_an_inline_table_over_several_lines_is_unreadable`: `"x = { a = 1,\nlog-file = '/elsewhere' }\n"` → `Unreadable`
  - `a_log_file_key_in_an_array_over_several_lines_is_unreadable`: `"x = [\n{ log-file = '/elsewhere' },\n]\n"` → `Unreadable`
  - `a_bracket_in_a_comment_does_not_hide_the_entry`: `"# see [docs]\nlog-file = '/mine'\n"` → `Path("/mine")`
  - Die bestehenden Tests bleiben grün.
- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p timelog-core salvage`. Expected: FAIL.
- [ ] **Schritt 3: Implementieren.** Die Zeile ist im Zweifel `Unreadable`, wenn
  - eine frühere Zeile, die kein `#`-Kommentar ist, `[`, `{`, `"""` oder `'''` enthält, oder
  - die Zeile selbst nicht mit dem Schlüssel beginnt, ob nackt oder in Anführungszeichen.
  
  Den Kommentar an `salvage_log_file` entsprechend anpassen.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `cargo test -p timelog-core`. Expected: PASS.
- [ ] **Schritt 5: Committen.** `git commit -am "fix(core): a log-file key inside a multi-line value is not the setting"`

---

### Aufgabe 7: Vorschlagsliste und Verlauf in der App

**Files:**
- Create: `app/src-tauri/src/log_cache.rs`, `app/src-tauri/src/input.rs`, `app/src/components/SuggestionList.tsx`
- Modify: `app/src-tauri/src/{state.rs,commands.rs,dto.rs,lib.rs}`, `app/src/{api.ts,styles.css}`, `app/src/components/EntryInput.tsx`
- Test: Unit-Tests in `log_cache.rs` und `input.rs`, `app/src/components/EntryInput.test.tsx`

**Interfaces:**
- Consumes: `Completion`, `Suggestion`, `HistoryStep` (Aufgabe 3), `read_log`
- Produces:
  - **Rust:**
    - `pub struct LogCache { pub path: PathBuf, pub log: ParsedLog, pub completion: Completion }` und `LogCache::new(path: PathBuf, log: ParsedLog) -> Self`
    - `AppState` bekommt `cache: Mutex<Option<LogCache>>`, dazu `store_log(&self, path: PathBuf, log: ParsedLog)` und `with_log<T>(&self, path: &Path, f: impl FnOnce(&LogCache) -> T) -> io::Result<T>`. Ist kein Stand für `path` gespeichert, liest `with_log` die Datei und speichert sie.
    - Sperrreihenfolge immer zuerst `config`, dann `cache`.
    - `commands::read_view` gibt `(DayView, ParsedLog)` zurück. `get_day_view` und `add_entry` speichern den Stand. Ihr Inhalt wandert in Funktionen, die `&AppState` und `now` nehmen, damit Tests sie aufrufen können.
    - `input.rs`:
      - `pub const SUGGESTION_LIMIT: usize = 50`
      - Befehl `get_suggestions(text: String) -> Result<Vec<SuggestionView>, CommandError>`. Bei `settings.completion == false` ist die Liste leer.
      - Befehl `browse_history(typed: String, position: u32, delta: i32) -> Result<HistoryStepView, CommandError>`
      - Beide sind in `lib.rs` registriert.
  - **DTOs:** `SuggestionView { text: string, label: string }`, `HistoryStepView { position: number, text: string | null }`
  - **TypeScript:**
    - `api.ts`: `getSuggestions(text: string): Promise<SuggestionView[]>`, `browseHistory(typed: string, position: number, delta: number): Promise<HistoryStepView>`
    - `SuggestionList({ id, suggestions, selected, onPick }: { id: string; suggestions: SuggestionView[]; selected: number | null; onPick: (index: number) => void })`. Es ist eine `role="listbox"` mit `aria-label="Suggestions"`, die Optionen haben `id={`${id}-${index}`}` und zeigen `label`.
    - `EntryInput` bekommt die Props `{ onSubmit, onTextChange?: (text: string) => void }`. Das Feld ist `role="combobox"` mit `aria-label="New entry"`, `aria-expanded`, `aria-controls`, `aria-activedescendant` und `aria-autocomplete="list"`.

**Bedienung** (an GTKs Vervollständigung angelehnt):
- Jede Änderung des Textes durch den Nutzer fragt `getSuggestions` ab. Die Liste öffnet sich, wenn es Vorschläge gibt. Nach Auswahl, Escape, Eintragen, Bild↑/Bild↓ und Verlassen des Feldes schließt sie, und sie öffnet sich erst bei der nächsten Änderung durch den Nutzer wieder.
- Antworten zu einem älteren Text werden verworfen, mit einer Anfragenummer wie in `useDayView`.
- Die Pfeiltasten bewegen die Auswahl:
  - ↓ ohne Auswahl wählt den ersten Vorschlag, auf dem letzten bleibt sie stehen.
  - ↑ auf dem ersten geht zurück ins Feld, ohne Auswahl. ↑ ohne Auswahl wählt den letzten.
- Enter:
  - Mit Auswahl übernimmt es `text` ins Feld, setzt den Cursor ans Ende, schließt die Liste und trägt **nicht** ein.
  - Ohne Auswahl trägt es ein.
- Ein Klick auf einen Vorschlag übernimmt ihn. `onMouseDown` mit `preventDefault` hält den Fokus im Feld.
- Bild↑ und Bild↓ verhalten sich so:
  - Bei Position 0 merkt sich das Feld das Getippte als `undo`.
  - Dann ruft es `browseHistory(undo, position, ±1)` auf. Bild↑ ist +1.
  - Bei `text: null` stellt es `undo` wieder her, sonst setzt es den Text und markiert ab `undo.length` bis zum Ende.
  - Jede Änderung durch den Nutzer setzt die Position auf 0.
- Die Liste liegt **über** dem Feld (`position: absolute; bottom: 100%`), höchstens etwa 12 Zeilen hoch, mit Scrollen. Die ausgewählte Zeile ist hervorgehoben und bleibt sichtbar (`scrollIntoView({ block: 'nearest' })`).

- [ ] **Schritt 1: Failing Tests in Rust**
  - `log_cache.rs` und `state.rs`:
    - `suggestions_come_from_the_cache_without_reading_the_file`: Stand speichern, Datei löschen. `with_log` liefert weiter die Kandidaten.
    - `another_log_file_is_read_afresh`
    - `reading_the_day_refreshes_the_cache`: Datei ändern und die Tagesansicht lesen. Der neue Eintrag ist Kandidat.
  - `input.rs`: `no_suggestions_while_completion_is_off`, `suggestions_are_limited_to_50`, `history_steps_are_sent_as_the_user_interface_expects_them` (JSON `{"position":1,"text":"Mail"}`)
- [ ] **Schritt 2: Failing Tests im Frontend** (`EntryInput.test.tsx`, `vi.mock('../api')`). Die bestehenden Tests fragen jetzt `getByRole('combobox', { name: 'New entry' })` ab.
  - `shows_suggestions_while_typing`: `getSuggestions` wird mit `"pa"` aufgerufen, Optionen sind sichtbar.
  - `down_and_enter_take_a_suggestion_without_submitting`: Der Feldinhalt ist der `text` des Vorschlags, `onSubmit` wird nicht aufgerufen, die Liste ist zu.
  - `enter_without_a_selection_submits`
  - `up_from_the_first_suggestion_goes_back_to_the_field`
  - `escape_closes_the_list`
  - `clicking_a_suggestion_takes_it_and_keeps_the_focus`
  - `ignores_suggestions_for_an_older_text`: Zwei Antworten kommen in umgekehrter Reihenfolge, die ältere wird nicht angezeigt.
  - `page_up_and_down_browse_the_history`: Prüft die Aufrufe `("Mi", 0, 1)` und dann `("Mi", 1, 1)`, den Feldinhalt und `selectionStart === 2`. Bild↓ bis Position 0 stellt `"Mi"` wieder her.
  - `typing_resets_the_history_position`
  - `the_list_closes_after_submit_and_on_blur`
  - `reports_text_changes`: `onTextChange` bekommt jeden neuen Text.
- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p rs-timelog` und `(cd app && npm test)`. Expected: FAIL.
- [ ] **Schritt 4: Implementieren** nach den Interfaces und der Bedienung oben. Enter wird ab jetzt in `onKeyDown` behandelt (immer `preventDefault`). `onSubmit` des Formulars bleibt für den Knopf „Add“.
- [ ] **Schritt 5: Tests ausführen, Bindings und Lint prüfen.** Run: `cargo test -p rs-timelog`, dann `(cd app && npm test && npm run lint && npm run format:check && npm run typecheck)` und `cargo clippy --workspace --all-targets -- -D warnings`. Expected: alles grün, neue Dateien in `app/src/bindings`.
- [ ] **Schritt 6: Manuell prüfen** in `cargo tauri dev` mit der Sandbox aus CONTRIBUTING, über noVNC:
  - Tippen zeigt Vorschläge, ↓ und Enter übernehmen einen.
  - `-15 rev` schlägt mit Präfix vor.
  - Bild↑ blättert im Verlauf.
- [ ] **Schritt 7: Committen.** `git add -A && git commit -m "feat(app): suggestion list and history paging in the entry field"`

---

### Aufgabe 8: Eingabefeld robust machen

Offene Punkte: Enter einer Eingabemethode, Einfügen am Rand mit Zeilenumbruch, mehrdeutiges Entfernen des eingetragenen Textes.

**Files:**
- Modify: `app/src/components/EntryInput.tsx`
- Test: `app/src/components/EntryInput.test.tsx`

**Interfaces:** unverändert gegenüber Aufgabe 7

- [ ] **Schritt 1: Failing Tests**
  - `enter_confirming_a_composition_does_not_submit`: `fireEvent.keyDown(field, { key: 'Enter', keyCode: 229 })` und `fireEvent.keyDown(field, { key: 'Enter', isComposing: true })` rufen `onSubmit` nicht auf. Gegenprobe: `{ key: 'Enter', keyCode: 13 }` ruft es auf.
  - `refuses_a_paste_that_would_join_words_across_a_line_break`: Feld `Review`, Cursor am Ende, Einfügen von `"\nMail"` → abgewiesen, das Feld bleibt `Review`, die Meldung zu mehreren Zeilen erscheint.
  - `takes_a_paste_with_a_line_break_at_the_end_of_the_field`: Feld `"Review "`, Einfügen von `"Mail\n"` → nicht abgewiesen.
  - `refuses_a_drop_with_a_line_break_into_a_non_empty_field`
  - `clears_the_field_right_on_enter`: Mit verzögertem `onSubmit` ist das Feld nach `Mail` + Enter sofort leer, noch vor dem Auflösen.
  - `keeps_what_is_typed_while_a_submit_is_pending` (neu gefasst): `Mail` + Enter, dann `Next` tippen, dann auflösen. Das Feld ist `Next`.
  - `puts_the_text_back_when_a_submit_fails`: `Mail` + Enter, ablehnen. Das Feld ist wieder `Mail`, die Meldung ist sichtbar, der Fokus im Feld.
  - `names_the_text_that_was_not_added_when_the_field_has_new_text`: `Mail` + Enter, `Next` tippen, ablehnen. Das Feld bleibt `Next`, die Meldung enthält `message` und die Zeile `Not added: Mail`.
  - `submits_only_once_while_a_submit_is_pending` (angepasst): Während das erste Eintragen läuft, ruft Enter mit `Next` `onSubmit` nicht auf, und `Next` bleibt im Feld.
  - Die Tests `keeps_a_text_replaced_while_a_submit_is_pending` und `keeps_everything_when_a_pending_submit_fails` werden gelöscht. Planentscheidung 5 ersetzt sie.
- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `(cd app && npm test -- EntryInput)`. Expected: FAIL.
- [ ] **Schritt 3: Implementieren**
  - **Enter:** Ist `event.nativeEvent.isComposing` gesetzt oder `event.keyCode === 229`, passiert nichts. WebKit meldet das abschließende Enter nach `compositionend` mit `keyCode` 229.
  - **Einfügen:** abweisen, wenn `(vorher + eingefügt + nachher).trim()` einen Zeilenumbruch enthält. Vorher und nachher ergeben sich aus `selectionStart` und `selectionEnd`.
  - **Ablegen:** abweisen, wenn das Feld nicht leer ist und der Text einen Zeilenumbruch enthält, oder wenn er getrimmt einen enthält.
  - **Eintragen:** Nach der Prüfung auf leeren Text merkt sich das Feld den Text in einer Ref, leert sich (`setText('')`, Liste zu, Verlaufsposition 0) und ruft `onSubmit` auf.
    - Bei Erfolg passiert nichts weiter. Was inzwischen getippt wurde, bleibt.
    - Bei einer Ablehnung, auch der Art `maybeWritten` aus Aufgabe 10: Ist das Feld leer, kommt der gemerkte Text zurück. Sonst bleibt der neue Text, und unter der Meldung steht `Not added: <Text>`.
    - Der Vergleich über `startsWith` entfällt.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `(cd app && npm test && npm run lint && npm run typecheck)`. Expected: PASS.
- [ ] **Schritt 5: Committen.** `git commit -am "fix(app): ignore IME enter, refuse joining pastes, clear the field on enter"`

---

### Aufgabe 9: Fußzeile in der App

Ersetzt die Summen von Etappe 1 und schließt den offenen Punkt „A window showing today does not switch to the new day on its own“.

**Files:**
- Create: `app/src/components/Footer.tsx`, `app/src/useFooter.ts`
- Modify: `app/src-tauri/src/{input.rs,dto.rs,view.rs,commands.rs,lib.rs}`, `app/src/{api.ts,testData.ts,styles.css}`, `app/src/components/MainWindow.tsx`
- Test: Unit-Tests in `input.rs`, `app/src/components/Footer.test.tsx`, `app/src/useFooter.test.ts`, `app/src/components/MainWindow.test.tsx`

**Interfaces:**
- Consumes: `footer`, `FooterSettings` (Aufgabe 4), `AppState::with_log` (Aufgabe 7), `commands::parse_date` (wird `pub(crate)`)
- Produces:
  - Befehl `get_footer(date: String, text: String) -> Result<FooterView, CommandError>`, in `lib.rs` registriert
  - **DTOs:**

```
FooterView { date: string, isToday: boolean, day: TotalsView, week: TotalsView, weekDays: number,
             perDay: TotalsView | null, sinceLastMinutes: number | null,
             timeLeft: TimeLeftView | null, atOffice: AtOfficeView | null }
TimeLeftView = { kind: "left", minutes: number, until: string /*HH:MM*/ }
             | { kind: "overtime", minutes: number, finishedAt: string /*HH:MM*/ }
AtOfficeView = { kind: "left", presentMinutes: number, minutes: number }
             | { kind: "overtime", presentMinutes: number, minutes: number }
```

  - Minuten sind ganze, abgerundete Minuten (`num_minutes`), Uhrzeiten `format_hhmm` ohne Sekunden.
  - `DayView.totals` entfällt. `TotalsView` bleibt.
  - `api.ts`: `getFooter(date: string, text: string): Promise<FooterView>`
  - `useFooter(date: string | undefined, text: string, version: unknown): FooterView | null`
    - Fragt bei jeder Änderung der Argumente und alle 5000 ms ab.
    - Verwirft ältere Antworten.
    - Bei einem Fehler ist das Ergebnis `null`, weil die Tagesansicht Lesefehler schon meldet.
  - `Footer({ footer }: { footer: FooterView })`

**Texte** (Dauern mit `formatMinutes`):

```
Work: 2:00 (10:30 this week, 5:15 per day)          ohne perDay: Work: 2:00 (10:30 this week)
Slacking: 0:20 (0:20 this week, 0:10 per day)
Time left: 5:35 (until 17:00)                        Time left: 0:00 (should have finished at 11:00, 0:25 overtime)
At office: 2:45 (6:15 left)                          At office: 9:30 (0:30 overtime)
```

Dazu steht neben dem Feld `sinceLastMinutes` als `0:25`, mit `aria-label="Time since the last entry"`, wie die Zeitanzeige von gtimelog. Ohne Wert steht dort nichts.

- [ ] **Schritt 1: Failing Tests in Rust** (`input.rs`)
  - `footer_view_is_sent_as_the_user_interface_expects_it`: JSON enthält `"kind":"left"`, `"until":"17:00"` und `perDay` `null` bei leerer Woche.
  - `footer_refuses_what_is_not_a_date`: Meldung wie bei `get_day_view`.
  - `footer_uses_the_settings`: `hours` 0 → `timeLeft` `null`.
- [ ] **Schritt 2: Failing Tests im Frontend**
  - `Footer.test.tsx`: zeigt alle vier Zeilen für heute, die Überstunden-Varianten, für einen anderen Tag nur die ersten zwei Zeilen und ohne `perDay` die kurze Form.
  - `useFooter.test.ts` (mit `vi.useFakeTimers`): `refetches_when_the_text_changes`, `refetches_every_five_seconds`, `ignores_an_older_response`.
  - `MainWindow.test.tsx`:
    - `passes_the_typed_text_to_the_footer`: Tippen von `x **` ruft `getFooter('2026-11-26', 'x **')` auf.
    - `switches_to_the_new_day_when_the_footer_says_so`: Die Ansicht ist heute, `getFooter` liefert dasselbe `date` mit `isToday: false`. Dann wird `getDayView` ohne Datum erneut aufgerufen, aber nur einmal, solange keine neue Fußzeile kommt.
    - `does_not_switch_while_showing_another_day`
    - Der bisherige Test „shows the totals of the day below“ prüft jetzt die Fußzeile.
- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p rs-timelog` und `(cd app && npm test)`. Expected: FAIL.
- [ ] **Schritt 4: Implementieren**
  - `MainWindow` hält den getippten Text über `onTextChange`. `useFooter(view?.date, text, view)` liefert die Fußzeile.
  - Für den Tageswechsel gilt `useEffect`: Wenn `view?.isToday && footer?.date === view.date && !footer.isToday`, dann `reload()`.
  - Danach die Bindings frisch erzeugen, weil ein Feld entfällt.
- [ ] **Schritt 5: Tests ausführen, sie laufen durch.** Dieselben Befehle wie in Aufgabe 7, Schritt 5. Expected: grün.
- [ ] **Schritt 6: Manuell prüfen** (noVNC):
  - Die Fußzeile zählt mit, `**` im Feld ändert „Time left“.
  - Mit `virtual-midnight` eine Minute in der Zukunft in `settings.toml` springt die Ansicht nach Ablauf von selbst auf den neuen Tag.
- [ ] **Schritt 7: Committen.** `git add -A && git commit -m "feat(app): full footer with week, time left and office time"`

---

### Aufgabe 10: Fehler beim Eintragen und Zustand der Einstellungen

Offene Punkte:
- Anhängen gelingt, aber das Lesen danach schlägt fehl.
- Der Text nach einem fehlgeschlagenen Schreiben ist unklar.
- Der Hinweis zu den Einstellungen fehlt, wenn das erste Lesen scheitert.

**Files:**
- Modify: `app/src-tauri/src/{commands.rs,dto.rs,first_start.rs}`, `app/src/{App.tsx,useDayView.ts,api.ts,testData.ts}`, `app/src/components/{MainWindow.tsx,SettingsWarning.tsx,LogFileNotice.tsx}`
- Test: Unit-Tests in `commands.rs` und `first_start.rs`, `App.test.tsx`, `useDayView.test.ts`, `MainWindow.test.tsx`

**Interfaces:**
- Consumes: `AppendFileError::{Io, Write, NotSynced}`, `WriteOutcome` (Aufgabe 5)
- Produces:
  - `add_entry(text) -> Result<AddEntryResult, CommandError>` mit `AddEntryResult { view: DayView | null, problem: string | null }`
  - `add_entry_at(…, read: impl Fn(&Path) -> io::Result<ParsedLog>)`: Das Lesen nach dem Anhängen ist austauschbar, damit Tests einen Fehler einspeisen können.
  - `CommandErrorKind` bekommt `maybeWritten`.
  - `StartupState::Ready { settings: SettingsStatusView }` mit `SettingsStatusView { error: string | null, addingDisabled: boolean, logPath: string }`
  - `DayView.settingsError` und `DayView.addingDisabled` entfallen.
  - `MainWindow({ settings }: { settings: SettingsStatusView })`, `SettingsWarning({ status })`, `LogFileNotice({ view, addingDisabled })`
  - `api.addEntry(text): Promise<AddEntryResult>`

**Meldungen:**

| Fall | Ergebnis |
|---|---|
| `Io` oder `Write { NothingWritten }` | `Err(io)`: `Could not save the entry to P: E. Nothing was written, so you can try again.` |
| `Write { Partial \| Unknown }` | `Err(maybeWritten)`: `Could not save the entry to P: E. Part of it may be in the file now: look at its end before trying again.` |
| `NotSynced` | `Ok`, mit Ansicht. `problem`: `The entry was added to P, but the system could not confirm that it is safely on disk: E` |
| Anhängen gelungen, Lesen danach gescheitert | `Ok`, `view: null`. `problem`: `The entry was added, but P could not be read again: E` |

- [ ] **Schritt 1: Failing Tests in Rust**
  - `append_error` bildet jede Variante auf Art und Meldung aus der Tabelle ab.
  - `an_entry_that_was_added_but_not_read_again_is_reported_as_added`: Der Leser schlägt fehl. Das Ergebnis ist `Ok` mit `view: None`, `problem` beginnt mit `The entry was added`, und die Datei enthält die Zeile.
  - `first_start.rs`: `Ready` trägt `settings.error`, `addingDisabled` und `logPath` aus der `Config`. JSON: `{"kind":"ready","settings":{…}}`.
  - Die Tests, die `view.settings_error` oder `view.adding_disabled` nutzen, prüfen jetzt den Startzustand.
- [ ] **Schritt 2: Failing Tests im Frontend**
  - `useDayView.test.ts`: `clears_and_reports_when_the_entry_was_added_but_not_read_again`. `add` löst sich auf, `error` ist `problem`, und die bisherige Ansicht bleibt.
  - `MainWindow.test.tsx`: `shows_the_settings_warning_also_when_the_day_cannot_be_read`. `getDayView` schlägt fehl, Warnung und Fehler sind beide sichtbar.
  - `App.test.tsx`: Nach dem ersten Start fragt `App` `getStartupState` erneut ab und gibt `settings` an `MainWindow` weiter.
- [ ] **Schritt 3: Tests ausführen, sie schlagen fehl.** Run: `cargo test -p rs-timelog` und `(cd app && npm test)`. Expected: FAIL.
- [ ] **Schritt 4: Implementieren**
  - Den vorläufigen `_`-Arm aus Aufgabe 5 entfernen.
  - `useDayView.add` gibt nach `apply(view)` das `problem` als `error` weiter. Ohne `view` setzt es nur den Fehler.
  - Bindings frisch erzeugen.
- [ ] **Schritt 5: Tests ausführen, sie laufen durch.** Wie in Aufgabe 7, Schritt 5.
- [ ] **Schritt 6: Committen.** `git add -A && git commit -m "fix(app): say what reached the log file and keep settings warnings visible"`

---

### Aufgabe 11: Eine Instanz, Fokus und Ereignisse

Offene Punkte:
- Nach einem Klick auf einen Knopf der Kopfleiste kommt der Cursor nicht ins Feld zurück.
- In `MainWindow` sind abgelehnte `listen`-Aufrufe nicht abgefangen, und eine Änderung zwischen erstem Laden und Anmeldung geht verloren.

**Files:**
- Modify: `app/src-tauri/Cargo.toml`, `Cargo.lock`, `app/src-tauri/src/lib.rs`, `app/src/components/{MainWindow.tsx,EntryInput.tsx}`
- Test: `app/src/components/MainWindow.test.tsx`, `app/src/components/EntryInput.test.tsx`

**Interfaces:**
- Produces:
  - `lib.rs`:
    - `tauri_plugin_single_instance::init(|app, _args, _cwd| focus_main_window(app))` wird als **erstes** Plugin registriert.
    - `fn focus_main_window(app: &AppHandle)` holt sich das Fenster `main` und ruft `unminimize`, `show` und `set_focus` auf. Fehler gehen an `log::warn!`.
  - `EntryInput` nimmt eine `ref?: Ref<EntryInputHandle>` (React 19, `useImperativeHandle`), mit `export interface EntryInputHandle { focus(): void }`.
  - `MainWindow` ruft beim Fokusereignis des Fensters `reload()` **und** `input.focus()` auf.

- [ ] **Schritt 1: Failing Tests im Frontend**
  - `focuses_the_entry_field_when_the_window_gets_the_focus`: Der Fokus liegt vorher auf einem Knopf. Das Fokusereignis über `trigger(onWindowFocus)` legt `document.activeElement` auf das Feld.
  - `header_buttons_leave_the_focus_in_the_entry_field`: `user.click` auf „Previous day“, „Today“, „Reload“ und „Open in editor“. Der Fokus bleibt im Feld.
  - `reads_the_day_again_once_listening_has_started`: `onLogChanged` und `onWindowFocus` lösen sich verzögert auf. `getDayView` wird zuerst einmal aufgerufen, nach dem Auflösen beider ein zweites Mal.
  - `says_when_changes_cannot_be_noticed`: `onLogChanged` wird abgelehnt. Es erscheint `role="alert"` mit `Changes of the log file are not noticed by themselves: <Meldung>. Use Reload.`, ohne unbehandelte Ablehnung (Vitest schlägt sonst fehl).
- [ ] **Schritt 2: Tests ausführen, sie schlagen fehl.** Run: `(cd app && npm test)`. Expected: FAIL.
- [ ] **Schritt 3: Implementieren**
  - Die Knöpfe der Kopfleiste bekommen `onMouseDown={(e) => e.preventDefault()}`. Mit der Tastatur bleiben sie erreichbar.
  - Das Anmelden in `MainWindow` erweitert `Promise.allSettled(listening)`. Danach kommt ein `reload()`. Abgelehnte Anmeldungen landen als Meldung in einem eigenen State.
  - Crate `tauri-plugin-single-instance = "2"` ergänzen.
- [ ] **Schritt 4: Tests ausführen, sie laufen durch.** Run: `(cd app && npm test && npm run lint && npm run typecheck)`, `cargo clippy --workspace --all-targets -- -D warnings`, optional `cargo xwin clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings`. Expected: grün.
- [ ] **Schritt 5: Manuell prüfen** (noVNC):
  1. App starten, minimieren, ein zweites `cargo tauri dev` bzw. das Binary erneut starten. Der zweite Prozess endet, das Fenster kommt nach vorn, und der Cursor steht im Feld.
  2. Ohne Session-Bus prüfen (`env -u DBUS_SESSION_BUS_ADDRESS`): Die App startet trotzdem. Falls nicht, das Ergebnis in open-points festhalten und den Auftraggeber fragen.
- [ ] **Schritt 6: Committen.** `git add -A && git commit -m "feat(app): single instance, focus on the entry field, robust event wiring"`

---

### Aufgabe 12: Ende-zu-Ende-Tests und CI

**Files:**
- Create: `app/e2e/wdio.conf.ts`, `app/e2e/sandbox.ts`, `app/e2e/tsconfig.json`, `app/e2e/specs/main.e2e.ts`
- Modify: `app/package.json`, `app/package-lock.json`, `app/tsconfig.json` (Referenz auf `e2e`), `app/eslint.config.js` (Node-Globals für `e2e/**`), `.github/workflows/ci.yml`, `.devcontainer/Dockerfile`

**Interfaces:**
- Consumes: das Debug-Binary von `npm run tauri build -- --debug --no-bundle`, also `${CARGO_TARGET_DIR:-../target}/debug/rs-timelog` (unter Windows mit `.exe`), die Rollen und Namen der Oberfläche (`combobox` „New entry“, `listbox` „Suggestions“, `table` „Entries“)
- Produces:
  - npm-Skript `"e2e": "wdio run e2e/wdio.conf.ts"`
  - CI-Job `e2e`. `bundle.needs` enthält ihn.

**Sandbox** (`sandbox.ts`, aufgerufen in `beforeSession`, für jede Spec-Datei neu):
- Unter macOS bricht der Lauf ab: Für WKWebView gibt es keinen Treiber. Unter Windows bricht er ohne `CI=true` ab (Planentscheidung 8).
- Ein Temp-Ordner bekommt `timelog.txt` mit `arrived` vor 60 Minuten und `Projekt Alpha: Review` vor 30 Minuten.
- Die Einstellungsdatei wird so angelegt:
  - Linux: `$XDG_CONFIG_HOME/io.github.sercxanto.rs-timelog/settings.toml`, wobei `XDG_CONFIG_HOME`, `XDG_DATA_HOME` und `HOME` auf den Temp-Ordner zeigen und `GTIMELOG_HOME` entfernt ist.
  - Windows: `%APPDATA%\io.github.sercxanto.rs-timelog\settings.toml`.
- Inhalt: `log-file = '<pfad>'` als Literal-String und `virtual-midnight = "HH:00"` mit HH = (aktuelle Stunde + 12) mod 24, damit der Test nie über eine Tagesgrenze läuft.
- Die Umgebung wird gesetzt, **bevor** `tauri-driver` startet. Der Pfad der Logdatei steht für die Specs in `process.env.RS_TIMELOG_E2E_LOG`.

**`wdio.conf.ts`:** Mocha, ein Worker, Capability `'tauri:options': { application }`, `hostname` 127.0.0.1, Port 4444. `beforeSession` startet `tauri-driver` (`~/.cargo/bin/tauri-driver` oder aus `PATH`), `afterSession` beendet ihn.

- [ ] **Schritt 1: Tests schreiben** (`main.e2e.ts`)
  - `shows_the_entries_of_today`: Die Tabelle „Entries“ enthält `Projekt Alpha: Review`.
  - `adds_an_entry_on_enter`: `e2e: added` + Enter. Die letzte Zeile der Datei endet auf `: e2e: added`, die Tabelle zeigt sie.
  - `completes_an_earlier_entry`: `pa rev` tippen, die Option `Projekt Alpha: Review` ist sichtbar. ↓, Enter, Enter → die letzte Zeile endet auf `: Projekt Alpha: Review`.
  - `corrects_the_time`: `-5 e2e corrected` + Enter. Die Uhrzeit der letzten Zeile liegt höchstens eine Minute neben jetzt minus 5 Minuten, der Text ist `e2e corrected`.
  - `reads_the_file_again_after_an_outside_change`: `fs.appendFileSync` mit einer Zeile `… : from outside`. Innerhalb von 5 s erscheint sie, ohne Interaktion.
  - `a_second_start_brings_back_the_first_window`: Das Binary noch einmal mit `spawnSync` starten, mit `timeout` 15000. Es endet mit Status 0, und danach antwortet die Sitzung noch (`browser.getTitle()` ist `rs-timelog`).
- [ ] **Schritt 2: Lokal ausführen** im DevContainer:
  - Einmalig `sudo apt-get install -y webkit2gtk-driver` und `cargo install tauri-driver --locked`.
  - Dann `(cd app && npm run tauri build -- --debug --no-bundle && npm run e2e)`.
  - Expected: 6 passing. Gegenprobe: In `EntryInput` vorübergehend die Vorschläge abschalten, dann schlägt `completes_an_earlier_entry` fehl. Danach zurücknehmen.
- [ ] **Schritt 3: CI-Job `e2e`** in `ci.yml`, Matrix `ubuntu-22.04` und `windows-latest`, `fail-fast: false`:
  1. Checkout, `setup-node` (26, npm-Cache) und Rust-Toolchain wie im Job `rust`, dazu `Swatinem/rust-cache@v2`.
  2. **Linux:** `$LINUX_PACKAGES webkit2gtk-driver xvfb` installieren.
  3. `cargo install tauri-driver --locked --version <aktuelle 2.x von crates.io>`
  4. **Windows:** `msedgedriver` passend zur WebView2-Version herunterladen. Die Version steht in der Registry unter `HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` als `pv`. Die Datei kommt von `https://msedgedriver.microsoft.com/<pv>/edgedriver_win64.zip` und wird entpackt. Ihr Ordner kommt in `$GITHUB_PATH`. Kein fremdes Installationswerkzeug.
  5. `npm ci` und `npm run tauri build -- --debug --no-bundle` in `app/`.
  6. **Linux:** `dbus-run-session -- xvfb-run -a npm run e2e` (die einzelne Instanz braucht einen Session-Bus). **Windows:** `npm run e2e`.
  
  Prüfung: `npx --yes @action-validator/cli .github/workflows/ci.yml` ohne Fehler.
- [ ] **Schritt 4: DevContainer.**
  - Das `Dockerfile` bekommt `webkit2gtk-driver` bei den apt-Paketen und `tauri-driver@${TAURI_DRIVER_VERSION}` beim `cargo install`.
  - Die deutschen Kommentare in `.devcontainer/` werden dabei ins Englische übersetzt, ein offener Punkt.
  - Den Container baut der Auftraggeber selbst neu, das gehört nicht zur Aufgabe.
- [ ] **Schritt 5: Prüfen.** Run: `(cd app && npm run lint && npm run format:check && npm run typecheck && npm test)`. Expected: grün, Vitest findet keine `*.e2e.ts`.
- [ ] **Schritt 6: Committen.** `git add -A && git commit -m "test(e2e): end-to-end tests with tauri-driver on Linux and Windows"`

---

### Aufgabe 13: Doku, offene Punkte und Übergabe

**Files:**
- Modify: `README.md`, `CONTRIBUTING.md`, `docs/open-points.md`

- [ ] **Schritt 1: README** (für Nutzer)
  - Stand: Etappe 2.
  - Neuer Abschnitt zum Eintragen:
    - Zeitkorrektur mit Beispielen und den Grenzen: nicht in der Zukunft, nicht vor dem letzten Eintrag, `+N` und `-N` mit N von 1 bis 199, sonst wird der Text unverändert eingetragen.
    - Vorschlagsliste mit ↓, ↑, Enter und Escape, Bild↑/Bild↓.
    - Die Werte der Fußzeile und die Einstellungen `hours`, `office-hours` und `completion`.
  - Neuer Abschnitt „Differences from gtimelog“ mit den Planentscheidungen 1 bis 4 und 6.
  - Unter „Known limitations“ entfällt der Tageswechsel. Die Zeile zu Fehlern beim Eintragen beschreibt jetzt die Meldungen aus Aufgabe 10.
  - Die App läuft nur einmal: Ein zweiter Start holt das Fenster nach vorn.
- [ ] **Schritt 2: CONTRIBUTING**
  - In der Tabelle „Repository layout“ kommt `app/e2e` dazu.
  - Neuer Abschnitt „End-to-end tests“ mit den Befehlen aus Aufgabe 12, Schritt 2, dem Hinweis auf Windows mit `CI=true` und darauf, dass macOS nicht unterstützt ist.
  - In „Rules for the log file“ ein Satz: Der Zwischenspeicher der App dient nur zur Anzeige.
- [ ] **Schritt 3: `docs/open-points.md`**
  - Den Abschnitt „Stage 2: input“ löschen, ebenso den kleinen Punkt zu den deutschen Kommentaren in `.devcontainer/`.
  - Die Überschrift wird „Open points after stage 2“, mit dem neuen Datum.
  - Neu aufnehmen, was offen bleibt:
    - Tastenkürzel von gtimelog, etwa Alt+←/→
    - die Abweichungen nach Planentscheidung 4
    - die Ergebnisse von Aufgabe 11, Schritt 5
    - die E2E-Tests unter Windows außerhalb der CI
- [ ] **Schritt 4: Schlussprüfung**
  - Alle Befehle aus CONTRIBUTING, Abschnitt „Build, test and lint“, dazu der Kompatibilitätstest und `npm run e2e` im DevContainer.
  - `cargo xwin test --workspace --no-run --target x86_64-pc-windows-msvc`.
  - Expected: alles grün, ohne Warnungen.
- [ ] **Schritt 5: Committen.** `git commit -am "docs: stage 2 in README, CONTRIBUTING and open points"`
- [ ] **Schritt 6: Übergabe an den Auftraggeber.** Die Etappe endet erst mit den Testversionen aus der CI.
  - Der Auftraggeber gibt Push und Pull Request ausdrücklich frei. Bis dahin passiert nichts davon.
  - Danach muss die CI grün sein, auch der neue Job `e2e`.
  - Der Auftraggeber testet die macOS-Artefakte: Eintragen mit Vervollständigung, Zeitkorrektur, Fußzeile, zweiter Start aus dem Dock, Umlaute mit Wahl+u.
