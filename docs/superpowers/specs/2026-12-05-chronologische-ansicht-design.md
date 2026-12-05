# Chronologische Ansicht und Eingabezeile

Freigegeben am 5. Dezember 2026. Die Zeitliste soll sich für jemanden, der von gtimelog kommt, auf einen Blick lesen lassen. Jede Dauer steht neben dem Zeitraum, zu dem sie gehört. Die laufende Dauer steht dort, wo man die nächste Tätigkeit einträgt.

## Darstellung

Die Tagesüberschrift zwischen den Navigationspfeilen zeigt den ausgewählten virtuellen Tag mit Wochentag, ausgeschriebenem Datum und ISO-Kalenderwoche in der eingestellten Sprache. Beispiel mit erfundenen Daten:

```text
◀   Mittwoch, 3. Juni 2026 · KW 23   ▶

0 h 0 min     (09:00–09:00)   Tagesbeginn
0 h 35 min    (09:00–09:35)   Skizze zeichnen
0 h 10 min    (09:35–09:45)   Kaffeepause **

[Tagessummen und Restzeit]

0 h 12 min    [Neue Tätigkeit eingeben …          ] [Hinzufügen]
```

In der chronologischen Tages-, Wochen- und Monatsliste stehen die Dauern in Orange, die eingeklammerten Uhrzeiten in Grün und die Tätigkeit in der normalen Textfarbe. Pausenzeilen sind durchgehend grau. Beim ersten Eintrag jedes virtuellen Tages sind Anfang und Ende gleich. Eine Suche zeigt den ursprünglichen Zeitraum jedes Treffers.

Unter der Tagesliste stehen die bisherigen Summen und Restzeitangaben mit Dauern in Stunden und Minuten. Uhrzeiten wie das voraussichtliche Arbeitsende behalten die Form `HH:MM`. Unten folgen die laufende Dauer seit dem letzten Eintrag, das Eingabefeld und die Schaltfläche „Hinzufügen“ bzw. „Add“. Die laufende Dauer erscheint, sobald es für heute einen Eintrag gibt.

## Lösungsweg

Die vorhandene chronologische Liste wird für alle drei Zeiträume angepasst. Eine separate Tagesliste würde dieselben Einträge je nach Zeitraum unterschiedlich darstellen. Der Rust-Core kennt den tatsächlichen Beginn eines Eintrags bereits vor der Suche. Die App reicht ihn an die Oberfläche weiter, sodass auch bei ausgeblendeten Vorgängerzeilen die richtigen Uhrzeiten erscheinen.

Die Auswahl lesbarer Farbtöne für helles und dunkles Erscheinungsbild bleibt der Umsetzung überlassen. Sämtliche Beispiele, Testdaten und Abbildungen für diese Änderung sind frei erfunden.
