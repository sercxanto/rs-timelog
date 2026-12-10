# rs-timelog – Entwurf für Version 1

Stand: 26.11.2026. Grundlage ist [rs-timelog-briefing.md](../../../rs-timelog-briefing.md) mit den Entscheidungen aus der Vorbesprechung. Das Briefing gehört zu diesem Entwurf. Sein Abschnitt **„Fakten zu gtimelog“** ist die verbindliche Beschreibung des Verhaltens, das nachgebaut wird, und wird hier nicht wiederholt. Wo dieser Entwurf vom Briefing abweicht, gilt der Entwurf.

Kennzeichnung: Mit **(Builder-Entscheidung)** markierte Punkte hat der Entwurf festgelegt, ohne dass der Auftraggeber sie ausdrücklich bestätigt hat. Sie dürfen begründet geändert werden. Alles andere ist mit dem Auftraggeber abgestimmt.

## 1. Zweck

rs-timelog ist eine Desktop-App zur Zeiterfassung für Windows, Linux und macOS und der Nachfolger von gtimelog. gtimelog wird kaum noch gepflegt und ist unter Windows mühsam zu installieren. Übernommen werden die Stärken von gtimelog: ein einfaches Textformat, Einträge **nach** dem Ende einer Tätigkeit, ein einzelnes Eingabefeld mit Auto-Vervollständigung und Kategorien über `Kategorie: Tätigkeit`.

Gleichrangiger zweiter Zweck ist ein Experiment. Der Auftraggeber will erleben, wie man eine plattformübergreifende Desktop-App mit agentischer Hilfe baut, und zwar auf einem Stack, der auch für mittelgroße Software taugt. Er liest den Code nicht. Die Abnahme stützt sich auf installierbare Testversionen, die CI und automatische Tests.

**Grundregel für alles, was hier nicht festgelegt ist: rs-timelog verhält sich wie gtimelog 0.12.** Abweichungen gibt es nur dort, wo dieser Entwurf sie ausdrücklich nennt.

## 2. Ziele, Nicht-Ziele, Anti-Ziele

**Erfolgskriterien**
1. Unter Windows reicht ein Installer, zusätzlich gibt es eine portable Exe. Unter macOS und Linux gibt es Entsprechendes.
2. Die echte `timelog.txt` des Auftraggebers wird gelesen, und die Summen stimmen mit gtimelog überein.
3. gtimelog liest eine Datei, die rs-timelog fortgeschrieben hat, weiterhin korrekt.
4. Eintragen mit Auto-Vervollständigung ist mindestens so schnell wie in gtimelog.
5. Die CI baut und testet auf allen drei Systemen. Ein Git-Tag erzeugt ein Release mit allen Paketen.

**Nicht in Version 1**
- Versand per E-Mail, Erinnerungen, `tasks.txt` und Aufgabenleiste
- Bearbeiten in der App, **einschließlich „letzten Eintrag bearbeiten“** (die `##`-Funktion von gtimelog)
- Flatpak (siehe Abschnitt 11)
- Signierte Pakete
- Mobile Apps, Server, Mehrbenutzerbetrieb, Rechnungen
- Verschachtelte Kategorien

**Anti-Ziele.** Diese Ergebnisse sind Fehlschläge, auch wenn sonst alles funktioniert:
- Datenverlust oder unbemerktes Umschreiben der Logdatei
- eine Datei, die gtimelog danach nicht mehr lesen kann
- neue Syntax im Dateiformat
- zusätzliche Laufzeitumgebungen unter Windows
- Eintragen langsamer als in gtimelog
- eine Entwicklung hin zu „Timer vorher starten“

## 3. Rahmenbedingungen

- **Lizenz:** Apache-2.0. gtimelog steht unter der GPL-2. Deshalb werden weder Code noch Testdaten übernommen. Das Verhalten wird anhand des Briefings neu implementiert. Bei Unklarheiten darf das *Verhalten* im Quellcode von gtimelog nachgelesen werden (`src/gtimelog/timelog.py`), abgeschrieben wird aber nichts.
- **Parallelbetrieb:** Der Auftraggeber benutzt gtimelog und rs-timelog eine Zeit lang auf **derselben Datei**, wenn auch nicht gleichzeitig. Die Datei kann sich also jederzeit von außen ändern.
- **Lokale Datei:** Die Logdatei liegt lokal und wird **nicht** zwischen Rechnern abgeglichen. Für Sync-Programme wie Nextcloud oder Dropbox braucht es deshalb keine Absicherungen, etwa gegen Konfliktkopien.
- **Einstellungen in gtimelog:** Soweit der Auftraggeber weiß, nutzt er die Standardwerte.
- **Abnahme:** Der Auftraggeber testet zuerst auf macOS, nutzt im Alltag aber Ubuntu und GNOME. Windows und Linux werden vor allem über CI und automatische Tests abgenommen.
- **DevContainer:** Er liegt in `.devcontainer/` und baut Linux nativ sowie Windows x86_64 als Cross-Build (nur NSIS, kein MSI, nicht ausführbar). macOS lässt sich darin nicht bauen. Lokale Builds sind unsigniert, das nimmt der Auftraggeber in Kauf. Offizielle Builds entstehen ausschließlich in der CI.
- **Namen:** `rs-timelog`, Repository `github.com/sercxanto/rs-timelog` (öffentlich), Bundle-ID `io.github.sercxanto.rs-timelog`.

## 4. Bauweisen

Vorgegeben war: Rust und Tauri 2, die Oberfläche in Web-Technik. Flutter, Slint und Wails wurden schon vor der Session geprüft und verworfen. Offen war, womit die Web-Oberfläche gebaut wird.

| Variante | Für | Gegen |
|---|---|---|
| **A. React + TypeScript** (gewählt) | Agenten sind darin am zuverlässigsten, das Ökosystem ist das größte (i18n, Tabellen, Tastatur). Das Gelernte lässt sich am besten auf andere Projekte übertragen. | Mehr Code und ein größeres Paket. Das fällt kaum ins Gewicht, weil niemand den Code lesen muss und die App lokal läuft. |
| B. Svelte 5 + TypeScript | Schlanker, in der Tauri-Welt beliebt | Agenten mischen die Schreibweisen von Svelte 4 und 5. Solche Fehler fallen ohne Codelesen schwer auf. |
| C. Leptos (Oberfläche in Rust) | Eine einzige Sprache, kein Node | Kleines Ökosystem, langsame Builds, Agenten darin unsicher. Widerspricht dem Ziel „taugt für Mittelgroßes“. |
| verworfen: TypeScript ohne Framework | Minimal | Wird bei Berichten, Einstellungen und i18n unübersichtlich und passt nicht zum Zweck des Experiments. |

**Entscheidung des Auftraggebers: A, React + TypeScript.**

## 5. Architektur

Ein Cargo-Workspace mit dem Frontend daneben:

```
rs-timelog/
├─ crates/
│  ├─ timelog-core/   reine Fachlogik, keine Abhängigkeit zu Tauri
│  └─ timelog-cli/    Befehl zum Abgleich der Summen (Binary rs-timelog-cli)
├─ app/
│  ├─ src-tauri/      Tauri-Hülle (Rust)
│  └─ src/            React + TypeScript (Vite)
└─ docs/
```

- **`timelog-core`** enthält alles Fachliche:
  - Parsen inklusive Diagnose, also ungültige und unsortierte Zeilen mit Zeilennummer
  - Einordnung nach Tag mit virtueller Mitternacht, Dauer, Art des Eintrags (Arbeit, Pause, ignoriert), Kategorie, Tags
  - Summen für Tag, Woche und Monat, Fußzeilenwerte, Ansichten und Berichte
  - Auswerten der Zeitkorrektur (`10:30`, `-15`, `+N`)
  - Auto-Vervollständigung (Kandidaten, Subsequenz-Suche, Verlauf für Bild↑/Bild↓)
  - Formatieren der Zeile, die angehängt werden soll

  Die „aktuelle Zeit“ und die Einstellungen werden immer als Parameter übergeben. Der Core macht keine Ein- und Ausgabe außer über Funktionen, die Bytes entgegennehmen oder zurückgeben. Dateizugriff und Überwachung liegen in einem dünnen Modul in der App bzw. in der CLI. Später ist darauf auch eine Oberfläche fürs Terminal möglich.
- **`timelog-cli`** liest eine Datei und gibt Tages-, Wochen- und Monatssummen aus. Damit gleicht der Auftraggeber die Werte seiner echten Datei mit gtimelog ab, ohne dass die Datei ins Repository muss. Mit `--date` lässt sich ein Stichtag setzen. Die Ausgabe ist so gestaltet, dass man sie leicht mit gtimelog vergleichen kann. **(Builder-Entscheidung)**: Das genaue Ausgabeformat legt der Builder fest.
- **Tauri-Hülle** (`app/src-tauri`): Dateizugriff, Dateiüberwachung, Öffnen im Editor, Fenster, Taskleiste, Autostart, Einstellungen, eine einzige Instanz. Sie stellt Befehle bereit und sendet Ereignisse wie „Datei hat sich geändert“.
- **Oberfläche** (`app/src`): Sie stellt nur dar und berechnet nichts. Summen, Dauern, Gruppierungen und Vorschläge zur Vervollständigung kommen fertig aus Rust.
- **Typen:** Die TypeScript-Typen der Befehle und Ereignisse werden aus Rust erzeugt. Ein CI-Schritt prüft, dass die erzeugten Dateien aktuell sind. **(Builder-Entscheidung)**: Werkzeug ist z. B. `tauri-specta` oder `ts-rs`.

## 6. Umgang mit der Logdatei

Ziel ist, dass gtimelog die Datei immer weiter lesen kann und nie etwas unbemerkt verloren geht.

- **Lesen**
  - Ein BOM am Anfang wird ignoriert.
  - Ungültiges UTF-8 wird toleriert und mit Ersatzzeichen angezeigt.
  - Zeilenenden LF und CRLF, auch gemischt, werden akzeptiert.
- **Diagnose statt Stille**
  - Ungültige Zeilen behandelt der Core wie gtimelog, sie zählen also nicht. Das gilt nicht für Leerzeilen und `#`-Kommentare.
  - Unsortierte Zeilen werden wie in gtimelog nach Zeit sortiert.
  - Beides meldet die App in einem Hinweisbereich mit Zeilennummern, z. B. ein ausklappbares Banner über der Liste. **(Builder-Entscheidung)** zur Darstellung.
  - Die Datei wird deswegen **nie** verändert.
- **Anhängen**
  - Direkt vor jedem Anhängen wird die Datei frisch gelesen. Auf diesem frischen Stand werden die Zeitkorrektur geprüft und die Leerzeile vor einem neuen Tag bestimmt.
  - Geschrieben wird ausschließlich am Dateiende, im Append-Modus und mit einem einzigen Schreibaufruf.
  - Fehlt am Dateiende ein Zeilenumbruch, wird er vor der neuen Zeile ergänzt.
  - Das Zeilenende folgt dem vorhandenen Stil der Datei.
  - Eine neue, leere Datei bekommt das Zeilenende des Systems, also CRLF unter Windows und sonst LF. Das entspricht dem, was gtimelog auf dem jeweiligen System schreiben würde. **(Builder-Entscheidung)**
  - Geschrieben wird immer UTF-8 ohne BOM.
  - Schlägt das Schreiben fehl, bleibt der Text im Eingabefeld, und die App zeigt einen Fehler.
- **Ausnahme: Archivieren.** Auf Wunsch des Auftraggebers darf die App die Logdatei an genau einer Stelle kürzen, nämlich beim Archivieren alter Monate. Dabei ersetzt sie den Inhalt der Datei an Ort und Stelle, nach einer Sicherungskopie und mit einer Markierung für den Fall eines Abbruchs. Alles andere ändert die Datei weiterhin nur durch Anhängen. Der Ablauf steht im [Entwurf zum Archivieren](2026-12-08-archive-design.md).
- **Neu einlesen** passiert bei jeder Änderung durch die Dateiüberwachung, beim Fokussieren des Fensters und vor dem Anhängen.
- **Dateiüberwachung:** Überwacht wird der **Ordner**, nicht nur die Datei, denn Editoren und Sync-Programme ersetzen Dateien oft per Umbenennen. Änderungen werden kurz entprellt. **(Builder-Entscheidung)**
- **Editor:** Die App öffnet die Datei mit dem Standardprogramm des Systems und wartet nicht darauf. Änderungen erkennt die Dateiüberwachung.
- **Pfad der Datei**
  - Gesucht wird wie bei gtimelog auf allen Systemen: `$GTIMELOG_HOME`, dann `~/.gtimelog/` (falls vorhanden), sonst `$XDG_DATA_HOME/gtimelog/` bzw. `~/.local/share/gtimelog/`. Der Dateiname ist `timelog.txt`.
  - Leere Variablen: Ist `GTIMELOG_HOME` gesetzt, aber leer, gilt wie bei gtimelog 0.12 der XDG-Ort, und `~/.gtimelog/` wird nicht berücksichtigt. Eine leere XDG-Variable zählt als nicht gesetzt.
  - In den Einstellungen lässt sich ein eigener Pfad festlegen.
- **Erster Start**
  - Ab Etappe 1 kann man im Dialog des ersten Starts auch eine beliebige Datei auswählen. Hintergrund: Unter macOS sieht eine App, die über das Dock gestartet wird, keine Umgebungsvariablen aus der Shell, also auch kein `$GTIMELOG_HOME`. **(Builder-Entscheidung)**
  - Findet die App an den bekannten Orten eine vorhandene Datei, schlägt sie diese vor.
  - Sonst bietet sie an, eine neue Datei am Standardort anzulegen, nämlich dort, wo die Suche von gtimelog selbst nachsehen würde. So findet auch ein später installiertes gtimelog die Datei. **(Builder-Entscheidung)**, vom Auftraggeber am 2026-11-28 bestätigt.
- **Sommer- und Winterzeit** werden naiv behandelt wie in gtimelog: lokale Uhrzeit ohne Zeitzone.

## 7. Hauptfenster und Bedienung

Typischer Ablauf beim Auftraggeber: Er klickt auf das angeheftete Symbol im Dock, sieht sich die Einträge des Tages an und tippt dann den neuen Eintrag. Das Fenster verhält sich wie in gtimelog.

```
┌─ rs-timelog ─────────── ◀  Heute  ▶   [Chronologisch ▾]  🔍  ≡ ┐
│ 08:30          arrived                                         │
│ 09:15   0:45   Projekt A: Review                               │
│ 10:00   0:45   Mail                                            │
│ 10:20   0:20   Kaffee **                                       │
│                                                                │
│ ┌──────────────────────────────────────────────┐               │
│ │ ▌                                            │ [Eintragen]   │
│ └──────────────────────────────────────────────┘               │
│ Heute: 1:30 Arbeit, 0:20 Pause · Woche: 22:40 (Ø 7:33)         │
│ Noch übrig: 6:20 (bis ca. 16:40)                               │
└────────────────────────────────────────────────────────────────┘
```

- **Fokus:** Sobald das Fenster nach vorn kommt, beim Start, über Dock oder Taskleiste, steht der Cursor im Eingabefeld.
- **Eine Instanz:** Ein zweiter Start holt das vorhandene Fenster nach vorn.
- **Start:** Die App startet so schnell, dass ein Klick im Dock sich nicht wie Warten anfühlt. Richtwert: Das Fenster ist auf einem aktuellen Rechner in unter 1 s bedienbar. **(Builder-Entscheidung)**
- **Liste:** Standardmäßig zeigt sie den heutigen (virtuellen) Tag chronologisch.
- **Kopfleiste:**
  - Tag vor und zurück, „Heute“
  - Ansicht wählen: chronologisch, nach Titel gruppiert, nach Kategorie
  - Zeitraum: Tag, Woche, Monat
  - Suchfilter
  - Menü
- **Eingabe:** Enter trägt ein. Die Zeitkorrektur und alle Regeln dazu verhalten sich exakt wie im Briefing beschrieben.
- **Auto-Vervollständigung**
  - Während des Tippens erscheint eine Vorschlagsliste mit Subsequenz-Suche ohne Groß-/Kleinschreibung über höchstens 1000 frühere Einträge ohne Doppelte.
  - Bild↑/Bild↓ blättert durch frühere Einträge, die mit dem Getippten beginnen.
  - Ein Präfix zur Zeitkorrektur bleibt beim Vervollständigen erhalten.
  - Tastaturbedienung und Aussehen der Liste orientieren sich an gtimelog.
  - Die Suche läuft in Rust. Der Aufruf je Tastendruck muss sich verzögerungsfrei anfühlen, sonst wird zwischengespeichert. **(Builder-Entscheidung)**
- **Fußzeile:**
  - Arbeit und Pausen von heute
  - Wochensumme und Durchschnitt pro Tag mit Einträgen
  - „Noch übrig“ mit voraussichtlicher Uhrzeit: Tagesziel (Standard 8 h) minus Arbeit minus die Zeit seit dem letzten Eintrag. Die laufende Zeit zählt nicht mit, wenn der eingetippte Text `**` enthält. Die Fußzeile aktualisiert sich deshalb beim Tippen und mindestens einmal pro Minute.
  - optional ein Ziel für die Anwesenheit
- **Menü:**
  - Datei im Editor öffnen
  - Neu einlesen
  - Berichte
  - Einstellungen
  - Über
  - Beenden

## 8. Ansichten und Berichte

- **Ansichten** im Hauptfenster: chronologisch, nach Titel gruppiert, nach Kategorie. Zeitraum Tag, Woche oder Monat, mit Suchfilter.
- **Berichte**
  - Zeiträume: täglich, wöchentlich, monatlich und frei wählbar
  - Stile: „plain“ und „categorized“, mit Abschnitten für Kategorien und Tags wie in gtimelog
  - Statt E-Mail gibt es „In die Zwischenablage kopieren“ und „Als Datei speichern“.
  - Ein CSV-Export ist erwünscht, aber optional und darf hinter Etappe 3 rutschen. **(Builder-Entscheidung)** zum genauen Spaltenformat.
- Die Berichtstexte erzeugt der Core.
- **Kopf des Berichts:** Die E-Mail-Kopfzeilen von gtimelog (`To:`, `Subject:`) entfallen, weil es keinen E-Mail-Versand gibt. Die Betreffzeile wird zur übersetzten Überschrift des Berichts, z. B. „Wochenbericht für Max (KW 48)“. Ist der Name leer, entfällt „für …“. **(Builder-Entscheidung)**
- **(Builder-Entscheidung):** Berichte erscheinen in einem eigenen Dialog oder Fenster mit Vorschau.

## 9. Taskleiste, Autostart, Einstellungen, Sprache

- **Taskleisten-Symbol** (Tray)
  - Klick: Fenster zeigen bzw. nach vorn holen
  - Menü: Fenster zeigen, Datei im Editor öffnen, Beenden
  - Linux nutzt AppIndicator bzw. StatusNotifier. GNOME zeigt das Symbol nur mit der AppIndicator-Erweiterung. Die App ist deshalb ohne Symbol voll benutzbar.
- **Fenster schließen**
  - „Schließen in die Taskleiste“ ist eine Einstellung und standardmäßig **aus**. Schließen beendet die App dann unter Windows und Linux.
  - Unter macOS gilt die Konvention des Systems: Das Fenster schließt, die App bleibt im Dock, und ein Klick auf das Dock-Symbol öffnet das Fenster wieder. Cmd+Q beendet die App. **(Builder-Entscheidung)**
- **Autostart:** eine Einstellung, standardmäßig aus, umgesetzt über `tauri-plugin-autostart`.
- **Einstellungen:** Wunsch des Auftraggebers: Die Einstellungen entsprechen denen von gtimelog, ein anderes Format der Datei ist in Ordnung.
  - **Aus gtimelog übernommen**, sofern die zugehörige Funktion in Version 1 enthalten ist. Namen und Standardwerte stammen aus dem GSettings-Schema `org.gtimelog` von gtimelog 0.12:

    | gtimelog-Schlüssel | Standard | Bedeutung |
    |---|---|---|
    | `hours` | 8 | Tagesziel Arbeit für „Noch übrig“ |
    | `office-hours` | 9 | Ziel für die Anwesenheit inklusive Pausen |
    | `virtual-midnight` | 02:00 | Uhrzeit, ab der ein neuer Tag beginnt |
    | `detail-level` | chronological | Ansicht im Hauptfenster: chronologisch, gruppiert, Zusammenfassung |
    | `log-order` | start-time | Reihenfolge in der Ansicht. Die erlaubten Werte prüft der Builder im Schema nach. |
    | `report-style` | plain | Stil der Berichte: plain oder categorized |
    | `name` | (leer) | Name in der Überschrift der Berichte. gtimelog nimmt „Anonymous“, das wird als leer übernommen. |
    | `gtk-completion` | an | Auto-Vervollständigung an oder aus |

  - **Bewusst nicht übernommen**, weil die Funktion nicht in Version 1 ist: E-Mail (`sender`, `list-email`, `mail-protocol`, `smtp-*`) und Aufgabenliste (`show-task-pane`, `task-pane-position`, `remote-task-list`, `task-list-url`, `task-list-edit-url`).
  - Fenstergröße und -position merkt sich die App selbst, wie `window-size` und `window-position` in gtimelog. Das gehört nicht in den Einstellungsdialog.
  - **Zusätzlich in rs-timelog:** Pfad der Logdatei, Sprache, Autostart, Schließen in die Taskleiste.
  - **Speicherort:** eine eigene Datei im Konfigurationsordner des Systems, **nicht** in der Logdatei. In die Einstellungen von gtimelog schreibt rs-timelog nie. **(Builder-Entscheidung)** zum Format.
- **Übernahme beim ersten Start** (Wunsch des Auftraggebers)
  - Gibt es noch keine Einstellungsdatei, liest rs-timelog die Werte von gtimelog **einmalig und nur lesend**, in dieser Reihenfolge:
    1. **GSettings** `org.gtimelog`, falls auf dem System vorhanden. Das ist der Speicherort von gtimelog 0.12, normalerweise unter Linux. Gelesen wird z. B. über die Kommandozeile `gsettings` oder eine GIO-Anbindung. **(Builder-Entscheidung)** Fehlt das Schema oder schlägt das Lesen fehl, geht es mit Schritt 2 weiter. Auf Windows wird GSettings nicht gelesen (OP-030, 2026-12-10).
    2. sonst die alte Datei **`gtimelogrc`**: INI-Format mit dem Abschnitt `[gtimelog]`. Sie liegt in `$GTIMELOG_HOME`, sonst in `~/.gtimelog/` (falls vorhanden), sonst in `$XDG_CONFIG_HOME/gtimelog/` bzw. `~/.config/gtimelog/`. Diese Suche gilt auf allen Systemen. Für leere Variablen gilt dasselbe wie bei der Logdatei (Abschnitt 6): Ist `GTIMELOG_HOME` gesetzt, aber leer, gilt der XDG-Ort, und `~/.gtimelog/` wird nicht berücksichtigt. Eine leere XDG-Variable zählt als nicht gesetzt. Die Schlüsselnamen mischen `-` und `_` (z. B. `virtual_midnight`, `office-hours`, `report_style`). `chronological` und `summary_view` ergeben zusammen `detail-level`.
    3. sonst die Standardwerte aus der Tabelle.
  - Formate in gtimelog: Bei GSettings ist `virtual-midnight` ein Zahlenpaar (Stunde, Minute), in `gtimelogrc` ein Text `HH:MM`. `hours` und `office-hours` sind Kommazahlen.
  - Der Dialog des ersten Starts zeigt, woher die Werte kommen und welche übernommen wurden. Danach gelten nur noch die eigenen Einstellungen.
  - Die Übernahme der Einstellungen gehört zu Etappe 1, zusammen mit der Suche nach der Logdatei. Die Summen hängen von der virtuellen Mitternacht ab, und Kriterium 2 soll früh prüfbar sein.
  - Die Datei gibt es **ab Etappe 1**. Bis zum Einstellungsdialog in Etappe 4 bearbeitet man sie von Hand. `timelog-cli` versteht dieselben Werte auch als Optionen. **(Builder-Entscheidung)**
- **Sprache:** Englisch und Deutsch. Standard ist die Systemsprache, Rückfall auf Englisch. Die Berichte werden ebenfalls übersetzt, Inhalte aus der Logdatei natürlich nicht. **(Builder-Entscheidung):** Bibliothek z. B. `react-i18next`.

## 10. Tests und Qualität

- **Core:** Unit-Tests für jede Regel aus dem Briefing. Als Fixtures dienen selbst geschriebene Dateien, keine Testdaten aus gtimelog. Grenzfälle:
  - virtuelle Mitternacht, Monats- und Jahreswechsel
  - `**` und `***` im Text und in den Tags
  - `:` am Titelende, ungültige und unsortierte Zeilen
  - BOM, CRLF, fehlender Zeilenumbruch am Ende, ungültiges UTF-8
  - Grenzen der Zeitkorrektur
  - Property-Tests, wo sie sich anbieten, z. B. „Parsen und Formatieren ändern einen Eintrag nicht“.
- **Kompatibilitätstest gegen gtimelog** **(Builder-Entscheidung)**
  - Ein CI-Job auf Linux installiert gtimelog aus PyPI und nutzt dessen Python-Bibliothek nur als Prüfinstanz.
  - Er vergleicht für erzeugte Testdateien die Summen von gtimelog mit denen von `timelog-cli`.
  - Er prüft außerdem, dass gtimelog Dateien, an die rs-timelog angehängt hat, vollständig und richtig liest.
  - Code von gtimelog wird weder kopiert noch mitgeliefert. Der Test sichert die Erfolgskriterien 2 und 3 automatisch ab.
- **Oberfläche:** Komponententests mit Vitest. Auf Linux und Windows laufen in der CI Ende-zu-Ende-Tests der gebauten App mit `tauri-driver` und WebDriver: Starten, Eintragen, Vervollständigen, Neu einlesen nach einer Änderung von außen. Unter macOS gibt es dafür keine Unterstützung, dort testet der Auftraggeber selbst.
- **Lint:** `cargo fmt --check`, `cargo clippy -D warnings`, ESLint, Prettier, `tsc --noEmit`.

## 11. Pakete, CI und Releases

- **Pakete je System**
  - **Windows x86_64:** NSIS-Installer, der WebView2 bei Bedarf nachlädt (Tauri-Standard „downloadBootstrapper“), dazu eine portable `.exe`. Kein MSI. **(Builder-Entscheidung)**
  - **Linux x86_64:** `.deb` als Installer (im Dock anheftbar), dazu eine AppImage als Variante ohne Installation. Gebaut wird auf dem ältesten unterstützten Ubuntu-Runner, damit die glibc-Anforderung niedrig bleibt.
  - **macOS:** `.dmg` als Installer, dazu `.app` als ZIP. Als Universal Binary für Apple Silicon und Intel. **(Builder-Entscheidung)**
- **macOS-Signatur:** Pakete aus der CI bekommen eine **Ad-hoc-Signatur** (`signingIdentity: "-"`). Eine Notarisierung und ein Apple-Zertifikat gibt es nicht. macOS kann eine heruntergeladene App deshalb trotz der Signatur als „beschädigt“ bezeichnen, so geschehen auf dem Mac des Auftraggebers am 2026-11-28. Dann hilft es, die Quarantäne-Markierung des Downloads zu entfernen (`xattr -dr com.apple.quarantine`).
- **README** für Nutzer:
  - Installation je System
  - Warnungen von SmartScreen und Gatekeeper und wie man sie umgeht (seit macOS 15 über Systemeinstellungen → Datenschutz & Sicherheit, bei der Meldung „beschädigt“ durch Entfernen der Quarantäne-Markierung)
  - AppImage ins Dock bzw. Menü einbinden, z. B. mit „Gear Lever“
  - Hinweis auf WebView2 bei der portablen Exe
  - ein Satz zum Unterschied zu `rtimelog`, das ein inkompatibles Format nutzt
- **CI** (GitHub Actions) auf Linux, Windows und macOS:
  - Auslöser sind Pull Requests, Pushes auf `main` und Versions-Tags. Pushes und Pull Requests, die nur Dokumentation ändern (Markdown-Dateien, `docs/`, `LICENSE`), lösen keinen Lauf aus; Tags lösen immer einen aus. Vom Auftraggeber am 2026-11-28 so entschieden.
  - Lint, Tests und Build aller Pakete
  - Die Pakete werden als Artefakte hochgeladen. Das sind die Testversionen jeder Etappe.
  - Der Kompatibilitätstest gegen gtimelog und die Ende-zu-Ende-Tests laufen wie in Abschnitt 10 beschrieben.
- **Release:** Ein Tag `v*` erzeugt ein GitHub-Release mit allen Paketen, z. B. über `tauri-action`. Die Version steht an einer Stelle und wird in alle Manifeste übernommen. **(Builder-Entscheidung)** zum Mechanismus.
- **Versionsreihe:** Veröffentlichungen bleiben vorerst bei `0.x`. Über einen späteren Wechsel auf `1.0.0` entscheidet der Auftraggeber separat.
- **Dependabot** für Cargo, npm und GitHub Actions.
- **Mitwirkenden-Doku:** Es gibt nur eine, `CONTRIBUTING.md`. Sie richtet sich an Menschen und Agenten und erklärt Aufbau, Befehle, Tests, Regeln zum Dateiformat und die Clean-Room-Regel für gtimelog. `AGENTS.md` und `CLAUDE.md` verweisen nur darauf und wiederholen nichts.
- **Später, nach Version 1:** Flatpak mit Flathub als Ziel. Das ist eine eigene Etappe, weil die Sandbox Freigaben für die Logdatei und eigene Wege für Editor, Taskleiste und Autostart braucht.

## 12. Etappen

Jede Etappe endet mit installierbaren Testversionen aus der CI für alle drei Systeme.

1. **Fundament**
   - Workspace, Core mit Parsen, Diagnose, Tagesgrenzen und Summen
   - `timelog-cli` für den Abgleich der Summen, damit Kriterium 2 früh geprüft werden kann
   - Hauptfenster mit Tagesliste und einfachem Eingabefeld ohne Vervollständigung, Anhängen nach den Regeln aus Abschnitt 6
   - Datei im Editor öffnen, Dateiüberwachung, Suche des Pfads und erster Start mit Auswahl der Datei
   - Einstellungsdatei, die man von Hand bearbeitet, mit einmaliger Übernahme aus gtimelog
   - CI mit allen Paketen, Kompatibilitätstest gegen gtimelog
   - README und `CONTRIBUTING.md` als Grundgerüst, Lizenz, Dependabot
2. **Eingabe komplett:** Auto-Vervollständigung, Zeitkorrektur, Fußzeile mit allen Werten, eine einzige Instanz, Fokusverhalten, Ende-zu-Ende-Tests.
3. **Ansichten und Berichte:** gruppierte und Kategorie-Ansicht, Woche und Monat, Suchfilter, Berichte mit Zwischenablage und Speichern, optional CSV.
4. **Abschluss:** Taskleiste, Autostart, Einstellungsdialog, Übersetzungen EN/DE, fertige README und Abnahme der CI-Testpakete. Ein Release ist eine separate Entscheidung.

Für jede Etappe entsteht ein eigener Arbeitsplan.

## 13. Dem Builder überlassen

Alles, was oben als **(Builder-Entscheidung)** markiert ist. Dazu gehören außerdem:
- die Wahl der Crates, etwa für Dateiüberwachung, Zeitrechnung und Einstellungen
- Komponentenbibliothek und Styling der Oberfläche, solange sie schlicht ist und sich an gtimelog orientiert
- die Gestaltung der Tauri-Befehle und Ereignisse
- die Ausgestaltung der Tests

Leitplanken bleiben die Grundregel aus Abschnitt 1 und die Anti-Ziele.
