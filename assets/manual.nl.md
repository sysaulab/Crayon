# De Crayon-handleiding

**Crayon** is een tekenprogramma voor mensen die plaatjes willen maken *en* ze willen laten bewegen. Je tekent door een **programma** te schrijven: een lijst opdrachten die Crayon van boven naar beneden volgt.

Deze handleiding begint bij de basis en eindigt met een kleine geanimeerde scène: een huis, de zon en een gezin dat naar je zwaait.

Druk op **ESC** om de pagina om te draaien en je tekening te zien. Druk nog eens op **ESC** om terug te gaan naar de editor.

---

## 1. Een programma is een lijst opdrachten

Een programma is als een recept. Elke regel zegt Crayon één ding te doen. De volgorde is belangrijk: als je de zon na de lucht tekent, verschijnt de zon erbovenop.

Probeer dit in de editor en druk dan op ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`wissen` vult de pagina. `pen` kiest een kleur. `cirkelgevuld` tekent een gevulde cirkel.

## 2. Vormen

Crayon heeft eenvoudige tekenopdrachten. De meeste gebruiken coördinaten in pixels. Het doek is **1600 pixels breed** en **1200 pixels hoog**. De linkerbovenhoek is `0 0`; x groeit naar rechts en y groeit naar beneden.

| Opdracht | Wat ze tekent |
|---|---|
| `lijn x1 y1 x2 y2` | Een rechte lijn |
| `cirkel cx cy r` | De omtrek van een cirkel |
| `cirkelgevuld cx cy r` | Een gevulde cirkel |
| `ellips cx cy rx ry` | De omtrek van een ellips (vereist een project met API-versie 2) |
| `ellipsgevuld cx cy rx ry` | Een gevulde ellips (vereist een project met API-versie 2) |
| `rechthoek x y w h` | De omtrek van een rechthoek |
| `rechthoekgevuld x y w h` | Een gevulde rechthoek |
| `veelhoek x1 y1 x2 y2 ...` | Een gesloten omtrek |
| `veelhoekgevuld x1 y1 x2 y2 ...` | Een gevulde vorm |
| `stip x y` | Eén solide stip |
| `vlek x y` | Eén vage vlek |

Hier is een eenvoudig huis:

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

## 3. Kleuren

Gebruik X11-kleurnamen zoals `red`, `skyblue`, `lightyellow` of `light goldenrod yellow`. Namen met meerdere woorden moeten tussen aanhalingstekens. Je kunt ook hexkleuren gebruiken: `#f00` is rood en `#FF0000` is hetzelfde rood.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variabelen en rekenen

Een **variabele** bewaart een waarde zodat je die later kunt gebruiken. Dat maakt tekeningen makkelijker aan te passen.

```crayon

cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

Je kunt rekenen met `+`, `-`, `*` en `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Keuzes maken

`als` voert sommige regels alleen uit als iets waar is. `anders` voert andere regels uit. `einde` sluit de `als`.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "Goed gedaan!"
else
  pen red
  drawtext "Probeer opnieuw"
end
```

## 6. Dingen herhalen

Een `lus` herhaalt de regels erin tot iets hem stopt. `stop` verlaat de lus. `einde` sluit de lus.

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

## 7. Animatie met draaien

Crayon kan beelden tonen als een flipboek. `animatie` start het flipboek. Elke keer dat je `draaien` aanroept, toont Crayon de huidige tekening en wacht op het volgende beeld. `animatieuit` stopt.

```crayon

flipon 30
beeld = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + beeld * 8 300 80
  beeld = beeld + 1
  if beeld > 100 then
    break
  end
  flip
end
flipoff
```

Het getal na `animatie` is de beeldsnelheid: 30 beelden per seconde.

## 8. Een hele scène: huis, zon en gezin

Nu zetten we alles samen. Dit programma tekent een huis, een zon en drie mensen. De zon beweegt over de lucht en de mensen zwaaien.

```crayon

flipon 30
beeld = 0
zonx = 250

loop
  clear skyblue

  -- zon en stralen
  pen yellow
  fullcircle zonx 240 90
  line zonx - 140 240 zonx - 100 240
  line zonx + 100 240 zonx + 140 240
  line zonx 100 zonx 140
  line zonx 340 zonx 380
  line zonx - 100 140 zonx - 70 170
  line zonx + 100 140 zonx + 70 170
  line zonx - 100 340 zonx - 70 310
  line zonx + 100 340 zonx + 70 310

  -- grond
  pen green
  fullrectangle 0 900 1600 300

  -- huis
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- mensen
  zwaai = beeld % 20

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

  -- zwaaiende armen
  if zwaai < 10 then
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

  beeld = beeld + 1
  zonx = 250 + (beeld * 6) % 1100
  flip
end
```

De zon beweegt omdat `zonx` elk beeld verandert. De armen veranderen omdat `zwaai` tussen twee houdingen wisselt. De `lus` blijft nieuwe beelden tekenen en `draaien` toont ze.

## 9. Tekst

`teksttekenen` schrijft tekst bij de cursor en gaat naar de volgende regel:

```crayon

pen black
drawtext "Hallo!"
drawtext "Crayon kan ook schrijven."
```

Tekststijlen zijn woorden zoals `vet`, `cursief`, `onderstreept`, `dun`, `zwaar`, `smal` en `breed`.

```crayon

drawtext "Groot nieuws" bold
drawtext "Een stille noot" italic
```

Projecten kunnen ook afbeeldingen tonen. `drawimage "assets/picture.png" 100 100 320 240` stempelt een lokale afbeelding in de tekening, in dezelfde volgorde als de waskrijtstreken. De afbeelding ligt zoals de tekening op het papier, en een ontbrekend of beschadigd bestand toont een zwart vak met een rode X in plaats van het programma te stoppen. Afbeeldingen werken in projecten met API-versie 2; losse scripts blijven op versie 1.

## 10. Als er iets misgaat

Crayon vertelt je het bestand en de regel wanneer een programma een fout bevat, en draait terug naar de editor met de regel gemarkeerd.

Veelvoorkomende fouten:

| Fout | Wat te doen |
|---|---|
| `pen blurple` | Gebruik een echte X11-kleurnaam of een hexkleur |
| `lijn 10 20` | `lijn` heeft vier getallen nodig |
| `cirkel` | `cirkel` heeft drie getallen nodig |
| Een ontbrekend `einde` | Sluit elke `lus` en elke `als` |

De opdracht `help` toont de lijst met opdrachten. In de editor toont `help("cirkel")` details over één opdracht.

## 11. Waar nu heen

Probeer de kleuren, de grootte van het huis of de snelheid van de zon te veranderen. Voeg meer mensen, sterren of wolken toe. Als je je op je gemak voelt, kun je ook `.lua`-scripts schrijven, met de volledige Lua-taal tot je beschikking.

De meeste scripts zijn **losse scripts**: één `.crayon`- of `.lua`-bestand dat op zichzelf draait. Losse scripts gebruiken altijd API-versie 1 en Engelse namen voor opdrachten en sleutelwoorden. Een **project** is een `.crapp`-bestand dat scripts, afbeeldingen en een manifest bundelt. Het veld `api_version` in het manifest kiest de API-versie van het project, 1 of 2, en kan opdrachten en sleutelwoorden vertaalde namen geven via `[localization.language]`. Het tabblad **Details** toont de API-versie en de taal; nieuwe projecten die worden gemaakt terwijl de app in een andere taal staat, krijgen de bijbehorende vertaalde woordenschat.


**Veel tekenplezier!**
