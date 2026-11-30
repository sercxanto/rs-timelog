# rs-timelog – Briefing für die Brainstorming-Session

Ergebnis einer Vorbesprechung vom 24.11.2026. Unter **Entschieden** steht, was der Auftraggeber festgelegt hat. **Vorschläge** sind Empfehlungen aus der Vorbesprechung, die in der Session noch angepasst werden dürfen. Die **Fakten zu gtimelog** wurden im Quellcode geprüft.

## Worum es geht

Eine Desktop-App zur Zeiterfassung für Windows, Linux und macOS, als Nachfolger von **gtimelog**. Der Auftraggeber nutzt gtimelog seit Langem. Das Programm wird praktisch nicht mehr gepflegt: Die letzte Version 0.12.0 stammt vom April 2024, danach kamen nur noch CI- und Python-Anpassungen. Außerdem ist es unter Windows mühsam zu installieren.

Was an gtimelog gefällt:
- ein einfaches Textformat
- man trägt eine Tätigkeit **nach** ihrem Ende ein, statt vorher einen Timer zu starten
- ein einzelnes Eingabefeld mit Auto-Vervollständigung
- Kategorien über `Kategorie: Tätigkeit`

Zweiter, gleichrangiger Zweck: ein **Experiment**. Der Auftraggeber will erleben, wie man eine plattformübergreifende Desktop-App mit agentischer Hilfe baut. Der Stack soll deshalb auch für mittelgroße Software taugen. Den Code muss der Auftraggeber nicht lesen können.

## Entschieden

- **Name:** `rs-timelog`
  - Repository: `github.com/sercxanto/rs-timelog` (öffentlich)
  - Bundle-ID: `io.github.sercxanto.rs-timelog`
  - Lizenz: Apache-2.0
- **Stack:** Rust und Tauri 2, Oberfläche mit Web-Technik. Flutter, Slint und Wails wurden geprüft und verworfen. Ausschlaggebend für Tauri waren die ausgereiften Pakete für alle Systeme und das große Ökosystem.
- **Format:** **vollständig gtimelog-kompatibel**, ohne neue Syntax.
  - Die vorhandenen gtimelog-Dateien des Auftraggebers müssen sich lesen lassen.
  - gtimelog muss Dateien, die rs-timelog geschrieben hat, weiter lesen können.
  - Der Auftraggeber nutzt beide Programme eine Zeit lang **parallel auf derselben Datei**, wenn auch nicht gleichzeitig.
- **Kategorien:** nur eine Ebene, wie in gtimelog. Keine verschachtelten Unterprojekte.
- **Funktionen in Version 1:**
  - Eingabefeld mit **Auto-Vervollständigung** (wichtig)
  - Ansichten und Berichte im Umfang von gtimelog: Tag, Woche, Monat
  - Korrekturen über einen externen Texteditor: Die App öffnet die Datei und liest sie nach Änderungen neu ein
  - Symbol in der Taskleiste und Autostart
- **Nicht in Version 1:**
  - Versand per E-Mail
  - Erinnerungen
  - `tasks.txt` bzw. Aufgabenleiste (später nachrüstbar)
  - Bearbeiten in der App selbst
  - Mobile Apps, Server, Mehrbenutzerbetrieb, Rechnungen
- **Pakete:** Installer für alle Systeme, dazu **eine Variante ohne Installation**:
  - Windows: portable `.exe`
  - Linux: AppImage
  - macOS: `.app` als ZIP
  - Erstmal **ohne Signatur**. Die README erklärt die Warnungen von SmartScreen und Gatekeeper.
- **Projekt:**
  - GitHub Actions mit Build, Lint und Tests für alle drei Systeme
  - Dependabot
  - `README.md` für Nutzer
  - **eine** Mitwirkenden-Doku für Menschen und Agenten ohne doppelte Inhalte, z. B. `CONTRIBUTING.md`, auf die `AGENTS.md` und `CLAUDE.md` nur verweisen
- **Vorgehen:** in Etappen. Jede Etappe endet mit installierbaren Testversionen. Der Auftraggeber testet zuerst auf **macOS**. Für Windows und Linux muss sich die Abnahme deshalb stark auf CI und automatische Tests stützen.
- Klog wäre ein mögliches Vorbild, ist aber nur ein Kommandozeilen-Tool. Gewünscht ist eine Oberfläche mit Auto-Vervollständigung.

## Fakten zu gtimelog (aus dem Quellcode, nicht aus der Doku)

**Achtung:** Doku und Manpage weichen vom Code ab. Bei Zweifeln den Code prüfen: `github.com/gtimelog/gtimelog`, `src/gtimelog/timelog.py`. gtimelog steht unter der **GPL-2**. Deshalb weder Code noch Testdaten übernehmen, sondern das Verhalten neu implementieren.

**Zeilen und Zeitstempel**
- Eine Eintragszeile hat die Form `YYYY-MM-DD HH:MM: Text`. Die Zeile wird am **ersten** `": "` geteilt, und der Teil davor muss genau 16 Zeichen haben.
- **Keine Sekunden** (anders als die Manpage behauptet) und keine Zeitzone.
- Ungültige Zeilen überspringt gtimelog **stillschweigend**. Kommentare beginnen per Konvention mit `#`.
- Die Einträge werden nach Zeit sortiert.

**Dauer, Tag und virtuelle Mitternacht**
- Ein Zeitstempel markiert das **Ende** einer Tätigkeit. Die Dauer ist der Abstand zum vorherigen Eintrag desselben Tages.
- Der erste Eintrag eines Tages hat die Dauer 0. Konventionell heißt er `arrived`, der Text hat aber keine Sonderbedeutung.
- **Virtuelle Mitternacht**, Standard 02:00: Einträge davor zählen zum Vortag.
- Die Woche beginnt am Montag.

**Art des Eintrags**
- Kommt `***` **irgendwo** im Text vor, wird der Eintrag ignoriert.
- Kommt sonst `**` vor, ist er Nicht-Arbeit („slacking“).
- Alles andere ist Arbeit.

**Tags und Kategorie**
- Tags stehen hinter dem ersten ` -- `, getrennt durch Leerraum. Ein `**` oder `***` unter den Tags wandert in den Titel.
- Die Kategorie ist der Text vor dem ersten `": "`. Endet der Titel auf `:`, ist der Teil vor dem ersten `:` die Kategorie.

**Schreiben**
- Neue Einträge werden nur angehängt. Vor einem neuen Tag kommt eine Leerzeile.

**Bedienung**
- **Zeit nachträglich korrigieren** beim Eintragen:
  - `10:30 Text` setzt die Uhrzeit.
  - `-15 Text` heißt „vor 15 Minuten“.
  - `+N Text` heißt „letzter Eintrag plus N Minuten“, mit N von 1 bis 199.
  - Gültig ist eine Korrektur nur, wenn die Zeit nicht in der Zukunft und nicht vor dem letzten Eintrag liegt. Sonst wird der ganze Text unverändert mit der aktuellen Zeit eingetragen.
- **Letzten Eintrag bearbeiten:** Die letzte Zeile wird mit `##` auskommentiert, ihr Text kommt zurück ins Eingabefeld.
- **Auto-Vervollständigung:**
  - Die Kandidaten sind alle bisherigen Einträge ohne Doppelte, höchstens 1000.
  - Ein Kandidat passt, wenn die getippten Zeichen **in dieser Reihenfolge** darin vorkommen (Subsequenz). Groß- und Kleinschreibung spielt keine Rolle.
  - Bild↑/Bild↓ blättert durch frühere Einträge, die mit dem Getippten beginnen.
  - Ein Präfix zur Zeitkorrektur bleibt beim Vervollständigen erhalten.
- **Editor:** gtimelog öffnet die Datei mit dem Standardprogramm des Systems, ohne zu warten. Die Datei wird überwacht und bei Änderungen neu eingelesen, außerdem beim Fokussieren des Fensters.
- **Fußzeile:**
  - Summe der Arbeit und der Pausen
  - Wochensumme und Durchschnitt pro Tag mit Einträgen
  - „Time left“: das Tagesziel (Standard 8 h) minus Arbeit minus die Zeit seit dem letzten Eintrag. Die laufende Zeit zählt nicht mit, wenn der eingetippte Text `**` enthält.
  - optional ein eigenes Ziel für die Anwesenheit
- **Ansichten:** chronologisch, gruppiert nach Titel, nach Kategorie. Zeitraum Tag, Woche oder Monat, dazu ein Suchfilter.
- **Berichte:** täglich, wöchentlich, monatlich und für einen freien Zeitraum. Stil „plain“ oder „categorized“, mit Abschnitten für Kategorien und Tags.
- **Taskleisten-Symbol:** Das hat die aktuelle GTK-Version **nicht mehr**. Es existiert nur noch als Altlast in den Einstellungen.
- **Pfad der Logdatei:** zuerst `$GTIMELOG_HOME`, dann `~/.gtimelog/` (falls vorhanden), sonst `$XDG_DATA_HOME/gtimelog/` bzw. `~/.local/share/gtimelog/`. Diese Pfade gelten auf allen Systemen.

## Vorschläge aus der Vorbesprechung

- **Architektur:**
  - Die Fachlogik liegt in einem eigenen Rust-Crate ohne Tauri, ist deterministisch testbar und bekommt die „aktuelle Zeit“ hineingereicht.
  - Die Web-Oberfläche rechnet nichts selbst.
  - Später ist darauf auch eine Oberfläche fürs Terminal oder die Kommandozeile möglich.
- **Robuster als gtimelog:**
  - Ungültige oder unsortierte Zeilen mit Zeilennummer **anzeigen**, die Datei aber nie verändern.
  - Vor jedem Anhängen die Datei frisch lesen. Das ist wegen des Parallelbetriebs wichtig.
  - Einen fehlenden Zeilenumbruch am Dateiende ergänzen.
  - Das vorhandene Zeilenende (CRLF oder LF) beibehalten.
  - Ein BOM beim Lesen ignorieren.
  - Ungültiges UTF-8 tolerieren.
- **E-Mail-Versand ersetzen** durch „In die Zwischenablage kopieren“, „Als Datei speichern“ und optional einen CSV-Export.
- **Linux:** GNOME zeigt Taskleisten-Symbole nur mit der AppIndicator-Erweiterung an. Die App muss deshalb auch ohne Symbol voll benutzbar bleiben. „Schließen in die Taskleiste“ ist darum standardmäßig aus.
- **Erster Start:** Eine vorhandene gtimelog-Datei an den bekannten Orten finden und vorschlagen.
- **Abgleich der Summen:** ein kleiner Kommandozeilenbefehl, der Tages-, Wochen- und Monatssummen ausgibt. Damit kann der Auftraggeber die Werte mit seiner echten Datei gegen gtimelog prüfen, ohne dass die Datei ins Repository muss.
- **Weitere Punkte:**
  - Oberfläche auf Englisch und Deutsch
  - nur eine Instanz der App
  - Sommer- und Winterzeit naiv behandeln wie gtimelog
- **Abgrenzung:** Das Rust-Tool `rtimelog` nutzt ebenfalls eine `timelog.txt`, aber in einem **inkompatiblen** Format (`+Projekt @Aufgabe`). Die README sollte den Unterschied in einem Satz klarstellen.
- **Mögliche Etappen:**
  1. Fundament: Format, Anhängen, Tagesansicht, Editor, Dateiüberwachung, CI und alle Pakete
  2. Eingabe komplett: Auto-Vervollständigung, Zeitkorrektur, letzten Eintrag bearbeiten, Fußzeile
  3. Ansichten und Berichte
  4. Taskleiste, Autostart, Einstellungen, Übersetzungen und Abschlussabnahme
- **Veröffentlichungen:** Die Versionsreihe bleibt vorerst bei `0.x`.

## Erfolgskriterien

1. Unter Windows reicht ein Installer, und es gibt eine portable Exe. Unter macOS und Linux funktioniert es entsprechend.
2. Die echte `timelog.txt` des Auftraggebers wird gelesen, und die Summen stimmen mit gtimelog überein.
3. gtimelog liest eine Datei, die rs-timelog fortgeschrieben hat, weiterhin korrekt.
4. Eintragen mit Auto-Vervollständigung ist mindestens so schnell wie in gtimelog.
5. Die CI baut und testet alle drei Systeme, und ein Git-Tag erzeugt ein Release mit allen Paketen.

**Anti-Ziele:**
- Datenverlust oder unbemerktes Umschreiben der Logdatei
- eine Datei, die gtimelog danach nicht mehr lesen kann
- wieder zusätzliche Laufzeitumgebungen unter Windows
- Eintragen langsamer als in gtimelog
- eine Entwicklung hin zu „Timer vorher starten“
