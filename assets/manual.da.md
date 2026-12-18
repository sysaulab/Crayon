# Crayon-manualen

**Crayon** er et tegneprogram til folk, der vil lave billeder *og* få dem til at bevæge sig. Du tegner ved at skrive et **program**: en liste af instruktioner, som Crayon følger fra top til bund.

Denne manual begynder med det grundlæggende og slutter med en lille animeret scene: et hus, solen og en familie, der vinker til dig.

Tryk på **ESC** for at vende siden og se din tegning. Tryk på **ESC** igen for at komme tilbage til editoren.

---

## 1. Et program er en liste af instruktioner

Et program er som en opskrift. Hver linje fortæller Crayon, at den skal gøre én ting. Rækkefølgen betyder noget: hvis du tegner solen efter himlen, kommer solen ovenpå.

Prøv dette i editoren, og tryk derefter på ESC:

```crayon
-- version 1
-- translate clear ryd
-- translate fullcircle cirkelfyldt

ryd skyblue
pen yellow
cirkelfyldt 800 300 100
```

`ryd` fylder siden. `pen` vælger en farve. `cirkelfyldt` tegner en fyldt cirkel.

## 2. Former

Crayon har enkle tegnekommandoer. De fleste tager koordinater i pixels. Lærredet er **1600 pixels bredt** og **1200 pixels højt**. Øverste venstre hjørne er `0 0`; x vokser mod højre, y vokser nedad.

| Kommando | Hvad den tegner |
|---|---|
| `linje x1 y1 x2 y2` | En lige linje |
| `cirkel cx cy r` | En cirkelkontur |
| `cirkelfyldt cx cy r` | En fyldt cirkel |
| `ellipse cx cy rx ry` | En ellipsekontur (version 2) |
| `ellipsefyldt cx cy rx ry` | Et fyldt ellipse (version 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfyldt x y w h` | Et fyldt rektangel |
| `polygon x1 y1 x2 y2 ...` | En lukket kontur |
| `polygonfyldt x1 y1 x2 y2 ...` | En fyldt form |
| `prik x y` | En enkelt fast prik |
| `plet x y` | En enkelt svag prik |

Her er et enkelt hus:

```crayon
-- version 1
-- translate fullpolygon polygonfyldt
-- translate fullrectangle rektangelfyldt

pen brown
rektangelfyldt 550 600 400 300
pen red
polygonfyldt 520 600 750 420 980 600
pen black
rektangelfyldt 700 760 100 140
pen lightyellow
rektangelfyldt 590 670 80 80
rektangelfyldt 830 670 80 80
```

## 3. Farver

Brug X11-farvenavne som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Navne med flere ord skal stå i anførselstegn. Du kan også bruge hex-farver: `#f00` er rød, og `#FF0000` er den samme røde.

```crayon
-- version 1
-- translate fullcircle cirkelfyldt
-- translate line linje

pen "light goldenrod yellow"
linje 100 100 500 500
pen #2a9d8f
cirkelfyldt 800 600 120
```

## 4. Variabler og matematik

En **variabel** gemmer en værdi, så du kan bruge den senere. Det gør billeder lettere at ændre.

```crayon
-- version 1
-- translate fullcircle cirkelfyldt

cx = 800
cy = 600
r = 120
pen orange
cirkelfyldt cx cy r
```

Du kan regne med `+`, `-`, `*` og `/`:

```crayon
-- version 1
-- translate line linje

left = 300
right = left + 500
pen blue
linje left 900 right 900
```

## 5. At træffe valg

`hvis` kører kun nogle linjer, når noget er sandt. `ellers` kører andre linjer i stedet. `slut` lukker `hvis`.

```crayon
-- version 1
-- translate drawtext skrivtekst
-- translate else ellers
-- translate end slut
-- translate if hvis
-- translate then så

score = 7
hvis score > 5 så
  pen green
  skrivtekst "Godt klaret!"
ellers
  pen red
  skrivtekst "Prøv igen"
slut
```

## 6. At gentage ting

En `løkke` gentager linjerne indeni, indtil noget stopper den. `bryd` forlader løkken. `slut` lukker løkken.

```crayon
-- version 1
-- translate break bryd
-- translate end slut
-- translate fullcircle cirkelfyldt
-- translate if hvis
-- translate loop løkke
-- translate then så

pen blue
x = 100
løkke
  cirkelfyldt x 300 20
  x = x + 60
  hvis x > 1000 så
    bryd
  slut
slut
```

## 7. Animation med drej

Crayon kan vise billeder som i en flipbog. `animation` starter flipbogen. Hver gang du kalder `drej`, viser Crayon den aktuelle tegning og venter på næste billede. `animationfra` stopper.

```crayon
-- version 1
-- translate break bryd
-- translate clear ryd
-- translate end slut
-- translate flip drej
-- translate flipoff animationfra
-- translate flipon animation
-- translate fullcircle cirkelfyldt
-- translate if hvis
-- translate loop løkke
-- translate then så

animation 30
frame = 0
løkke
  ryd skyblue
  pen yellow
  cirkelfyldt 200 + frame * 8 300 80
  frame = frame + 1
  hvis frame > 100 så
    bryd
  slut
  drej
slut
animationfra
```

Tallet efter `animation` er billedhastigheden: 30 billeder i sekundet.

## 8. En hel scene: hus, sol og familie

Nu samler vi det hele. Dette program tegner et hus, en sol og tre mennesker. Solen bevæger sig hen over himlen, og menneskene vinker.

```crayon
-- version 1
-- translate clear ryd
-- translate else ellers
-- translate end slut
-- translate flip drej
-- translate flipon animation
-- translate fullcircle cirkelfyldt
-- translate fullpolygon polygonfyldt
-- translate fullrectangle rektangelfyldt
-- translate if hvis
-- translate line linje
-- translate loop løkke
-- translate then så

animation 30
frame = 0
sunx = 250

løkke
  ryd skyblue

  -- sol og stråler
  pen yellow
  cirkelfyldt sunx 240 90
  linje sunx - 140 240 sunx - 100 240
  linje sunx + 100 240 sunx + 140 240
  linje sunx 100 sunx 140
  linje sunx 340 sunx 380
  linje sunx - 100 140 sunx - 70 170
  linje sunx + 100 140 sunx + 70 170
  linje sunx - 100 340 sunx - 70 310
  linje sunx + 100 340 sunx + 70 310

  -- jord
  pen green
  rektangelfyldt 0 900 1600 300

  -- hus
  pen brown
  rektangelfyldt 550 600 400 300
  pen red
  polygonfyldt 520 600 750 420 980 600
  pen black
  rektangelfyldt 700 760 100 140
  pen lightyellow
  rektangelfyldt 590 670 80 80
  rektangelfyldt 830 670 80 80

  -- mennesker
  wave = frame % 20

  pen black
  cirkelfyldt 1120 760 35
  linje 1120 795 1120 910
  linje 1120 910 1090 990
  linje 1120 910 1150 990

  cirkelfyldt 1320 740 35
  linje 1320 775 1320 900
  linje 1320 900 1290 980
  linje 1320 900 1350 980

  cirkelfyldt 1220 850 25
  linje 1220 875 1220 960
  linje 1220 960 1200 1010
  linje 1220 960 1240 1010

  -- vinkende arme
  hvis wave < 10 så
    linje 1120 830 1070 780
    linje 1120 830 1170 830
    linje 1320 810 1270 760
    linje 1320 810 1370 810
    linje 1220 900 1190 860
    linje 1220 900 1250 870
  ellers
    linje 1120 830 1070 830
    linje 1120 830 1170 780
    linje 1320 810 1270 810
    linje 1320 810 1370 760
    linje 1220 900 1190 870
    linje 1220 900 1250 860
  slut

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  drej
slut
```

Solen bevæger sig, fordi `sunx` ændrer sig for hvert billede. Armene ændrer sig, fordi `wave` skifter mellem to stillinger. `løkke` bliver ved med at tegne nye billeder, og `drej` viser dem.

## 9. Tekst

`skrivtekst` skriver tekst ved markøren og går videre til næste linje:

```crayon
-- version 1
-- translate drawtext skrivtekst

pen black
skrivtekst "Hej!"
skrivtekst "Crayon kan også skrive."
```

Tekststile er ord som `fed`, `kursiv`, `understreget`, `tynd`, `tung`, `kondenseret` og `udvidet`.

```crayon
-- version 1
-- translate bold fed
-- translate drawtext skrivtekst
-- translate italic kursiv

skrivtekst "Stor nyhed" fed
skrivtekst "En stille note" kursiv
```

## 10. Når noget går galt

Crayon fortæller dig filen og linjen, når et program har en fejl, og vender tilbage til editoren med linjen fremhævet.

Almindelige fejl:

| Fejl | Hvad du skal gøre |
|---|---|
| `pen blurple` | Brug et rigtigt X11-farvenavn eller en hex-farve |
| `linje 10 20` | `linje` kræver fire tal |
| `cirkel` | `cirkel` kræver tre tal |
| Et manglende `slut` | Luk hver `løkke` og `hvis` |

Kommandoen `hjælp` viser listen over kommandoer. Inde i editoren viser `hjælp("linje")` detaljer om én kommando.

## 11. Hvad du kan lave nu

Prøv at ændre farverne, husets størrelse eller solens hastighed. Tilføj flere mennesker, stjerner eller skyer. Når du er tryg ved det, kan du også skrive `.lua`-scripts, hvor hele Lua-sproget er tilgængeligt.

**God fornøjelse med at tegne!**
