# Crayon-API-Referenz

Lua-Globals, die von Crayon ausgeführten Skripten zur Verfügung stehen. Skripte können `.lua`-Dateien oder `.crayon`-Dateien sein (siehe `CRAYONLANG.md`). Unter macOS ist diese Referenz außerdem unter **Hilfe > Lua-API-Referenz** verfügbar.

## Editor und das Umblättern der Seite

Jedes Dokument lebt in einem eigenen Fenster, und jedes Fenster ist ein Blatt Papier. Die Vorderseite ist die Zeichnung; die Rückseite ist ein Editor für das Skript dieses Fensters. ESC dreht die Seite mit einer leichten Perspektive um ihre vertikale Mitte. Wenn du den Editor mit ESC verlässt, wird der Puffer auf einer frischen Seite ausgeführt, sodass du das Ergebnis auf der Vorderseite siehst.

- Ein Skript, das auf der Befehlszeile übergeben wird, läuft sofort und startet mit der Zeichenseite oben. Der Editor enthält seinen Quelltext.
- Ohne Skript startet Crayon ein Fenster auf der Rückseite des Editors mit einem kleinen Startprogramm.
- Neues Crayon, Neues Lua, Öffnen… sowie Dokumente aus dem Finder oder über `open` öffnen jeweils ein neues Fenster; wenn du eine bereits geöffnete Datei öffnest, wird stattdessen ihr Fenster fokussiert.
- Nur das fokussierte Fenster führt Lua aus, animiert, spielt Audio ab und lässt die Eingabemarke blinken. Nicht fokussierte Fenster bleiben auf ihrem letzten Bild stehen und ihr Audio stoppt; sie laufen weiter, sobald sie fokussiert werden. Von Skripten erstellte Menüs folgen dem fokussierten Fenster. Die Einstellungsoption **Ohne Fokus weiterlaufen** lässt stattdessen jedes Fenster laufen, solange Crayon die aktive App ist (Eingabe und Menüs bleiben weiterhin auf das fokussierte Fenster bezogen).
- **Crayon > Einstellungen…** (Cmd+,) öffnet einen nativen Bereich, der bei jeder Änderung automatisch sichert: Papiertextur, Gamepad, Audioausgabe, Textgröße des Editors, Verhalten von Fenstern im Hintergrund und Gesamtlautstärken für Musik und Soundeffekte. Änderungen gelten sofort für alle geöffneten Fenster und bleiben in `~/Library/Application Support/Crayon/preferences.toml` erhalten. Das Standardpapier heißt in den Einstellungen **Papier**, wird intern aber als `subtle` gespeichert; `--paper` überschreibt die gespeicherte Auswahl für einen Start.
- Jedes Fenster hat seinen eigenen Editor (Zeilennummern, Syntaxfarben, Auswahl, Rückgängig/Wiederholen, Eingabemarke) und seine eigenen Einstellungen. Der Editor bearbeitet jeweils eine Datei; es gibt keine Tabs.
- Sichern/Sichern unter betreffen das fokussierte Fenster. Fenster schließen bietet an, die Änderungen dieses Fensters zu sichern, und schließt es dann. Unter macOS läuft die App ohne Fenster weiter (Dock/Neu/Öffnen öffnet wieder eines); andere Plattformen beenden sich mit dem letzten Fenster. Beenden fragt für jedes geänderte Fenster nach und bricht bei Abbrechen ab.
- Wenn eine Ausführung fehlschlägt, dreht sich dieses Fenster zurück zu seinem Editor, die betroffene Quellzeile wird eingefärbt und die Erklärung erscheint in einem großformatigen Feld direkt unter dieser Zeile. Fehler ohne Quellzeile erscheinen in einer Leiste am unteren Rand. Bei Kompilierungsfehlern bleibst du im Editor, statt zu einer leeren Zeichnung umzublättern.
- ESC ist für das Umblättern reserviert und wird nicht an `key("escape")` von Skripten übergeben.

`print` und gültige `help`-Ausgaben werden im Fenster-Editor nicht angezeigt; sie erscheinen nur bei Kommandozeilenstarts im Terminal. Fehler mit Quellzeile erscheinen unter dieser Zeile, alle anderen in einer Leiste am unteren Rand. `help` schreibt die flache `.crayon`-Referenz; reine Lua-Themen wie `menu`, `music`, `text.*` und `window` werden als Fehler gemeldet.

Das Menü **Einfügen** des Editors bietet eine Farbauswahl und eine durchsuchbare X11-Palette (nur macOS) sowie Sprach- und Zeichnungs-/Text-API-Fragmente. Fragmente folgen der Sprache und Locale des Skripts, ersetzen die Auswahl und werden in einem Schritt rückgängig gemacht.

## Handbuch

Unter macOS öffnet **Hilfe > Crayon-Handbuch** eine scrollbare Markdown-Anleitung in einem eigenen Fenster. Sie führt in die Programmierung ein, erklärt die `.crayon`-Sprache mit Tabellen und Beispielen und baut eine animierte Szene mit Haus und Familie. Das Handbuchfenster kann mit Cmd+W geschlossen werden; die Dokumentfenster bleiben geöffnet.

## API-Versionierung und Lokalisierung


Version 1 verwendet die aktuellen Namen (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) und die benannten Gamepad-Fronttasten (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); die alten Schreibweisen mit Unterstrich und die Ein-Buchstaben-Tastennamen sind keine Aliase. Die dokumentierten Aliase `plot`/`rect`/`fullrect` bleiben Teil von v1. Version 2 fügt die Aufrufe `language()` und `cursor()`, die Befehle `ellipse`/`fullellipse` (mit den nur englischen Aliasen `oval`/`fulloval`), die `attack`/`release`-Hüllkurvenargumente von `playnote` und die Bild-API hinzu; in Version 1 sind diese Namen nicht reserviert und können als gewöhnliche Bezeichner verwendet werden.

Ein gehostetes Projekt kann ein Vokabular in der Tabelle `[localization.language]` von `manifest.toml` deklarieren: kanonisches Wort -> lokalisiertes Wort. Diese Aliase gelten für jedes Skript des Projekts, sind in Variablennamen reserviert und ersetzen das englische kanonische Wort für diesen Begriff. Das Feld `locale` des Manifests ist nur Metadaten. Die eingebetteten Sprachdateien sind die Übersetzungen der App-Oberfläche und die Quelle, aus der der Editor Vokabular vorschlägt. Farben, Notennamen und Cursornamen bleiben kanonisches Englisch. Die flache `.crayon`-Hilfe und API-Fehler folgen dem Projektvokabular.

`.lua`-Skripte in einem Projekt verwenden die API-Version des Manifests, bleiben aber für Codewörter nur Englisch. Sie behalten die echten Globals, eingehüllt in einen versionsbewussten Proxy, der entfernte API-Namen meldet und versionsgebundene Aufrufe (wie `language()` oder `image` vor Version 2) zurückhält.

Eingebettete UI-Sprachen sind `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` und `ko`. Lokalisierte `.crayon`-Skripte erzeugen weiterhin kanonisches Lua, sodass sich die API-Tabellen und das Lua-Verhalten nicht ändern.

`.crayon`-Variablennamen dürfen Nicht-ASCII-Zeichen verwenden (zum Beispiel kyrillisches `счёт`). Der Transpiler ersetzt sie durch stabile interne Namen `_cz_…` und stellt die ursprüngliche Schreibweise in Fehlermeldungen wieder her; ASCII-Namen und `.lua`-Skripte bleiben unverändert.

Die UI-Sprache der App folgt der macOS-Systemsprache und kann in den Einstellungen (**Sprache**) gewählt oder für einen Start mit `--locale fr` überschrieben werden. Neue Projekte verwenden die App-Sprache, um ein lokalisiertes Startprogramm und passende Manifest-Aliase zu erzeugen. Sprachdateien sind eingebettet und können in `~/Library/Application Support/Crayon/locales/*.toml` erweitert oder überschrieben werden; siehe [LOCALIZATION.md](LOCALIZATION.md).

## Fehler

API-Fehler werden mit der Skriptzeile, der Funktion, dem Argument und der Erwartung gemeldet:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Optionen sind strikt: Wahrheitswerte erfordern `true` oder `false`, Zahlen erfordern eine Zahl, und unbekannte Optionsnamen oder -werte werden gemeldet, statt stillschweigend ignoriert zu werden.

## Zeichnen

Zeichenkoordinaten und Radien müssen endlich und innerhalb von ±1e9 liegen. Segmente und gefüllte Formen werden auf die Leinwand zugeschnitten, sodass sehr große Werte die App nicht blockieren können; sie zeichnen einfach ihren sichtbaren Teil.

- `line(x1, y1, x2, y2[, color])` — gerade Linie mit dem aktuellen Stift.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — Bogen. 0° ist rechts, 90° ist unten.
- `circle(cx, cy, r[, color])` — Kreisumriss.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — Ellipsenumriss mit horizontalem Radius `rx` und vertikalem Radius `ry`. `oval` ist ein englischer Alias (API-Version 2).
- `rectangle(x, y, w, h[, color])` — Rechteckumriss.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — geschlossener Vieleckumriss durch die Punkte; aufeinanderfolgende Punkte werden verbunden und der letzte wird wieder mit dem ersten verbunden. Erfordert mindestens 3 `(x, y)`-Paare und eine gerade Anzahl von Argumenten.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — gefülltes Vieleck nach der Gerade-ungerade-Regel. Füllt feste Spannen (wie `fullrectangle`) statt des schwachen Crayon-Pinsels, damit große Formen deckend und kostengünstig bleiben. Benötigt mindestens 3 `(x, y)`-Paare. `color` ist optional und akzeptiert jeden Farbnamen oder Hex-Wert; standardmäßig wird die aktive Stiftfarbe verwendet.
- `fullrectangle(x, y, w, h[, color])` — gefülltes Rechteck.
- `fullcircle(cx, cy, r[, color])` — gefüllter Kreis. `color` ist optional und akzeptiert jeden Farbnamen oder Hex-Wert.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — gefüllte Ellipse mit horizontalem Radius `rx` und vertikalem Radius `ry`. `fulloval` ist ein englischer Alias (API-Version 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — gefüllter Sektor. `color` ist optional und akzeptiert jeden Farbnamen oder Hex-Wert.
- `dot(x, y, color?)` — ein fester Punkt mit der Standard-Crayon-Deckkraft (85 %), unter Verwendung der aktuellen Stiftbreite. `color` ist optional.
- `plot(x, y, color?)` — Alias für `dot` (aus Kompatibilitätsgründen beibehalten).
- `blot(x, y[, color])` — ein schwacher Pinselabdruck mit dem aktuellen Stift. Wiederhole ihn, um eigene strukturierte Striche aufzubauen; `line`, `circle` und `arc` werden aus Folgen dieser Abdrücke erzeugt. (Dies war das frühere Verhalten von `plot`.)
- `floodfill(x, y[, color])` — füllt einen zusammenhängenden Bereich.
- `clear([color])` — leert die aktuelle Seite und füllt sie optional mit einer Farbe.

## Bilder (API-Version 2, nur gehostete Projekte)

Bilder sind lokale Dateien innerhalb eines `.crapp`-Projekts. Sie werden beim Zeichenaufruf in die Crayon-Leinwand eingefügt, sodass sie sich in Quellreihenfolge mit Linien, Füllungen und Text abwechseln; danach wird die Papiermaske über die ganze Seite multipliziert. Unterstützte Formate sind PNG, JPEG, GIF (erstes Bild), BMP und WebP. Pfade werden relativ zum Ordner der Einstiegsdatei und dann zum Projektstamm aufgelöst und müssen im Ausführungscache des Projekts bleiben. Fehlende, beschädigte, nicht unterstützte oder zu große Bilder zeichnen eine undurchsichtige schwarze Box mit einem roten X und melden einen Fehler, ohne das Skript zu stoppen. Das Dekodieren läuft im Hintergrund: Ein noch nicht bereites Bild zu zeichnen ist transparent, und das Bild erscheint beim nächsten Zeichnen durch das Skript. Der Standardstempel ist leicht durchscheinend mit einem Ein-Pixel-Alpha-Überlauf, sodass darunterliegende Crayon-Arbeit schwach sichtbar bleibt; `stamp` überschreibt das.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — die flache `.crayon`- und Lua-Globale. `w` oder `h` dürfen `nil` sein: ein `nil` bewahrt das Seitenverhältnis, beide `nil` verwenden die natürliche Größe.
- `image.load(path)` — liefert ein ganzzahliges Handle, dedupliziert nach aufgelöstem Pfad. Blockiert nie; ein ungültiger Pfad wird zu einem `"error"`-Eintrag.
- `image.status(id_or_path)` — liefert `"loading"`, `"ready"` oder `"error"`.
- `image.size(id)` — natürliche Breite und Höhe oder `nil, nil`, bis es bereit ist.
- `image.draw(id, x, y, opts?)` — Optionen: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (Grad, im Uhrzeigersinn), `ox`/`oy` (normalisierter Drehpunkt, Standard 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multipliziert RGB) und `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — explizites Zielrechteck.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — Quell-Teilrechteck; das Ziel übernimmt standardmäßig die Quellgröße.
- `image.unload(id)` und `image.clear_cache()` — geben dekodierte Daten frei. Bereits auf die aktuelle Seite gestempelte Pixel bleiben, bis die Seite gelöscht oder das Skript neu zeichnet.
- Die Bild-API ist für lose Skripte und für API-Version-1-Projekte nicht verfügbar.

## Stift

- `pen(color)` oder `pen(color, radius)` — setzt die Farbe (und die optionale Breite 1..24).
- `thickness(n)` — setzt den Pinselradius.
- Farben: Wo eine Farbe akzeptiert wird — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` —, verwende einen X11-Farbnamen, z. B. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, oder die Hex-Schreibweise `#f00` / `#FF0000` (3 oder 6 Ziffern, Groß-/Kleinschreibung egal). Die Suche ist unabhängig von Groß-/Kleinschreibung und ignoriert Leerzeichen, Bindestriche und Unterstriche. Die vollständige Tabelle steht in `assets/x11-colors.txt` (der einzigen Quelle der Wahrheit); setze `CRAYON_COLORS=/path/to/file`, um eine alternative Tabelle derselben Form `R G B name` zu verwenden. In `.crayon`-Dateien müssen Namen aus mehreren Wörtern in Anführungszeichen stehen: `pen "light goldenrod yellow"`. Unbekannte Namen und fehlerhaftes Hex lösen einen Lua-Fehler mit der Skriptposition und einem kurzen Hinweis aus.

## Text

Text verwendet die eingebettete variable Schriftart **Noto Sans Mono**. Koordinaten sind die obere linke Ecke des Zeilenkastens (wie bei `rectangle`), und der Terminal-Cursor beginnt bei `(16, 16)`. Ein einzelner Textaufruf akzeptiert höchstens 10.000 Zeichen; längere Zeichenketten lösen einen Fehler aus, statt die Ereignisschleife zu blockieren.

- `drawtext(text, attributes?, color?)` — Ausgabe im Terminalstil: zeichnet am Cursor und rückt in die nächste Zeile vor (wie `println`). Standardmäßig wird die aktive Stiftfarbe verwendet. Bei zwei Argumenten wird eine Tabelle oder ein erkanntes Stil-Schlüsselwort als Attribute behandelt; alles andere wird als Farbe behandelt.
- `text.print(text, opts?)` — zeichnet am Cursor und rückt horizontal vor. Eingebettete Zeilenumbrüche rücken in die nächste Zeile vor.
- `text.println(text?, opts?)` — gibt aus (Standard `""`) und rückt dann in die nächste Zeile am aktuellen linken Rand vor.
- `text.draw(text, x, y, opts?)` — zeichnet an ausdrücklichen Koordinaten, ohne den Cursor zu bewegen. Zeilenumbrüche rücken nach unten vor.
- `text.at(x, y)` — bewegt den Cursor und setzt den linken Rand für die folgenden Zeilen.
- `text.newline(n?)` — rückt um `n` Zeilen nach unten (Standard `1`) und kehrt zum Rand zurück.
- `text.pos()` — gibt die Cursorposition `x, y` zurück.
- `text.attributes(opts)` — führt persistente Standardwerte zusammen, einschließlich `color`.
- `text.reset()` — stellt die Standardattribute/-farbe wieder her und setzt den Cursor zurück.
- `text.measure(text, opts?)` — gibt `width, height` in Pixeln zurück.

Optionstabelle:

```lua
{
  size = 18,             -- 6..256 pixels
  weight = 400,          -- variable 'wght' axis, 100..900
  width = 100,           -- variable 'wdth' axis, 62.5..100
  italic = false,        -- synthetic oblique
  underline = false,
  line_height = 1.25,    -- 0.5..4.0
  letter_spacing = 0,    -- -10..50 pixels
  color = "red",         -- optional persistent/explicit override
}
```

Stilwörter als Zeichenketten: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (Gewicht 900), `condensed`, `expanded`, `underline`. Mehrere können in einer Zeichenkette kombiniert werden, z. B. `"bold italic"`. Da `black` ein Stil-Schlüsselwort ist, schreibe `#000000`, wenn du in einem ansonsten mehrdeutigen `drawtext`-Aufruf mit zwei Argumenten die Farbe meinst. Der lokalisierte Alias für diese Schriftschwere, `schwarz`, folgt derselben Regel.

Farbpriorität: zuerst `color` in der Optionstabelle, dann eine ausdrückliche Positionsfarbe, dann ein persistentes `text.attributes{ color = ... }`, dann die aktive Stiftfarbe.

`clear()` setzt den Cursor an den Rand zurück, behält aber die Textattribute bei; `canvas.reset()` und `text.reset()` stellen die Standardwerte wieder her.

## Seiten (Daumenkino)

- `flipon(fps)` — aktiviert den doppelt gepufferten Daumenkino-Modus.
- `flip()` — tauscht die Puffer und wartet bis zum nächsten Bild.
- `flipoff()` — deaktiviert den Daumenkino-Modus.

## Zeit und Timer (API-Version 2)

- `time()` — Sekunden aktiver Laufzeit seit dem Start dieses Laufs. Die Uhr hält an, während das Fenster pausiert oder ohne Fokus ist (außer wenn Hintergrundfenster aktiviert sind), deshalb springt sie nach einer Pause nie.
- `wait(seconds)` — hält das laufende Skript für so viele Sekunden aktiver Zeit an. `wait(0)` setzt beim nächsten Durchlauf fort. Nur das laufende Skript darf warten; Menü- und Timer-Callbacks nicht.
- `timers.after(delay, fn)` — führt `fn` einmal nach `delay` aktiven Sekunden aus. Gibt eine Timer-ID zurück.
- `timers.every(interval, fn[, options])` — führt `fn` alle `interval` aktiven Sekunden aus. Gibt eine ID zurück. `options.immediate` feuert sofort; `options.count` stoppt nach so vielen Ausführungen.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — steuern einen Timer; jeder gibt `true` zurück, wenn die ID noch aktiv war.
- `timers.remaining(id)` — aktive Sekunden bis zum nächsten Feuern oder `nil`.
- `timers.clear()` — bricht alle Timer ab.

Timer-Callbacks laufen zwischen den Frames im Haupt-Lua-Zustand, wie Menü-Callbacks: Sie dürfen zeichnen und Timer ändern, aber kein `wait()` aufrufen. Ein pausiertes Projekt feuert verspätete Callbacks nicht in einem Schwall. `timers.*` gibt es nur in Lua, weil `.crayon` keine Objektsyntax hat.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Leinwand

- `canvas.speed(n)` — Taktung 0..10 (0 sofort, Standard 6).
- `canvas.reset(w, h)` — ändert die Größe und leert alle Seiten. Jede Dimension muss `1..4096` sein; größere Werte lösen einen Fehler aus, statt eine unbegrenzte Leinwand zu reservieren.
- `canvas.w()`, `canvas.h()` — aktuelle Größe.

## Eingabe

- `key(name)` — wahr, solange die Taste gedrückt ist.
- `keydown(name)` — wahr in dem Schritt, in dem die Taste gedrückt wird.
- `keyup(name)` — wahr in dem Schritt, in dem die Taste losgelassen wird.
- `mouse()` — gibt `x, y` in Leinwandkoordinaten zurück.
- `mouse.window()` — gibt `x, y` in Fensterpixeln zurück.
- `mousedown(btn)` — wahr, solange die Taste gedrückt ist (`left`, `right`, `middle`).
- `mouseclick(btn)` — wahr in dem Schritt, in dem geklickt wird.
- `cursor(name)` — wählt den Mauszeiger (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` setzt `default` zurück; `none` blendet ihn aus. **Erfordert API version 2.**

Tastennamen: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC ist für das Umblättern der Seite reserviert und wird nicht an Skripte übergeben.

## Fenster und Bildschirm

- `window.width()`, `window.height()` — Fensterfläche in **physischen Pixeln**.
- `window.scale()` — DPI-Skalierungsfaktor (zum Beispiel `2.0` auf einem Retina-Display).
- `window.focused()` — wahr, solange das Zeichenfenster den Tastaturfokus hat.
- `screen.width()`, `screen.height()` — Größe des Primärmonitors in **logischen Punkten**.
- `canvas.w()`, `canvas.h()` — Leinwandauflösung in Pixeln; diese kann von der Fenstergröße abweichen, weil die Leinwand passend skaliert wird.

## Einstellungen

Jedes Skript erhält eine persistente TOML-Datei unter `~/Library/Application Support/Crayon/settings/<hash>.toml`, wobei der Hash vom normalisierten Skriptpfad abgeleitet wird. Das unbenannte Skript bzw. das Editor-Skript verwendet den Kontext `<console>`. Wenn du ein Skript verschiebst oder umbenennst, beginnt eine neue Einstellungsdatei.

- `setting()` — gibt ein sortiertes Array der Schlüssel der obersten Ebene zurück.
- `setting(key)` — gibt den Wert oder `nil` zurück, wenn der Schlüssel fehlt.
- `setting(key, value)` — speichert den Wert; die Übergabe von `nil` entfernt den Schlüssel.

Werte dürfen Wahrheitswerte, endliche Zahlen, Zeichenketten und verschachtelte Tabellen (Maps oder 1..n-Arrays) sein. Funktionen, Userdata, Threads, zyklische Tabellen und NaN/Infinity werden mit einem Fehler abgelehnt.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` ist eine flache globale Funktion und funktioniert daher auch in `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Die Einstellungsdatei ist eine vom Benutzer bearbeitbare TOML-Datei. Eine fehlerhafte Datei wird beim Start gemeldet, und das Skript beginnt mit leeren Einstellungen; wenn danach eine Einstellung geschrieben wird, wird die Datei in normalisierter TOML-Form neu geschrieben (Kommentare bleiben nicht erhalten).

### App-Einstellungen (macOS)

**Crayon > Einstellungen…** (Cmd+,) öffnet einen nativen Bereich, der bei jeder Änderung sichert und keine OK-/Abbrechen-Schaltflächen hat. Einstellungen gelten für die gesamte App (nicht pro Skript) und liegen in `~/Library/Application Support/Crayon/preferences.toml`:

- **Papier** wählt die Standardtextur. Intern und auf der Befehlszeile bleibt der helle Standard `subtle`; **Pergament** ist `parchment` und **Einfach weiß** ist `none`. Ein ausdrückliches `--paper` überschreibt den gespeicherten Wert nur für diesen Start.
- **Gamepad** wählt **Beliebiges Gamepad** (das erste angeschlossene Gamepad) oder ein bestimmtes Modell. Wenn es nicht verfügbar ist, verwendet Crayon das erste angeschlossene Gamepad.
- **Audioausgabe** wählt die Systemeinstellung oder ein benanntes Gerät. Ein fehlendes Gerät fällt mit einer Meldung auf die Standardeinstellung zurück; die Musikwiedergabe startet auf dem neuen Gerät neu.
- **Textgröße** skaliert jeden Editor (Klein, Mittel, Groß).
- **Ohne Fokus weiterlaufen** lässt alle Fenster laufen, solange Crayon die aktive App ist. Wenn die Option aus ist, läuft nur das fokussierte Fenster, und Audio in nicht fokussierten Fenstern stoppt.
- **Musik** und **Soundeffekte** sind Gesamtlautstärken (0–100 %), multipliziert mit den eigenen `music.volume`/`sound`-Lautstärken der einzelnen Skripte.

Änderungen gelten sofort für jedes geöffnete Fenster, und neue Fenster übernehmen sie.

## Sprache

- `language()` — liefert den Sprachcode der Oberfläche (`"en"`, `"fr"`, `"de"`, …) aus den Einstellungen oder `--locale`, nicht das Betriebssystem-Locale oder das Manifest-Vokabular des Projekts. **Erfordert API version 2.**

## Menü (nur Lua)

Skriptmenüs leben auf der **Ausführungsseite** der Seite: In der Editor-Menüleiste erscheinen Ablage und Hilfe; beim Wechsel zur Zeichnung werden sie durch die Skriptmenüs ersetzt (das Crayon-Anwendungsmenü bleibt verfügbar). Beim Zurückkehren in den Editor erscheinen Ablage und Hilfe wieder.

`menu` baut native Menüs. Es ist absichtlich **nicht** Teil von `.crayon`: Diese Sprache hat keine Objekte oder Elementzugriffe. Menüs gehören zum laufenden Skript; unter macOS bleibt das standardmäßige Anwendungsmenü (Über/Ausblenden/Beenden, einschließlich Cmd+Q) neben den Skriptmenüs erhalten. Die Menüleiste wird beim ersten `menu.add` verzögert erstellt, sodass Skripte, die die API nie verwenden, die Plattformvorgabe behalten.

Konstruktoren geben ganzzahlige **Handles** zurück. Reiche diese Handles zurück, um Einträge zu ändern oder zu entfernen.

- `menu.add(title)` — hängt ein Menü der obersten Ebene an; gibt ein Handle zurück.
- `menu.add(title, items)` — dasselbe, danach wird jeder Eintrag im Array `items` angehängt.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — hängt ein verschachteltes Menü unter einem Menü-Handle an.
- `menu.item(parent, label, opts?)` — hängt einen Eintrag an ein Menü-Handle an.
- `menu.separator(parent)` — hängt einen Trenner an.
- `menu.remove(handle)` — entfernt einen Eintrag. Das Entfernen eines Menüs entfernt auch seine Untereinträge und verwirft deren Lua-Callbacks.
- `menu.clear()` — entfernt alle von Skripten erstellten Menüs und Einträge.
- `menu.set_enabled(handle, enabled)` — aktiviert oder deaktiviert ein Menü/einen Eintrag.
- `menu.set_checked(handle, checked)` — setzt den Zustand eines Check-Eintrags.
- `menu.set_label(handle, text)` — ändert die Bezeichnung eines Menüs oder Eintrags.

Die `opts`-Tabelle für `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Ein `items`-Array darf enthalten:

- eine Zeichenkette: eine Eintragsbezeichnung (`"-"` oder `"---"` fügt einen Trenner hinzu),
- eine Tabelle mit `label` (oder `text`, oder `[1]`) plus beliebigen `opts`-Feldern,
- eine Tabelle mit `separator = true`.

Check-Einträge schalten beim Anklicken nativ um; der Callback kann `menu.set_checked(handle, value)` aufrufen, um den Zustand ausdrücklich zu speichern:

```lua
local tools = menu.add("Tools")
local grid = false
local grid_item
grid_item = menu.item(tools, "Show grid", {
  checked = grid,
  on_click = function()
    grid = not grid
    menu.set_checked(grid_item, grid)
  end,
})
menu.separator(tools)
menu.item(tools, "Clear", { on_click = function() clear() end })
```

Beschleuniger verwenden die Syntax von `muda`: zuerst Modifikatoren, dann eine Taste, zum Beispiel `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` ist Command unter macOS und andernorts Control). Ungültige Syntax löst einen Lua-Fehler aus. Die Aktivierung von Beschleunigern ist unter macOS nativ; unter Windows hängt sie davon ab, dass die Nachrichtenschleife der Anwendung Beschleuniger übersetzt, was winit derzeit nicht tut. Behandle die Zeichenkette dort daher als angezeigten Tastenkürzel-Hinweis.

Callbacks laufen aus der Hauptschleife, außerhalb des Renderings und außerhalb der nativen Menüverfolgung, sodass sie zeichnen, die Leinwand ändern oder Menüs hinzufügen/entfernen können (auch ihren eigenen Eintrag). `canvas.reset(w, h)` ruft auch `menu.clear()` auf, da es eine frische Szene beginnt.

Unter Linux/BSD baut Crayon `muda` ohne GTK; Menüaufrufe werden akzeptiert, haben aber keine sichtbare Wirkung.

## Dateipfade

Fünf Aufrufe nehmen einen Dateipfad: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` und die Pfadform von `playsound(id or path)`. Ein absoluter Pfad wird unverändert verwendet. Ein relativer Pfad wird relativ zum Verzeichnis des laufenden Skripts aufgelöst — dem Ordner, der die Skriptdatei enthält — und nicht relativ zum aktuellen Arbeitsverzeichnis von Crayon. Das Zusammenfügen ist rein lexikalisch: Crayon expandiert `~` nicht, normalisiert `..` nicht, prüft nicht, ob die Datei existiert, und beschränkt den Zugriff nicht auf eine Sandbox.

Ein Skriptverzeichnis gibt es immer dann, wenn das Skript eine Datei hat: eine auf der Kommandozeile übergebene, eine im Finder oder mit `open` geöffnete oder eine im Editor geöffnete oder gespeicherte. Crayon kanonisiert den Skriptpfad, wenn möglich (sonst bleibt der Pfad wie geschrieben), sodass ein symbolisch verlinktes Skript aus dem Ordner der echten Datei aufgelöst wird. Ein unbenanntes Dokument und die Standardeingabe (stdin) haben keine Skriptdatei, daher bleiben relative Pfade wie geschrieben und das Betriebssystem löst sie relativ zum Arbeitsverzeichnis des Prozesses auf, das davon abhängt, wie Crayon gestartet wurde (ein Start über Finder oder Dock verwendet normalerweise `/`). „Speichern unter“ gibt dem unbenannten Puffer einen Pfad, sodass spätere Läufe neben der gespeicherten Datei aufgelöst werden. Die Einstellungsdatei pro Skript unter `~/Library/Application Support/Crayon/settings/<hash>.toml` hat nichts mit der Pfadauflösung zu tun und bleibt unverändert.

`.crayon`-Skripte haben kein `io`, `os`, `package`, `load`, `loadfile`, `dofile` oder `require`; `savepng`, `playmusic` und `playsound` sind ihr einziger Dateisystemzugriff, und sie folgen den obigen Regeln. `.lua`-Skripte erhalten die echten globalen Variablen. `dofile` und `loadfile` sind umhüllt, damit sie relative Namen wie die fünf obigen Aufrufe auflösen. `package.path` wird `<scriptdir>/?.lua;<scriptdir>/?/init.lua;` vorangestellt, sodass `require` zuerst neben dem Skript sucht und dann auf das arbeitsverzeichnisrelative `./?.lua` und die Systempfade zurückfällt; `package.cpath` bleibt unberührt. Die übrigen Kernfunktionen — `io.open`, `io.lines`, `os.remove`, `os.rename` und der Rest von `io` und `os` — werden nicht angepasst und bleiben relativ zum Arbeitsverzeichnis des Prozesses.

Beispielsweise öffnet `music.load("sounds/theme.mid")` in `/Users/me/art/game.lua` die Datei `/Users/me/art/sounds/theme.mid`; derselbe Aufruf aus einem unbenannten Puffer oder der Standardeingabe öffnet `sounds/theme.mid` relativ zum Arbeitsverzeichnis des Prozesses. Verwende einen absoluten Pfad, wenn das Ergebnis nicht davon abhängen soll, wie das Skript gestartet wurde.

## Musik (MIDI über SoundFont)

- `music.load(path)` — lädt ein `.mid`-Lied. Relative Pfade werden neben dem Skript aufgelöst; siehe den Abschnitt Dateipfade.
- `music.play()` — startet die Wiedergabe.
- `music.pause()` — pausiert die Wiedergabe.
- `music.stop()` — stoppt die Wiedergabe.
- `music.loop(enabled)` — schaltet die Wiederholung um.
- `music.tempo(n)` — setzt den Tempo-Multiplikator.
- `music.volume(v)` — setzt die Lautstärke von `0` bis `2` (Standard `0.7`); Werte außerhalb dieses Bereichs werden begrenzt. Die Hauptlautstärke für Musik in den Einstellungen skaliert das Ergebnis.
- `music.playing()` — wahr, solange abgespielt wird.

Die Musik pausiert automatisch, wenn das Fenster den Fokus verliert (bei deaktiviertem „Ohne Fokus weiterlaufen“) oder wenn Crayon deaktiviert wird, und wird beim Zurückkehren des Fokus an derselben Stelle fortgesetzt. Ein ausdrückliches `music.pause()` bleibt pausiert. Bei deaktivierter Einstellung stoppt ein Fokuswechsel zwischen zwei Dokumentfenstern weiterhin das Audio des vorherigen Fensters, statt es fortzusetzen, und Soundeffekte stoppen, wenn die Musik auf diese Weise pausiert wird. Wenn kein Audio-Ausgabegerät geöffnet werden kann, sind `music.load` und `music.play` trotzdem still erfolgreich; `music.playing()` bleibt dann falsch.

## Sound (Samples und Stimmen)

- `sound.load(path)` — lädt einen Sound; gibt eine ID zurück. Relative Pfade werden neben dem Skript aufgelöst; siehe den Abschnitt Dateipfade.
- `sound.play(id, opts?)` — spielt einmal ab. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — startet eine Stimme; gibt die Stimmen-ID zurück. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — passt das Tonhöhenverhältnis einer laufenden Stimme an.
- `sound.volume(voice_id, vol)` — passt die Lautstärke einer laufenden Stimme an.
- `sound.stop(voice_id?)` — stoppt eine Stimme oder alle Stimmen, wenn nichts angegeben wird.

## Komfortfunktionen (kindgerecht)

- `playmusic(path)` — lädt eine Musikdatei und spielt sie ab. Relative Pfade werden neben dem Skript aufgelöst; siehe den Abschnitt Dateipfade.
- `playsound(id or path)` — spielt eine Sound-ID ab oder lädt eine Datei und spielt sie ab. Wenn ein Pfad angegeben wird, wird er neben dem Skript aufgelöst; siehe den Abschnitt Dateipfade.
- `playnote(note, duration?, volume?, attack?, release?)` — spielt eine Note (Zahl in Hz oder Name wie `"C4"`); Standarddauer 0,3 s, Standardlautstärke 1,0 (0–1). API-Version 2 ergänzt die optionalen Hüllkurvenzeiten `attack` und `release` in Sekunden: Die Note blendet über `attack` ein und über die letzten `release` Sekunden aus und hält dazwischen volle Lautstärke. `attack` ist standardmäßig 0,01 s und `release` der Rest der Note. In Version 1 führt die Angabe einer der beiden zu einem Fehler.

## Gamepad

- `gp(name)` — wahr, solange die Taste gedrückt ist. Tasten: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`,
  `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`,
  `down`, `left`, `right`.
- `gpdown(name)` — wahr in dem Schritt, in dem die Taste gedrückt wird.
- `gpup(name)` — wahr in dem Schritt, in dem die Taste losgelassen wird.
- `gpaxis(name)` — Achsenwert in -1..1. Achsen: `leftx`, `lefty`, `rightx`,
  `righty`, `lt`, `rt`.
- `gpconnected()` — wahr, wenn ein Gamepad angeschlossen ist.

Trigger können je nach Controller und Plattform als Tasten (`lt`/`rt`) oder als Achsen ankommen; am zuverlässigsten ist es, beide zu prüfen.

## Ausgabe

- `savepng(path)` — speichert die aktuelle Seite als PNG. Erfasst den Puffer, in den gerade gezeichnet wird; rufe es nach dem Zusammensetzen einer Seite und vor `flip()` auf. Relative Pfade werden neben dem Skript aufgelöst; siehe den Abschnitt Dateipfade.
- `fps(n)` — setzt die Bildrate des Daumenkinos.
- `help(topic)` — zeigt Hilfe. Gibt nur flache `.crayon`-Themen aus; Kommandozeilenstarts schreiben ins Terminal, während das Fenster normale Ausgaben nicht anzeigt. Reine Lua-Themen (`menu`, `music`, `sound`, `window`, `text`, `reset`) werden als Fehler gemeldet.
