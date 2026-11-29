# Etappe 3 „Ansichten und Berichte“ – Arbeitsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Ziel.** Im Hauptfenster lassen sich Einträge für Tag, Woche und Monat ansehen, gruppieren und durchsuchen. Berichte für diese Zeiträume und einen frei gewählten Datumsbereich lassen sich als Text ansehen, kopieren und speichern.

**Architektur.** `timelog-core` berechnet virtuelle Zeiträume, Dauern, Gruppierungen, Suchergebnisse und Berichtstexte. Tauri verbindet diese Logik mit den Einstellungen, dem vorhandenen `LogCache` und den Systemfunktionen. React zeigt die von Rust gelieferten Daten an und verwaltet die Auswahl im Fenster.

**Tech-Stack.** Rust mit `chrono`, Tauri 2, React und TypeScript, `ts-rs`, Vitest und die vorhandenen WebdriverIO-Tests. Für die Zwischenablage kommt das Rust-Plugin `tauri-plugin-clipboard-manager` hinzu. Für den Speicherdialog und die temporäre Datei genügen `tauri-plugin-dialog` und `tempfile`, die bereits vorhanden sind.

**Entwurf.** Maßgeblich sind [Abschnitte 7–10 und 12 des V1-Entwurfs](../specs/2026-11-26-rs-timelog-design.md#7-hauptfenster-und-bedienung), das [Briefing](../../../rs-timelog-briefing.md), [CONTRIBUTING.md](../../../CONTRIBUTING.md) und die [offenen Punkte](../../open-points.md).

## Rahmenbedingungen

- gtimelog 0.12 ist die Referenz. Verwende eigene Implementierungen und eigene Testdaten. Die lokal im ignorierten Kompatibilitätscache vorhandene Referenz dient zum Abgleich des Verhaltens.
- Einträge enden zur gespeicherten lokalen Uhrzeit. Der erste Eintrag jedes virtuellen Tages hat Dauer 0. Standard ist 02:00 als virtuelle Mitternacht. Die Woche beginnt am Montag. `**` steht für Pause, `***` zählt weder als Arbeit noch als Pause.
- `timelog-file` bleibt für den Zugriff auf die Logdatei zuständig. Einträge werden direkt vor dem Anhängen auf Grundlage der frisch gelesenen Datei berechnet. Der Cache dient ausschließlich der Anzeige.
- Rust berechnet auch Datumsüberschriften, Suchsummen und Durchschnittswerte. React darf Minuten als `H:MM` darstellen. UI-Texte und Berichtstexte sind in dieser Etappe Englisch. Berichtsdaten und Berichtsausgabe bleiben getrennt, damit Etappe 4 die festen Texte lokalisieren kann.
- Verwende die gepinnten Werkzeuge über `mise`. Änderungen an `dto.rs` erzeugen über `cargo test -p rs-timelog` neue Bindings. Entfernte Typen hinterlassen keine Dateien im Binding-Verzeichnis. Code, Kommentare und Benutzerdokumentation sind Englisch. Commits folgen Conventional Commits.

## Planentscheidungen

- **Reihenfolge.** Zuerst Hauptfenster und Suche, dann Berichte. CSV bleibt für später. Der Abgleich mit der echten `timelog.txt` ist ein separater Abnahmepunkt, den der Auftraggeber für den 30. November vorgesehen hat. Für die Entwicklung stehen eigene Testdaten zur Verfügung.
- **Navigation.** Die App startet beim aktuellen virtuellen Tag und übernimmt `detail-level` aus den Einstellungen. Beim Wechsel von Tag, Woche und Monat bleibt das Bezugsdatum erhalten. Pfeile wechseln um einen Tag, eine Woche oder einen Monat. Der Monatsschritt verwendet den ersten Tag des Zielmonats wie gtimelog. `Today` folgt dem aktuellen virtuellen Tag im gewählten Zeitraum. Wer eine frühere Ansicht geöffnet hat, bleibt beim Tageswechsel dort. Die bereits erreichbaren zukünftigen Zeiträume bleiben erreichbar.
- **Suche.** Wie in gtimelog ist sie eine Teilstringsuche mit Groß-/Kleinschreibung. Chronologisch und gruppiert durchsucht sie den aufbereiteten Titel einschließlich Kategorie. In der Kategorieansicht durchsucht sie den Kategorienamen. Die Dauer stammt immer aus der vollständigen Zeitachse. Rust liefert die Trefferzeit samt Durchschnitt. Die regulären Summen und die laufende Zeit folgen weiterhin dem vollständigen Log. `***` bleibt bei allen Summen ausgeschlossen.
- **Gruppierung.** Die Titelansicht zeigt Arbeit und Pausen getrennt. Die Kategorieansicht fasst Arbeitszeit pro Kategorie zusammen. Die Aggregation überspringt den ersten Eintrag jedes virtuellen Tages. `log-order` greift in der Titelansicht. Für `task-list` gilt mangels Aufgabenliste die alphabetische Reihenfolge unbekannter Aufgaben wie bei gtimelog. Die Kategorieansicht sortiert mit `No category` zuerst, dann alphabetisch.
- **Berichte.** Die Vorschau öffnet sich als Dialog mit Zeitraum- und Stilwahl. Sie startet mit dem Zeitraum des Hauptfensters und dem konfigurierten `report-style`. Sie enthält alle Einträge des Berichtszeitraums unabhängig vom Suchfeld im Hauptfenster. Beide Stile sind für alle vier Zeiträume verfügbar. `Plain` führt Tätigkeiten und Kategoriesummen auf. `Categorized` gliedert die Tätigkeiten nach Kategorie und zeigt danach die Kategorien nach Dauer. Bei Tagesberichten weist `Plain` zusätzlich den ersten Eintrag und die Pausen aus. Tags können sich zeitlich überschneiden und berücksichtigen Arbeit und Pausen.
- **Export.** Vorschaustext, Zwischenablage und UTF-8-Datei enthalten denselben Text. Der Speicherdialog schlägt eine `.txt`-Datei vor. Gespeichert wird nur unter einem freien Namen. Eine vorhandene Datei bleibt auch bei bestätigter Dateiauswahl unangetastet. Der konfigurierte Logpfad und das Ziel eines vorhandenen Log-Symlinks bleiben auch dann für den Export gesperrt, wenn dort noch keine Logdatei liegt.

## Prüfschwerpunkte

1. **Datumsgrenzen.** Eine Woche über den Jahreswechsel und eine Nacht über die virtuelle Mitternacht enthalten jeden Eintrag genau einmal. Aufgaben 1 und 5.
2. **Suche zwischen zwei Einträgen.** Ein ausgeblendeter Eintrag bleibt für die Dauer seines Nachfolgers maßgeblich. Aufgabe 2.
3. **Gleichzeitige Aktionen.** Ein älteres Suchergebnis oder eine langsame Antwort nach dem Eintragen verdrängt die inzwischen gewählte Ansicht nicht. Aufgabe 4.
4. **Zeiträume ohne Arbeit.** Leere Berichte und Berichte mit ausschließlich Pausen werden vollständig angezeigt. Aufgabe 5.
5. **Dateiziel entspricht dem Log.** Export lässt eine vorhandene Logdatei, ihre Verweise und einen noch freien Logpfad unberührt. Aufgabe 6.

## Dateien und Zuständigkeiten

| Pfad | Aufgabe |
| --- | --- |
| `crates/timelog-core/src/time.rs`, `lib.rs` | Perioden, inklusive Datumsbereiche und wiederverwendbare Zeitfenster |
| `crates/timelog-core/src/entry.rs`, neues `activity_view.rs` | Kategorien, Gruppen, Filter und Summen |
| `app/src-tauri/src/dto.rs`, `view.rs`, `commands.rs`, `lib.rs` | Typen und Befehle für das Hauptfenster, Lesen und Wiederverwenden des Logs |
| `app/src/api.ts`, `useLogView.ts`, `components/MainWindow.tsx`, `components/EntryList.tsx`, `components/LogFileNotice.tsx` | Navigation und Darstellung, mit den jeweils vorhandenen Tests und generierten Bindings |
| `crates/timelog-core/src/report.rs` | Berichtsinhalte und englische Textausgabe |
| `app/src-tauri/src/report.rs`, `app/src/components/ReportDialog.tsx` | Vorschau, Zwischenablage und systemeigener Speicherdialog |
| `app/e2e/specs/main.e2e.ts`, `README.md`, `docs/open-points.md` | Prüfung der gebauten App, Benutzerdokumentation und Übergabe |

## Aufgabe 1 – Virtuelle Zeiträume und Navigation in Rust

**Dateien.** `crates/timelog-core/src/time.rs`, `crates/timelog-core/src/lib.rs`. Tests in `time.rs`.

**Schnittstellen.** `Period::{Day, Week, Month}` mit `Period::bounds(self, anchor: NaiveDate) -> DateRange` und `Period::adjacent(self, anchor: NaiveDate, direction: Direction) -> Option<NaiveDate>`, mit `Direction::{Previous, Next}`. `DateRange { first: NaiveDate, last: NaiveDate }` verwendet inklusive Datumsgrenzen. `DateRange::window(self, vm: NaiveTime) -> Option<Window>` liefert `[first@vm, (last+1)@vm)`. Der App-Befehl akzeptiert Jahre 1 bis 9999 und signalisiert an den Grenzen einen fehlenden Navigationsschritt.

- [ ] Schreibe `week_crossing_new_year_uses_virtual_midnight`. Die Woche zu `2026-01-01` ist `2025-12-29` bis `2026-01-04`. Bei `02:00` liegen `2026-01-05 01:59` darin und `2026-01-05 02:00` bereits außerhalb.
- [ ] Schreibe `month_navigation_starts_at_first_day` (`2024-03-31` rückwärts ergibt `2024-02-01`, Februar endet am 29.) und `a_reversed_range_has_no_window` (`2026-01-02` bis `2026-01-01` ergibt `None`). Teste das unterstützte erste und letzte Jahr.
- [ ] Führe `mise exec -- cargo test -p timelog-core time::` aus und bestätige die fehlenden Schnittstellen.
- [ ] Implementiere die Schnittstellen anhand der vorhandenen `Window`-Logik. Decke Tag, Woche, Monat und frei wählbare Datumsbereiche mit derselben virtuellen Mitternacht ab.
- [ ] Führe denselben Testbefehl und `mise exec -- cargo fmt --check` aus. Commit `feat(core): calculate virtual periods and navigation`.

## Aufgabe 2 – Chronologie, Gruppierung und Suche im Core

**Dateien.** `crates/timelog-core/src/entry.rs`, `crates/timelog-core/src/activity_view.rs`, `crates/timelog-core/src/lib.rs`. Tests in `activity_view.rs` und `entry.rs`.

**Schnittstellen.** `split_category(title: &str) -> (Option<&str>, &str)`, `group_titles(entries: &[TimedEntry], order: &str) -> Vec<ActivityGroup>` und `category_groups(entries: &[TimedEntry]) -> Vec<ActivityGroup>`. `ActivityGroup { label: String, kind: EntryKind, first_start: NaiveDateTime, duration: TimeDelta }`. `activity_view(entries: Vec<TimedEntry>, detail: DetailLevel, order: &str, query: &str) -> ActivityView`. `ActivityView { rows: ActivityRows, totals: Totals, matching_minutes: Option<i64> }`. `ActivityRows::{Chronological(Vec<TimedEntry>), Aggregated(Vec<ActivityGroup>)}`. Reports nutzen dieselben Kategorie- und Titelgruppen.

- [ ] Schreibe `a_filter_keeps_the_original_duration`. `08:00 arrived`, `08:30 Mail`, `09:15 Project: Review -- team`, `10:00 Break **`, `10:15 Ignored ***`. Suche `Review` ergibt 45 Minuten Trefferzeit, insgesamt 75 Minuten Arbeit und 45 Minuten Pause. Suche `team` ergibt 0 Trefferzeit. Suche `review` ergibt 0. `***` zählt auch bei einem Treffer nicht zur Trefferzeit.
- [ ] Schreibe `grouping_skips_each_day_start_and_keeps_work_and_slack_separate`. Wiederhole `Project: Review` am Folgetag mit 15 Minuten. Gruppiert ergibt das 60 Minuten. `Break **` bleibt eine Pausenzeile und `Ignored ***` fehlt. In der Kategorieansicht ergibt Suche `Project` die 60 Minuten, Suche `Review` keine Kategorie. Teste `Project:` und `Project:Nested:` sowie alle vier `log-order`-Werte einschließlich Gleichständen.
- [ ] Führe `mise exec -- cargo test -p timelog-core activity_view::` aus und bestätige die fehlenden Schnittstellen.
- [ ] Implementiere Kategorieaufteilung nach Briefing, Titelgruppierung, Sortierung und die ansichtsspezifische Suche. Gruppiere auf Basis von `timed_entries`. Ordne nach erstem Beginn, Name oder Dauer aufsteigend, mit stabilem fachlichem Tie-Break aus Beginn und Titel bei gleicher Dauer. Behandle eine leere Suche als ungekürzte Ansicht.
- [ ] Führe `mise exec -- cargo test -p timelog-core` aus. Commit `feat(core): group and filter log activities`.

## Aufgabe 3 – Tauri liefert die Periodenansichten

**Dateien.** `app/src-tauri/src/{dto,view,commands,lib}.rs`, `app/src/bindings/`. Tests bei `view.rs` und `commands.rs`.

**Schnittstellen.** `get_log_view(state: State<'_, AppState>, request: LogViewRequest) -> Result<LogView, CommandError>`. `LogViewRequest { date: Option<String>, period: PeriodView, detail: Option<DetailLevelView>, query: String, refresh: bool }`. Die Ansichtsvarianten übertragen `day|week|month` und `chronological|grouped|summary`. `date: None` wählt den aktuellen virtuellen Tag. `LogView` liefert `anchor_date`, `follows_today`, `previous_date`, `next_date`, `period_label`, `detail`, `report_style`, `rows`, `totals`, `per_day`, `search_totals`, Logpfad, Dateistatus und Diagnosen. `report_style` ist `ReportStyleView::{Plain, Categorized}`. `follows_today` gilt nur, wenn das Bezugsdatum heute ist. `rows` unterscheidet chronologische, nach virtuellem Datum beschriftete Abschnitte und aggregierte Zeilen. `per_day` enthält für Woche/Monat Arbeit und Pause pro Tag mit mindestens einem gültigen Eintrag, sonst `None`. `SearchTotalsView { matching_minutes: i64, week_minutes: Option<i64>, per_day_minutes: i64 }` wird bei aktiver Suche geliefert. In der Tagesansicht berechnet Rust wie gtimelog zusätzlich die Trefferzeit der Woche anhand der Titel sowie den Durchschnitt der Woche. In Woche und Monat stammt der Durchschnitt aus der Trefferzeit der angezeigten Ansicht. Nenner sind die Tage mit Einträgen, mindestens eins.

- [ ] Schreibe `month_view_labels_entries_with_their_virtual_day` für `2026-12-01 01:30` bei `02:00` in der Novemberansicht. Schreibe `cached_search_rereads_only_on_refresh` mit einem ersetzten Log und nachgewiesenem Cache-Treffer vor dem Refresh. Prüfe konfigurierten `detail-level`, fehlende Datei und Fehler beim tatsächlichen Lesen. Prüfe zwei Tage mit gültigen Einträgen, davon ein Tag mit 60 Minuten Suchtreffern. Der Wochendurchschnitt der Treffer ist 30 Minuten, auch wenn nur einer der Tage Treffer liefert.
- [ ] Führe nach `mise run build:frontend` den Befehl `mise exec -- cargo test -p rs-timelog --lib` aus und bestätige das Fehlen der neuen Typen und Befehle.
- [ ] Implementiere den registrierten Befehl und die Projektion im vorhandenen Anzeige- und Leseweg. `refresh: true` liest neu und aktualisiert den Cache. `refresh: false` verwendet `AppState::with_log` und lädt bei einem Cache-Miss. Die Anzeige kann bei einer fehlgeschlagenen Neuladung den letzten Stand samt Fehler behalten. Der alte `get_day_view`-Befehl bleibt bis zur UI-Umstellung vorhanden, ebenso die bestehende Bedeutung von `AddEntryResult.view` und `.problem`.
- [ ] Führe `mise exec -- cargo test -p rs-timelog --lib` aus und prüfe die von `ts-rs` erzeugten Dateien. Commit `feat(app): serve virtual period views from Rust`.

## Aufgabe 4 – Navigation, Gruppierung und Suche im Hauptfenster

**Dateien.** `app/src/api.ts`, `app/src/useDayView.ts` → `useLogView.ts`, `app/src/components/{MainWindow,EntryList,LogFileNotice}.tsx`, dazu Tests, `testData.ts` und `styles.css`. Entferne den dann unbenutzten Befehl `get_day_view` und dessen reine Befehls-Tests. Übernimm seine Abdeckung für Datums- und Lesefehler in die Tests für `get_log_view`. Der nach dem Anhängen zurückgegebene `DayView` hat weiterhin einen Verbraucher.

**Schnittstellen.** `getLogView(request: LogViewRequest): Promise<LogView>` und `useLogView()` mit `view`, `error`, `addProblem`, `select(request: Partial<Omit<LogViewRequest, 'refresh'>>)`, `reload()` und `add(text: string)`. `reload()` liest frisch. `select()` bleibt im Cache. Der Hook hält Auswahl und jüngste Anfrage auseinander, damit eine Antwort den angeforderten Zustand nicht zurücksetzt. Ein nach Auswahlwechsel fertiggestelltes Anhängen aktualisiert die inzwischen gewählte Ansicht, während ein gewöhnliches erfolgreiches Anhängen zum aktuellen Zeitraum zurückkehrt.

- [ ] Schreibe `a_late_search_cannot_replace_the_newer_view`, `an_append_does_not_undo_navigation` und `a_followed_week_advances_at_virtual_midnight`. Letzterer hält Sonntag `2026-11-29` bis zum Rust-Uhrsignal offen, folgt dann dem Montag und lässt eine explizit gewählte historische Woche stehen.
- [ ] Schreibe `chooses_a_period_and_detail_and_clears_search` im Hauptfenstertest. Prüfe Schaltflächen, echte Tastaturbedienung und die aus Rust gelieferte Trefferzeit. Für `Alt+Left`, `Alt+Right` und `Alt+Home` prüfe, dass die Aktionen außerhalb editierbarer Felder dieselbe Navigation wie die Schaltflächen auslösen.
- [ ] Führe `mise -C app exec -- npm test -- useLogView MainWindow` aus und bestätige die fehlenden neuen Funktionen.
- [ ] Implementiere die Auswahlfelder `Period` und `View`, das Suchfeld, die gruppierten Zeilen und die Zeitraumüberschrift. Zeige im Tag die bestehende Fußzeile inklusive laufender Zeit, bei Woche/Monat die Rust-Summen und Durchschnittswerte. Nutze `get_footer` als Uhrsignal für Ansichten, die heute folgen. Fokus beim Start und Wiederanzeigen des Fensters sowie Vervollständigung, Schreibfehler und Diagnosehinweise behalten ihre bisherigen Wege.
- [ ] Führe `mise run check` aus. Commit `feat(app): navigate and filter time views`.

## Aufgabe 5 – Berichte im Core

**Dateien.** Neues `crates/timelog-core/src/report.rs` und `crates/timelog-core/src/lib.rs`. Eigene Testdaten inline im Modul.

**Schnittstellen.** `ReportRange::{Period { period: Period, anchor: NaiveDate }, Custom(DateRange)}`. `render_report(entries: &[Entry], range: ReportRange, vm: NaiveTime, style: ReportStyle, name: &str) -> Result<Report, ReportError>`, mit `Report { text: String, suggested_file_name: String }`. `ReportError::InvalidRange` steht für einen nicht darstellbaren oder rückwärts angegebenen Zeitraum. Vorschau und Export verwenden `text` einschließlich der Überschrift.

- [ ] Schreibe `custom_range_includes_the_last_virtual_night`. Für `2026-12-31` bis `2027-01-01` bei `02:00` zählt der Eintrag am `2027-01-02 01:30` zum Bericht und der um `02:00` zum Folgetag. Gleicher Anfangs- und Endtag ist gültig. Umgekehrte Daten sind ungültig.
- [ ] Schreibe `all_periods_support_both_styles` für acht Kombinationen. Prüfe ISO-Wochennummer und ISO-Wochenjahr, optionales `for <name>`, Arbeitszeit, Kategorien, Mehrfach-Tags ohne doppelte Zählung desselben Tags und das Fehlen von E-Mail-Kopfzeilen. Eine eigene Fixture prüft, dass Arbeit mit zwei Tags beiden Tags gutgeschrieben wird und ein mit `***` markierter Eintrag keinem Tag Zeit hinzufügt. `empty_and_slack_only_reports_render_in_both_styles` deckt die Sonderfälle ab.
- [ ] Führe `mise exec -- cargo test -p timelog-core report::` aus und bestätige die fehlenden Schnittstellen.
- [ ] Implementiere die Berichtsdaten aus `timed_entries`, `group_titles` und `category_groups`, dann die englische Darstellung. Verwende alphabetische Titel für Wochen-, Monats- und freie Plain-Berichte, beim Plain-Tagesbericht Zeitreihenfolge. Kategorisiert stehen benannte Kategorien alphabetisch vor `No category`, dann folgt die Übersicht nach Dauer absteigend. Bei Tags summiere Arbeit und Pause pro Tag-Name und sortiere nach Dauer absteigend, Gleichstände alphabetisch. Schreibe Überschrift und Text ohne BOM mit abschließendem LF. Der Dateiname enthält Zeitraum und Datumsangabe und bleibt unabhängig vom konfigurierten Namen.
- [ ] Führe `mise exec -- cargo test -p timelog-core` aus. Commit `feat(core): render plain and categorized reports`.

## Aufgabe 6 – Berichtsvorschau, Zwischenablage und Speichern

**Dateien.** Neues `app/src-tauri/src/report.rs`, `dto.rs`, `lib.rs`, `app/src-tauri/Cargo.toml`, `Cargo.lock`, Bindings. Neues `app/src/components/ReportDialog.tsx` mit Test, `api.ts`, `MainWindow.tsx`, `styles.css`.

**Schnittstellen.** `get_report(state: State<'_, AppState>, request: ReportRequest) -> Result<ReportView, CommandError>`. `ReportRequest { range: ReportRangeView, style: Option<ReportStyleView> }` verwendet `ReportRangeView::{Period { period: PeriodView, date: Option<String> }, Custom { first: String, last: String }}` mit Serde-Feld `kind` zur Unterscheidung und `ReportStyleView::{Plain, Categorized}`. Ohne Datum gilt der aktuelle virtuelle Tag, ohne Stil der konfigurierte Berichtsstil. `ReportView { text: String, suggested_file_name: String }`. `copy_report(app: AppHandle, text: String) -> Result<(), CommandError>`. `save_report(app: AppHandle, state: State<'_, AppState>, report: ReportView) -> Result<bool, CommandError>` liefert `false` bei Abbruch und `true` nach dem Speichern. `ReportDialog` nutzt diese drei Befehle.

- [ ] Schreibe `export_does_not_replace_an_existing_file_or_log_alias` und `export_rejects_the_uncreated_log_and_its_dangling_symlink_target`. Verwende ein temporäres Verzeichnis mit dem von der App aufgelösten Logpfad, einem Alias über `..` und, wo unterstützt, Hardlink bzw. Symlink. Prüfe unveränderte Bytes und die fortbestehende Abwesenheit der noch nicht angelegten Datei. Prüfe einen Abbruch ohne Datei und einen erfolgreichen Export mit unveränderten UTF-8-Bytes.
- [ ] Schreibe `copies_and_saves_exactly_the_preview` und `a_stale_preview_cannot_be_exported`. Prüfe die Sperre während einer neuen Anfrage, ungültige Datumswerte, sichtbare I/O-Fehler, Abbruch und Fokus auf dem auslösenden Bedienelement nach dem Schließen.
- [ ] Führe `mise exec -- cargo test -p rs-timelog report::` und `mise -C app exec -- npm test -- ReportDialog` aus und bestätige die fehlenden Module.
- [ ] Implementiere die Vorschau aus einem frisch gelesenen Log mit streng validierten ISO-Daten. Initialisiere das Clipboard-Plugin und schreibe über dessen Rust-API. Öffne den nativen Speicherdialog aus einem asynchronen Rust-Befehl, ohne Settings- oder Cache-Lock während der Auswahl. Prüfe danach den aktuellen Logpfad und bei einem vorhandenen Symlink auch dessen Ziel. Normalisiere vorhandene Elternpfade und beachte die Namensgleichheit des Zielsystems. Teste die Pfadprüfung unabhängig vom Dialog. Schreibe die fertigen Bytes in `NamedTempFile` neben dem Ziel und veröffentliche sie über `persist_noclobber`. Zeige bei einer Kollision einen Hinweis, einen neuen Namen zu wählen. [Tauri-Dialog](https://docs.rs/tauri-plugin-dialog/latest/tauri_plugin_dialog/) · [Tauri-Clipboard](https://docs.rs/tauri-plugin-clipboard-manager/latest/tauri_plugin_clipboard_manager/) · [tempfile](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist_noclobber)
- [ ] Ergänze im Hauptfenster `Reports…` und implementiere den Dialog mit beschrifteten Auswahlfeldern und schreibgeschützter Textvorschau. Eine verspätete Antwort darf die neuere Auswahl nicht überschreiben. Beim erfolgreichen Kopieren oder Speichern meldet der Dialog den Status.
- [ ] Führe `mise run check` aus. Prüfe das generierte Binding-Diff und die aktualisierte `Cargo.lock`. Commit `feat(app): preview copy and save reports`.

## Aufgabe 7 – Abnahme und Übergabe

**Dateien.** `app/e2e/specs/main.e2e.ts`, bei Bedarf `app/e2e/sandbox.ts`, `README.md`, `docs/open-points.md`, `CONTRIBUTING.md`.

- [ ] Schreibe einen E2E-Ablauf mit der bestehenden Sandbox. Wähle Woche und Gruppierung, suche `Projekt Alpha`, kontrolliere die frühere Dauer, öffne einen Bericht und prüfe den Vorschautext derselben Aktivität. Schließe den Dialog und kehre zur Tagesansicht zurück. Die vorhandenen Eintrags- und Reload-Tests laufen weiter.
- [ ] Führe `mise run check`, `mise exec -- cargo build --locked -p timelog-cli` und den Kompatibilitätslauf nach CONTRIBUTING aus. Die Vergleichsfixtures und die bisherigen Zeitkorrekturen liefern dieselben Ergebnisse wie gtimelog. Baue und prüfe lokal per E2E unter Linux, sofern die vorhandene grafische Laufzeit verfügbar ist. Die CI prüft die gebaute App auf Linux und Windows.
- [ ] Aktualisiere die englische README und den Planverweis in `CONTRIBUTING.md`. Markiere in `docs/open-points.md` nur nachweislich erledigte Punkte. Dokumentiere ausstehende paket- und desktopspezifische Prüfungen, insbesondere den separaten Abgleich mit der echten Logdatei und die Prüfung des AppImage vor einem Probe-Release.
- [ ] Übergib die installierbaren CI-Testpakete für Linux, Windows und macOS. Prüfe auf dem Mac Vorschau, Kopieren und Speichern am heruntergeladenen Build. Prüfe Kopieren und Speichern zusätzlich auf einem Windows- und einem Linux-Desktop, soweit zugänglich, und dokumentiere den jeweiligen Stand. Die Veröffentlichung eines `v0.1.0`-Tags bleibt eine eigene Entscheidung.
- [ ] Commit `test(app): verify and document stage 3` für die E2E- und Dokumentationsänderungen. Die spätere CI-Abnahme verweist auf den Lauf für den tatsächlich geprüften Commit.
