# De Crayon-handleiding

**Crayon** is een tekenprogramma voor mensen die plaatjes willen maken *en* ze willen laten bewegen. Je tekent door een **programma** te schrijven: een lijst opdrachten die Crayon van boven naar beneden volgt.

Deze handleiding begint bij de basis en eindigt met een kleine geanimeerde scène: een huis, de zon en een gezin dat naar je zwaait.

Druk op **ESC** om de pagina om te draaien en je tekening te zien. Druk nog eens op **ESC** om terug te gaan naar de editor.

---

## 1. Een programma is een lijst opdrachten

Een programma is als een recept. Elke regel zegt Crayon één ding te doen. De volgorde is belangrijk: als je de zon na de lucht tekent, verschijnt de zon erbovenop.

Probeer dit in de editor en druk dan op ESC:

```crayon
-- locale nl
wissen skyblue
pen yellow
cirkel_gevuld 800 300 100
```

`wissen` vult de pagina. `pen` kiest een kleur. `cirkel_gevuld` tekent een gevulde cirkel.

## 2. Vormen

Crayon heeft eenvoudige tekenopdrachten. De meeste gebruiken coördinaten in pixels. Het doek is **1600 pixels breed** en **1200 pixels hoog**. De linkerbovenhoek is `0 0`; x groeit naar rechts en y groeit naar beneden.

| Opdracht | Wat ze tekent |
|---|---|
| `lijn x1 y1 x2 y2` | Een rechte lijn |
| `cirkel cx cy r` | De omtrek van een cirkel |
| `cirkel_gevuld cx cy r` | Een gevulde cirkel |
| `rechthoek x y w h` | De omtrek van een rechthoek |
| `rechthoek_gevuld x y w h` | Een gevulde rechthoek |
| `veelhoek x1 y1 x2 y2 ...` | Een gesloten omtrek |
| `veelhoek_gevuld x1 y1 x2 y2 ...` | Een gevulde vorm |
| `stip x y` | Eén solide stip |
| `vlek x y` | Eén vage vlek |

Hier is een eenvoudig huis:

```crayon
-- locale nl
pen brown
rechthoek_gevuld 550 600 400 300
pen red
veelhoek_gevuld 520 600 750 420 980 600
pen black
rechthoek_gevuld 700 760 100 140
pen lightyellow
rechthoek_gevuld 590 670 80 80
rechthoek_gevuld 830 670 80 80
```

## 3. Kleuren

Gebruik X11-kleurnamen zoals `red`, `skyblue`, `lightyellow` of `light goldenrod yellow`. Namen met meerdere woorden moeten tussen aanhalingstekens. Je kunt ook hexkleuren gebruiken: `#f00` is rood en `#FF0000` is hetzelfde rood.

```crayon
-- locale nl
pen "light goldenrod yellow"
lijn 100 100 500 500
pen #2a9d8f
cirkel_gevuld 800 600 120
```

## 4. Variabelen en rekenen

Een **variabele** bewaart een waarde zodat je die later kunt gebruiken. Dat maakt tekeningen makkelijker aan te passen.

```crayon
-- locale nl
cx = 800
cy = 600
r = 120
pen orange
cirkel_gevuld cx cy r
```

Je kunt rekenen met `+`, `-`, `*` en `/`:

```crayon
-- locale nl
links = 300
rechts = links + 500
pen blue
lijn links 900 rechts 900
```

## 5. Keuzes maken

`als` voert sommige regels alleen uit als iets waar is. `anders` voert andere regels uit. `einde` sluit de `als`.

```crayon
-- locale nl
score = 7
als score > 5 dan
  pen green
  tekst_tekenen "Goed gedaan!"
anders
  pen red
  tekst_tekenen "Probeer opnieuw"
einde
```

## 6. Dingen herhalen

Een `lus` herhaalt de regels erin tot iets hem stopt. `stop` verlaat de lus. `einde` sluit de lus.

```crayon
-- locale nl
pen blue
x = 100
lus
  cirkel_gevuld x 300 20
  x = x + 60
  als x > 1000 dan
    stop
  einde
einde
```

## 7. Animatie met draaien

Crayon kan beelden tonen als een flipboek. `animatie` start het flipboek. Elke keer dat je `draaien` aanroept, toont Crayon de huidige tekening en wacht op het volgende beeld. `animatie_uit` stopt.

```crayon
-- locale nl
animatie 30
beeld = 0
lus
  wissen skyblue
  pen yellow
  cirkel_gevuld 200 + beeld * 8 300 80
  beeld = beeld + 1
  als beeld > 100 dan
    stop
  einde
  draaien
einde
animatie_uit
```

Het getal na `animatie` is de beeldsnelheid: 30 beelden per seconde.

## 8. Een hele scène: huis, zon en gezin

Nu zetten we alles samen. Dit programma tekent een huis, een zon en drie mensen. De zon beweegt over de lucht en de mensen zwaaien.

```crayon
-- locale nl
animatie 30
beeld = 0
zonx = 250

lus
  wissen skyblue

  -- zon en stralen
  pen yellow
  cirkel_gevuld zonx 240 90
  lijn zonx - 140 240 zonx - 100 240
  lijn zonx + 100 240 zonx + 140 240
  lijn zonx 100 zonx 140
  lijn zonx 340 zonx 380
  lijn zonx - 100 140 zonx - 70 170
  lijn zonx + 100 140 zonx + 70 170
  lijn zonx - 100 340 zonx - 70 310
  lijn zonx + 100 340 zonx + 70 310

  -- grond
  pen green
  rechthoek_gevuld 0 900 1600 300

  -- huis
  pen brown
  rechthoek_gevuld 550 600 400 300
  pen red
  veelhoek_gevuld 520 600 750 420 980 600
  pen black
  rechthoek_gevuld 700 760 100 140
  pen lightyellow
  rechthoek_gevuld 590 670 80 80
  rechthoek_gevuld 830 670 80 80

  -- mensen
  zwaai = beeld % 20

  pen black
  cirkel_gevuld 1120 760 35
  lijn 1120 795 1120 910
  lijn 1120 910 1090 990
  lijn 1120 910 1150 990

  cirkel_gevuld 1320 740 35
  lijn 1320 775 1320 900
  lijn 1320 900 1290 980
  lijn 1320 900 1350 980

  cirkel_gevuld 1220 850 25
  lijn 1220 875 1220 960
  lijn 1220 960 1200 1010
  lijn 1220 960 1240 1010

  -- zwaaiende armen
  als zwaai < 10 dan
    lijn 1120 830 1070 780
    lijn 1120 830 1170 830
    lijn 1320 810 1270 760
    lijn 1320 810 1370 810
    lijn 1220 900 1190 860
    lijn 1220 900 1250 870
  anders
    lijn 1120 830 1070 830
    lijn 1120 830 1170 780
    lijn 1320 810 1270 810
    lijn 1320 810 1370 760
    lijn 1220 900 1190 870
    lijn 1220 900 1250 860
  einde

  beeld = beeld + 1
  zonx = 250 + (beeld * 6) % 1100
  draaien
einde
```

De zon beweegt omdat `zonx` elk beeld verandert. De armen veranderen omdat `zwaai` tussen twee houdingen wisselt. De `lus` blijft nieuwe beelden tekenen en `draaien` toont ze.

## 9. Tekst

`tekst_tekenen` schrijft tekst bij de cursor en gaat naar de volgende regel:

```crayon
-- locale nl
pen black
tekst_tekenen "Hallo!"
tekst_tekenen "Crayon kan ook schrijven."
```

Tekststijlen zijn woorden zoals `vet`, `cursief`, `onderstreept`, `dun`, `zwaar`, `smal` en `breed`.

```crayon
-- locale nl
tekst_tekenen "Groot nieuws" vet
tekst_tekenen "Een stille noot" cursief
```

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

**Veel tekenplezier!**
