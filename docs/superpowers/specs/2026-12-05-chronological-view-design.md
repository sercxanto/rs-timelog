# Chronological view and entry field

Approved on December 5, 2026. Someone familiar with gtimelog should be able to scan the list and see how long each activity took and which hours it covered. The time since the last entry belongs next to the field where the user records the next activity.

## What the user sees

The heading between the navigation arrows shows the selected virtual day's weekday, full date and ISO week number in the selected language. This example uses fictional entries.

```text
◀   Wednesday, June 3, 2026 · Week 23   ▶

0 h 0 min     (09:00–09:00)   Start of day
0 h 35 min    (09:00–09:35)   Draw a sketch
0 h 10 min    (09:35–09:45)   Coffee break **

[Daily totals and time left]

0 h 12 min    [Enter a new activity …              ] [Add]
```

In the chronological day, week and month views, durations appear in orange, time ranges in green and activity text in the usual text color. All three cells of a break row appear in gray. The first entry of each virtual day has a duration of zero and shows the same start and end time. Search results show each activity's original interval.

The daily totals and time left appear below the list. Durations use hours and minutes. Clock times such as the projected end of the working day use `HH:MM`. The bottom row contains the time since the last entry, the entry field and the button labeled “Add” in English or “Hinzufügen” in German. The elapsed time appears once the current virtual day has an entry.

## Approach

Use the existing chronological list for all three periods so that a user sees the same interval for an activity when switching between day, week and month. The Rust core already determines the start of each activity before filtering. Pass that start time to the interface so a search can hide the preceding entry and still show the correct interval.

Choose legible shades for both light and dark themes during implementation. Use fictional data for every example, test and illustration for this change.
