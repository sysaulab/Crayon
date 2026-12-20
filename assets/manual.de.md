# Das Crayon-Handbuch

**Crayon** ist ein Zeichenprogramm für alle, die Bilder machen *und* sie in Bewegung bringen möchten. Du zeichnest, indem du ein **Programm** schreibst: eine Liste von Anweisungen, die Crayon von oben nach unten befolgt.

Dieses Handbuch beginnt mit den Grundlagen und endet mit einer kleinen animierten Szene: einem Haus, der Sonne und einer Familie, die dir zuwinkt.

Drücke **ESC**, um die Seite umzudrehen und deine Zeichnung zu sehen. Drücke **ESC** erneut, um zum Editor zurückzukehren.

---

## 1. Ein Programm ist eine Liste von Anweisungen

Ein Programm ist wie ein Rezept. Jede Zeile sagt Crayon, was zu tun ist. Die Reihenfolge ist wichtig: Wenn du die Sonne nach dem Himmel zeichnest, erscheint die Sonne oben.

Probiere das im Editor aus und drücke dann ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`leeren` füllt die Seite. `stift` wählt eine Farbe. `gefüllterkreis` zeichnet einen gefüllten Kreis.

## 2. Formen

Crayon hat einfache Zeichenbefehle. Die meisten erwarten Koordinaten in Pixeln. Die Leinwand ist **1600 Pixel breit** und **1200 Pixel hoch**. Die obere linke Ecke ist `0 0`; x wächst nach rechts, y wächst nach unten.

| Befehl | Was er zeichnet |
|---|---|
| `linie x1 y1 x2 y2` | Eine gerade Linie |
| `kreis cx cy r` | Einen Kreisumriss |
| `gefüllterkreis cx cy r` | Einen gefüllten Kreis |
| `ellipse cx cy rx ry` | Einen Ellipsenumriss (erfordert ein Projekt mit API-Version 2) |
| `gefüllteellipse cx cy rx ry` | Eine gefüllte Ellipse (erfordert ein Projekt mit API-Version 2) |
| `rechteck x y b h` | Einen Rechteckumriss |
| `gefülltesrechteck x y b h` | Ein gefülltes Rechteck |
| `vieleck x1 y1 x2 y2 ...` | Einen geschlossenen Umriss |
| `gefülltesvieleck x1 y1 x2 y2 ...` | Eine gefüllte Form |
| `punkt x y` | Einen festen Punkt |
| `fleck x y` | Einen schwachen Farbfleck |

Hier ist ein einfaches Haus:

```crayon

pen brown
fullrectangle 550 600 400 300
pen red
fullpolygon 520 600 750 420 980 600
pen black
fullrectangle 700 760 100 140
pen lightyellow
fullrectangle 590 670 80 80
fullrectangle 830 670 80 80
```

## 3. Farben

Verwende X11-Farbnamen wie `red`, `skyblue`, `lightyellow` oder `light goldenrod yellow`. Namen aus mehreren Wörtern brauchen Anführungszeichen. Du kannst auch Hex-Farben verwenden: `#f00` ist Rot und `#FF0000` ist dasselbe Rot.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variablen und Mathematik

Eine **Variable** speichert einen Wert, damit du ihn später verwenden kannst. Das macht Bilder leichter änderbar. Variablennamen dürfen auch deutsch sein, wie `mitte_x` oder `radius`; Crayon zeigt sie in Fehlern unverändert.

```crayon

mitte_x = 800
mitte_y = 600
radius = 120
pen orange
fullcircle mitte_x mitte_y radius
```

Du kannst mit `+`, `-`, `*` und `/` rechnen:

```crayon

anfang = 300
schluss = anfang + 500
pen blue
line anfang 900 schluss 900
```

## 5. Entscheidungen treffen

`wenn` führt einige Zeilen nur aus, wenn etwas wahr ist. `sonst` führt andernfalls andere Zeilen aus. `ende` schließt das `wenn`.

```crayon

punkte = 7
if punkte > 5 then
  pen green
  drawtext "Gut gemacht!"
else
  pen red
  drawtext "Versuch es noch einmal"
end
```

## 6. Dinge wiederholen

Eine `schleife` wiederholt die Zeilen in ihrem Inneren, bis etwas sie stoppt. `abbrechen` verlässt die Schleife. `ende` schließt die Schleife.

```crayon

pen blue
x = 100
loop
  fullcircle x 300 20
  x = x + 60
  if x > 1000 then
    break
  end
end
```

## 7. Animation mit Drehen

Crayon kann Bilder wie in einem Daumenkino zeigen. `animationan` startet das Daumenkino. Jedes Mal, wenn du `drehen` aufrufst, zeigt Crayon die aktuelle Zeichnung und wartet auf das nächste Bild. `animationaus` stoppt.

```crayon

flipon 30
bild = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + bild * 8 300 80
  bild = bild + 1
  if bild > 100 then
    break
  end
  flip
end
flipoff
```

Die Zahl nach `animationan` ist die Bildrate: 30 Bilder pro Sekunde.

## 8. Eine ganze Szene: Haus, Sonne und Familie

Jetzt setzen wir alles zusammen. Dieses Programm zeichnet ein Haus, eine Sonne und drei Menschen. Die Sonne wandert über den Himmel und die Menschen winken.

```crayon

flipon 30
bild = 0
sonne_x = 250

loop
  clear skyblue

  -- Sonne und Strahlen
  pen yellow
  fullcircle sonne_x 240 90
  line sonne_x - 140 240 sonne_x - 100 240
  line sonne_x + 100 240 sonne_x + 140 240
  line sonne_x 100 sonne_x 140
  line sonne_x 340 sonne_x 380
  line sonne_x - 100 140 sonne_x - 70 170
  line sonne_x + 100 140 sonne_x + 70 170
  line sonne_x - 100 340 sonne_x - 70 310
  line sonne_x + 100 340 sonne_x + 70 310

  -- Boden
  pen green
  fullrectangle 0 900 1600 300

  -- Haus
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- Menschen
  welle = bild % 20

  pen black
  fullcircle 1120 760 35
  line 1120 795 1120 910
  line 1120 910 1090 990
  line 1120 910 1150 990

  fullcircle 1320 740 35
  line 1320 775 1320 900
  line 1320 900 1290 980
  line 1320 900 1350 980

  fullcircle 1220 850 25
  line 1220 875 1220 960
  line 1220 960 1200 1010
  line 1220 960 1240 1010

  -- Winkende Arme
  if welle < 10 then
    line 1120 830 1070 780
    line 1120 830 1170 830
    line 1320 810 1270 760
    line 1320 810 1370 810
    line 1220 900 1190 860
    line 1220 900 1250 870
  else
    line 1120 830 1070 830
    line 1120 830 1170 780
    line 1320 810 1270 810
    line 1320 810 1370 760
    line 1220 900 1190 870
    line 1220 900 1250 860
  end

  bild = bild + 1
  sonne_x = 250 + (bild * 6) % 1100
  flip
end
```

Die Sonne bewegt sich, weil sich `sonne_x` in jedem Bild ändert. Die Arme ändern sich, weil `welle` zwischen zwei Posen wechselt. Die `schleife` zeichnet immer wieder neue Bilder, und `drehen` zeigt sie an.

## 9. Text

`textschreiben` schreibt Text an der Cursorposition und rückt in die nächste Zeile vor:

```crayon

pen black
drawtext "Hallo!"
drawtext "Crayon kann auch schreiben."
```

Textstile sind Wörter wie `fett`, `kursiv`, `unterstrichen`, `dünn`, `regulär`, `extrafett`, `schwarz`, `schmal` und `breit`.

```crayon

drawtext "Tolle Neuigkeit" bold
drawtext "Eine leise Notiz" italic
```

Projekte können auch Bilder zeigen. `drawimage "assets/picture.png" 100 100 320 240` stempelt ein lokales Bild in die Zeichnung, in der Reihenfolge der Buntstiftstriche. Das Bild liegt wie die Zeichnung auf dem Papier, und eine fehlende oder beschädigte Datei zeigt ein schwarzes Feld mit einem roten X, statt das Programm anzuhalten. Bilder funktionieren in Projekten mit API-Version 2; lose Skripte bleiben bei Version 1.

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

Die meisten Skripte sind **lose Skripte**: eine einzelne `.crayon`- oder `.lua`-Datei, die für sich allein läuft. Lose Skripte verwenden immer API-Version 1 und englische Befehls- und Schlüsselwortnamen. Ein **Projekt** ist eine `.crapp`-Datei, die Skripte, Bilder und ein Manifest bündelt. Das Feld `api_version` des Manifests wählt die API-Version des Projekts, 1 oder 2, und kann Befehlen und Schlüsselwörtern über `[localization.language]` übersetzte Namen geben. Der Tab **Details** zeigt die API-Version und die Sprache; neue Projekte, die erstellt werden, während die App auf eine andere Sprache eingestellt ist, enthalten die passende übersetzte Wortliste.


**Viel Spaß beim Zeichnen!**
