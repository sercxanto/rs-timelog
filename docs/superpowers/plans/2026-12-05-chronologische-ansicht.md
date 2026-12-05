# Chronologische Ansicht und Eingabezeile – Umsetzungsplan

> **For agentic workers:** Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Checkboxes track the work.

**Ziel.** Zeitspannen, Tagesüberschrift und Eingabezeile gemäß dem [freigegebenen Entwurf](../specs/2026-12-05-chronologische-ansicht-design.md) darstellen.

**Architektur und Werkzeuge.** Rust mit chrono liefert über Tauri Start, Ende und die lokalisierte Datumsüberschrift. React und TypeScript formatieren Minuten und stellen die Daten dar. Die bestehende Schnittstelle für den laufenden Timer bleibt nutzbar.

**Vorgaben.** Für alle Beispiele und Prüfläufe eigene synthetische Daten verwenden. Rust erzeugt die Bindings mit ts-rs. Die Änderung betrifft die Bildschirmansicht. Die bestehenden Formate für Berichte, CLI und Logdatei gelten weiter.

**Prüfschwerpunkte.** Tagesbeginn mit null Minuten, ausgefilterter Vorgänger, Jahreswechsel der ISO-Woche, Timer ohne heutigen Eintrag und vollständig graue Pausen in beiden Farbschemata.

## 1. Zeitspannen in der chronologischen Liste

- [ ] In den Tests in `app/src-tauri/src/view.rs` für den ersten Eintrag Start gleich Ende prüfen. Für einen gefilterten Treffer mit Ende 00:15 und Vorgänger um 23:50 am selben virtuellen Tag Start 23:50 und Dauer 25 prüfen. In `app/src/components/MainWindow.test.tsx` für synthetische Daten die drei Zellen in Reihenfolge erwarten, etwa `['0 h 25 min', '(23:50–00:15)', 'Skizze']`. In `app/src/format.test.ts` die Ausgaben für 0, 60 und 125 Minuten festlegen.
- [ ] Mit `mise exec -- cargo test -p rs-timelog view::tests` und `mise -C app exec -- npm test -- src/components/MainWindow.test.tsx src/format.test.ts` die fehlende Darstellung nachweisen.
- [ ] `DayEntryView` in `app/src-tauri/src/dto.rs` um `start_time: String` ergänzen. In `entry_view` den Wert mit `format_hhmm(entry.start.time())` liefern. Die bisherige Bedeutung von `time` und der optionalen Dauer für bestehende Aufrufer erhalten. Rust-Tests ausführen, generiertes `app/src/bindings/DayEntryView.ts` übernehmen und typisierte Testdaten aktualisieren.
- [ ] In `app/src/format.ts` den zusätzlichen Formatter `formatDuration(minutes: number): string` für Stunden und Minuten definieren. In `app/src/components/EntryList.tsx` die chronologischen Zellen umstellen, eine leere Tagesanfangsdauer als null Minuten anzeigen und Start und Ende mit einem Halbgeviertstrich verbinden. In `app/src/styles.css` die Zeitspalten bei Arbeitszeilen einfärben. Pausen erben in allen drei Zellen die graue Zeilenfarbe. Bestehende Kennzeichnung ignorierter Einträge erhalten.
- [ ] Beide Testbefehle erneut ausführen. In heller und dunkler Darstellung die drei Zeiträume, einen gefilterten Treffer und eine vollständige Pausenzeile mit synthetischen Einträgen prüfen. Änderungen als `feat: show activity intervals in chronological views` committen.

## 2. Tagesüberschrift beim Blättern

- [ ] In den Tests in `app/src-tauri/src/view.rs` die deutsche Tagesüberschrift `Mittwoch, 3. Juni 2026 · KW 23` erwarten. Für den gewählten 1. Januar 2021 auch bei abweichendem „heute“ auf Englisch `Friday, January 1, 2021 · Week 53` erwarten. Mit `mise exec -- cargo test -p rs-timelog view::tests` den Unterschied zum heutigen ISO-Datum bestätigen.
- [ ] Im Zweig `Period::Day` von `build_log_view` eine lokalisierte Überschrift aus `anchor` und `anchor.iso_week().week()` erzeugen. Die bestehenden deutschen Wochentag- und Monatsnamen mitbenutzen. React zeigt wie bisher `periodLabel` zwischen den Pfeilen. Jahreswechsel, Sprachwechsel und Datumsnavigation in den Rust- bzw. Komponententests abdecken.
- [ ] Rust-Ansichtstests und `mise -C app exec -- npm test -- src/components/MainWindow.test.tsx` ausführen. Änderungen als `feat: show weekday and ISO week in the day heading` committen.

## 3. Tagessummen und unterste Eingabezeile

- [ ] In `app/src/components/Footer.test.tsx` Tagessummen, Wochenwerte im Tagesfuß, Restzeit und Anwesenheit im neuen Dauerformat erwarten, Zieluhrzeiten weiter als `HH:MM`. In `app/src/components/MainWindow.test.tsx` die DOM-Reihenfolge Summen, Timer, Eingabefeld, Schaltfläche prüfen. Ohne heutigen Eintrag müssen Eingabefeld und Schaltfläche auch ohne Timer bedienbar sein. Beide Testdateien mit `mise -C app exec -- npm test -- src/components/Footer.test.tsx src/components/MainWindow.test.tsx` ausführen und die bisherigen Ausgaben bestätigen.
- [ ] In `app/src/components/Footer.tsx` die Dauern des Tagesfußes mit `formatDuration` formatieren, einschließlich der Suchsumme im Tagesfuß. Den bisherigen Formatter für Wochen- und Monatszusammenfassungen sowie gruppierte Zeilen beibehalten. In `app/src/components/MainWindow.tsx` die Summen vor die Eingabezeile und den vorhandenen Timer vor das Formular setzen. In `app/src/styles.css` Timer und Feld auf einer Höhe ausrichten. Den vorhandenen lokalisierten Submit-Button und das Vorschlagsmenü über dem Feld verwenden.
- [ ] Den Abschnitt „Reviewing entries“ und die Positionsangabe im Abschnitt „Footer“ in `README.md` korrigieren. Die beiden Testdateien erneut ausführen, danach `mise run check`. Mit einem temporären Profil Eingabe per Enter und Button, Vorschlagsliste und Timer in einem schmalen Fenster prüfen. Änderungen als `feat: place elapsed time beside the entry field below daily totals` committen.
