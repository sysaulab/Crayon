# Das Crayon-Handbuch

**Crayon** ist ein Zeichenprogramm für alle, die Bilder machen *und* sie in Bewegung bringen möchten. Du zeichnest, indem du ein **Programm** schreibst: eine Liste von Anweisungen, die Crayon von oben nach unten befolgt.

Dieses Handbuch beginnt mit den Grundlagen und endet mit einer kleinen animierten Szene: einem Haus, der Sonne und einer Familie, die dir zuwinkt.

Drücke **ESC**, um die Seite umzudrehen und deine Zeichnung zu sehen. Drücke **ESC** erneut, um zum Editor zurückzukehren.

---

## 1. Ein Programm ist eine Liste von Anweisungen

Ein Programm ist wie ein Rezept. Jede Zeile sagt Crayon, was zu tun ist. Die Reihenfolge ist wichtig: Wenn du die Sonne nach dem Himmel zeichnest, erscheint die Sonne oben.

Probiere das im Editor aus und drücke dann ESC:

```crayon
-- version 1
-- translate clear leeren
-- translate fullcircle gefüllterkreis
-- translate pen stift

leeren skyblue
stift yellow
gefüllterkreis 800 300 100
```

`leeren` füllt die Seite. `stift` wählt eine Farbe. `gefüllterkreis` zeichnet einen gefüllten Kreis.

## 2. Formen

Crayon hat einfache Zeichenbefehle. Die meisten erwarten Koordinaten in Pixeln. Die Leinwand ist **1600 Pixel breit** und **1200 Pixel hoch**. Die obere linke Ecke ist `0 0`; x wächst nach rechts, y wächst nach unten.

| Befehl | Was er zeichnet |
|---|---|
| `linie x1 y1 x2 y2` | Eine gerade Linie |
| `kreis cx cy r` | Einen Kreisumriss |
| `gefüllterkreis cx cy r` | Einen gefüllten Kreis |
| `ellipse cx cy rx ry` | Einen Ellipsenumriss (Version 2) |
| `gefüllteellipse cx cy rx ry` | Eine gefüllte Ellipse (Version 2) |
| `rechteck x y b h` | Einen Rechteckumriss |
| `gefülltesrechteck x y b h` | Ein gefülltes Rechteck |
| `vieleck x1 y1 x2 y2 ...` | Einen geschlossenen Umriss |
| `gefülltesvieleck x1 y1 x2 y2 ...` | Eine gefüllte Form |
| `punkt x y` | Einen festen Punkt |
| `fleck x y` | Einen schwachen Farbfleck |

Hier ist ein einfaches Haus:

```crayon
-- version 1
-- translate fullpolygon gefülltesvieleck
-- translate fullrectangle gefülltesrechteck
-- translate pen stift

stift brown
gefülltesrechteck 550 600 400 300
stift red
gefülltesvieleck 520 600 750 420 980 600
stift black
gefülltesrechteck 700 760 100 140
stift lightyellow
gefülltesrechteck 590 670 80 80
gefülltesrechteck 830 670 80 80
```

## 3. Farben

Verwende X11-Farbnamen wie `red`, `skyblue`, `lightyellow` oder `light goldenrod yellow`. Namen aus mehreren Wörtern brauchen Anführungszeichen. Du kannst auch Hex-Farben verwenden: `#f00` ist Rot und `#FF0000` ist dasselbe Rot.

```crayon
-- version 1
-- translate fullcircle gefüllterkreis
-- translate line linie
-- translate pen stift

stift "light goldenrod yellow"
linie 100 100 500 500
stift #2a9d8f
gefüllterkreis 800 600 120
```

## 4. Variablen und Mathematik

Eine **Variable** speichert einen Wert, damit du ihn später verwenden kannst. Das macht Bilder leichter änderbar. Variablennamen dürfen auch deutsch sein, wie `mitte_x` oder `radius`; Crayon zeigt sie in Fehlern unverändert.

```crayon
-- version 1
-- translate fullcircle gefüllterkreis
-- translate pen stift

mitte_x = 800
mitte_y = 600
radius = 120
stift orange
gefüllterkreis mitte_x mitte_y radius
```

Du kannst mit `+`, `-`, `*` und `/` rechnen:

```crayon
-- version 1
-- translate line linie
-- translate pen stift

anfang = 300
schluss = anfang + 500
stift blue
linie anfang 900 schluss 900
```

## 5. Entscheidungen treffen

`wenn` führt einige Zeilen nur aus, wenn etwas wahr ist. `sonst` führt andernfalls andere Zeilen aus. `ende` schließt das `wenn`.

```crayon
-- version 1
-- translate drawtext textschreiben
-- translate else sonst
-- translate end ende
-- translate if wenn
-- translate pen stift
-- translate then dann

punkte = 7
wenn punkte > 5 dann
  stift green
  textschreiben "Gut gemacht!"
sonst
  stift red
  textschreiben "Versuch es noch einmal"
ende
```

## 6. Dinge wiederholen

Eine `schleife` wiederholt die Zeilen in ihrem Inneren, bis etwas sie stoppt. `abbrechen` verlässt die Schleife. `ende` schließt die Schleife.

```crayon
-- version 1
-- translate break abbrechen
-- translate end ende
-- translate fullcircle gefüllterkreis
-- translate if wenn
-- translate loop schleife
-- translate pen stift
-- translate then dann

stift blue
x = 100
schleife
  gefüllterkreis x 300 20
  x = x + 60
  wenn x > 1000 dann
    abbrechen
  ende
ende
```

## 7. Animation mit Drehen

Crayon kann Bilder wie in einem Daumenkino zeigen. `animationan` startet das Daumenkino. Jedes Mal, wenn du `drehen` aufrufst, zeigt Crayon die aktuelle Zeichnung und wartet auf das nächste Bild. `animationaus` stoppt.

```crayon
-- version 1
-- translate break abbrechen
-- translate clear leeren
-- translate end ende
-- translate flip drehen
-- translate flipoff animationaus
-- translate flipon animationan
-- translate fullcircle gefüllterkreis
-- translate if wenn
-- translate loop schleife
-- translate pen stift
-- translate then dann

animationan 30
bild = 0
schleife
  leeren skyblue
  stift yellow
  gefüllterkreis 200 + bild * 8 300 80
  bild = bild + 1
  wenn bild > 100 dann
    abbrechen
  ende
  drehen
ende
animationaus
```

Die Zahl nach `animationan` ist die Bildrate: 30 Bilder pro Sekunde.

## 8. Eine ganze Szene: Haus, Sonne und Familie

Jetzt setzen wir alles zusammen. Dieses Programm zeichnet ein Haus, eine Sonne und drei Menschen. Die Sonne wandert über den Himmel und die Menschen winken.

```crayon
-- version 1
-- translate clear leeren
-- translate else sonst
-- translate end ende
-- translate flip drehen
-- translate flipon animationan
-- translate fullcircle gefüllterkreis
-- translate fullpolygon gefülltesvieleck
-- translate fullrectangle gefülltesrechteck
-- translate if wenn
-- translate line linie
-- translate loop schleife
-- translate pen stift
-- translate then dann

animationan 30
bild = 0
sonne_x = 250

schleife
  leeren skyblue

  -- Sonne und Strahlen
  stift yellow
  gefüllterkreis sonne_x 240 90
  linie sonne_x - 140 240 sonne_x - 100 240
  linie sonne_x + 100 240 sonne_x + 140 240
  linie sonne_x 100 sonne_x 140
  linie sonne_x 340 sonne_x 380
  linie sonne_x - 100 140 sonne_x - 70 170
  linie sonne_x + 100 140 sonne_x + 70 170
  linie sonne_x - 100 340 sonne_x - 70 310
  linie sonne_x + 100 340 sonne_x + 70 310

  -- Boden
  stift green
  gefülltesrechteck 0 900 1600 300

  -- Haus
  stift brown
  gefülltesrechteck 550 600 400 300
  stift red
  gefülltesvieleck 520 600 750 420 980 600
  stift black
  gefülltesrechteck 700 760 100 140
  stift lightyellow
  gefülltesrechteck 590 670 80 80
  gefülltesrechteck 830 670 80 80

  -- Menschen
  welle = bild % 20

  stift black
  gefüllterkreis 1120 760 35
  linie 1120 795 1120 910
  linie 1120 910 1090 990
  linie 1120 910 1150 990

  gefüllterkreis 1320 740 35
  linie 1320 775 1320 900
  linie 1320 900 1290 980
  linie 1320 900 1350 980

  gefüllterkreis 1220 850 25
  linie 1220 875 1220 960
  linie 1220 960 1200 1010
  linie 1220 960 1240 1010

  -- Winkende Arme
  wenn welle < 10 dann
    linie 1120 830 1070 780
    linie 1120 830 1170 830
    linie 1320 810 1270 760
    linie 1320 810 1370 810
    linie 1220 900 1190 860
    linie 1220 900 1250 870
  sonst
    linie 1120 830 1070 830
    linie 1120 830 1170 780
    linie 1320 810 1270 810
    linie 1320 810 1370 760
    linie 1220 900 1190 870
    linie 1220 900 1250 860
  ende

  bild = bild + 1
  sonne_x = 250 + (bild * 6) % 1100
  drehen
ende
```

Die Sonne bewegt sich, weil sich `sonne_x` in jedem Bild ändert. Die Arme ändern sich, weil `welle` zwischen zwei Posen wechselt. Die `schleife` zeichnet immer wieder neue Bilder, und `drehen` zeigt sie an.

## 9. Text

`textschreiben` schreibt Text an der Cursorposition und rückt in die nächste Zeile vor:

```crayon
-- version 1
-- translate drawtext textschreiben
-- translate pen stift

stift black
textschreiben "Hallo!"
textschreiben "Crayon kann auch schreiben."
```

Textstile sind Wörter wie `fett`, `kursiv`, `unterstrichen`, `dünn`, `regulär`, `extrafett`, `schwarz`, `schmal` und `breit`.

```crayon
-- version 1
-- translate bold fett
-- translate drawtext textschreiben
-- translate italic kursiv

textschreiben "Tolle Neuigkeit" fett
textschreiben "Eine leise Notiz" kursiv
```

## 10. Wenn etwas schiefgeht

Crayon nennt dir die Datei und die Zeile, wenn ein Programm einen Fehler enthält, und dreht zur Editorseite zurück, wobei die Zeile hervorgehoben wird.

Häufige Fehler:

| Fehler | Was du tun kannst |
|---|---|
| `stift blurple` | Verwende einen echten X11-Farbnamen oder eine Hex-Farbe |
| `linie 10 20` | `linie` braucht vier Zahlen |
| `kreis` | `kreis` braucht drei Zahlen |
| Ein fehlendes `ende` | Schließe jede `schleife` und jedes `wenn` |

Der Befehl `hilfe` zeigt die Befehlsliste. Im Editor zeigt `hilfe("kreis")` Details zu einem Befehl.

## 11. Wie es weitergeht

Probiere, die Farben, die Größe des Hauses oder die Geschwindigkeit der Sonne zu ändern. Füge weitere Menschen, Sterne oder Wolken hinzu. Wenn du dich sicher fühlst, kannst du auch `.lua`-Skripte schreiben, bei denen die vollständige Lua-Sprache verfügbar ist.

**Viel Spaß beim Zeichnen!**
