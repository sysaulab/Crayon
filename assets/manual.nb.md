# Crayon-håndboken

**Crayon** er et tegneprogram for folk som vil lage bilder *og* få dem til å bevege seg. Du tegner ved å skrive et **program**: en liste med instruksjoner som Crayon følger fra toppen og ned.

Denne håndboken begynner med det grunnleggende og slutter med en liten animert scene: et hus, solen og en familie som vinker til deg.

Trykk **ESC** for å snu siden og se tegningen. Trykk **ESC** igjen for å gå tilbake til editoren.

---

## 1. Et program er en liste med instruksjoner

Et program er som en oppskrift. Hver linje forteller Crayon å gjøre én ting. Rekkefølgen betyr noe: hvis du tegner solen etter himmelen, vises solen oppå.

Prøv dette i editoren, og trykk deretter ESC:

```crayon
-- version 1
-- translate clear tøm
-- translate fullcircle sirkelfylt
-- translate pen penn

tøm skyblue
penn yellow
sirkelfylt 800 300 100
```

`tøm` fyller siden. `penn` velger en farge. `sirkelfylt` tegner en fylt sirkel.

## 2. Former

Crayon har enkle tegnekommandoer. De fleste tar koordinater i piksler. Lerretet er **1600 piksler bredt** og **1200 piksler høyt**. Øverste venstre hjørne er `0 0`; x vokser mot høyre, y vokser nedover.

| Kommando | Det den tegner |
|---|---|
| `linje x1 y1 x2 y2` | En rett linje |
| `sirkel cx cy r` | En sirkelkontur |
| `sirkelfylt cx cy r` | En fylt sirkel |
| `ellipse cx cy rx ry` | En ellipsekontur (versjon 2) |
| `ellipsefylt cx cy rx ry` | En fylt ellipse (versjon 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfylt x y w h` | Et fylt rektangel |
| `polygon x1 y1 x2 y2 ...` | En lukket kontur |
| `polygonfylt x1 y1 x2 y2 ...` | En fylt form |
| `prikk x y` | Én fast prikk |
| `flekk x y` | Én svak flekk |

Her er et enkelt hus:

```crayon
-- version 1
-- translate fullpolygon polygonfylt
-- translate fullrectangle rektangelfylt
-- translate pen penn

penn brown
rektangelfylt 550 600 400 300
penn red
polygonfylt 520 600 750 420 980 600
penn black
rektangelfylt 700 760 100 140
penn lightyellow
rektangelfylt 590 670 80 80
rektangelfylt 830 670 80 80
```

## 3. Farger

Bruk X11-fargenavn som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Navn med flere ord trenger anførselstegn. Du kan også bruke heksfarger: `#f00` er rødt, og `#FF0000` er samme røde farge.

```crayon
-- version 1
-- translate fullcircle sirkelfylt
-- translate line linje
-- translate pen penn

penn "light goldenrod yellow"
linje 100 100 500 500
penn #2a9d8f
sirkelfylt 800 600 120
```

## 4. Variabler og matematikk

En **variabel** lagrer en verdi slik at du kan bruke den senere. Det gjør bilder lettere å endre.

```crayon
-- version 1
-- translate fullcircle sirkelfylt
-- translate pen penn

midt_x = 800
midt_y = 600
radius = 120
penn orange
sirkelfylt midt_x midt_y radius
```

Du kan regne med `+`, `-`, `*` og `/`:

```crayon
-- version 1
-- translate line linje
-- translate pen penn

start = 300
slutt_x = start + 500
penn blue
linje start 900 slutt_x 900
```

## 5. Å ta valg

`hvis` kjører noen linjer bare når noe er sant. `ellers` kjører andre linjer ellers. `slutt` avslutter `hvis`.

```crayon
-- version 1
-- translate drawtext skrivtekst
-- translate else ellers
-- translate end slutt
-- translate if hvis
-- translate pen penn
-- translate then så

poeng = 7
hvis poeng > 5 så
  penn green
  skrivtekst "Bra jobbet!"
ellers
  penn red
  skrivtekst "Prøv igjen"
slutt
```

## 6. Å gjenta ting

En `løkke` gjentar linjene inni seg til noe stopper den. `stopp` forlater løkken. `slutt` avslutter løkken.

```crayon
-- version 1
-- translate break stopp
-- translate end slutt
-- translate fullcircle sirkelfylt
-- translate if hvis
-- translate loop løkke
-- translate pen penn
-- translate then så

penn blue
x = 100
løkke
  sirkelfylt x 300 20
  x = x + 60
  hvis x > 1000 så
    stopp
  slutt
slutt
```

## 7. Animasjon med snu

Crayon kan vise bilder som i en flipbok. `animasjon` starter flipboken. Hver gang du kaller `snu`, viser Crayon den gjeldende tegningen og venter på neste bilde. `animasjonav` stopper.

```crayon
-- version 1
-- translate break stopp
-- translate clear tøm
-- translate end slutt
-- translate flip snu
-- translate flipoff animasjonav
-- translate flipon animasjon
-- translate fullcircle sirkelfylt
-- translate if hvis
-- translate loop løkke
-- translate pen penn
-- translate then så

animasjon 30
bilde = 0
løkke
  tøm skyblue
  penn yellow
  sirkelfylt 200 + bilde * 8 300 80
  bilde = bilde + 1
  hvis bilde > 100 så
    stopp
  slutt
  snu
slutt
animasjonav
```

Tallet etter `animasjon` er bildefrekvensen: 30 bilder per sekund.

## 8. En hel scene: hus, sol og familie

Nå setter vi alt sammen. Dette programmet tegner et hus, en sol og tre personer. Solen beveger seg over himmelen, og personene vinker.

```crayon
-- version 1
-- translate clear tøm
-- translate else ellers
-- translate end slutt
-- translate flip snu
-- translate flipon animasjon
-- translate fullcircle sirkelfylt
-- translate fullpolygon polygonfylt
-- translate fullrectangle rektangelfylt
-- translate if hvis
-- translate line linje
-- translate loop løkke
-- translate pen penn
-- translate then så

animasjon 30
bilde = 0
solx = 250

løkke
  tøm skyblue

  -- sol og stråler
  penn yellow
  sirkelfylt solx 240 90
  linje solx - 140 240 solx - 100 240
  linje solx + 100 240 solx + 140 240
  linje solx 100 solx 140
  linje solx 340 solx 380
  linje solx - 100 140 solx - 70 170
  linje solx + 100 140 solx + 70 170
  linje solx - 100 340 solx - 70 310
  linje solx + 100 340 solx + 70 310

  -- bakken
  penn green
  rektangelfylt 0 900 1600 300

  -- huset
  penn brown
  rektangelfylt 550 600 400 300
  penn red
  polygonfylt 520 600 750 420 980 600
  penn black
  rektangelfylt 700 760 100 140
  penn lightyellow
  rektangelfylt 590 670 80 80
  rektangelfylt 830 670 80 80

  -- folkene
  vink = bilde % 20

  penn black
  sirkelfylt 1120 760 35
  linje 1120 795 1120 910
  linje 1120 910 1090 990
  linje 1120 910 1150 990

  sirkelfylt 1320 740 35
  linje 1320 775 1320 900
  linje 1320 900 1290 980
  linje 1320 900 1350 980

  sirkelfylt 1220 850 25
  linje 1220 875 1220 960
  linje 1220 960 1200 1010
  linje 1220 960 1240 1010

  -- vinkende armer
  hvis vink < 10 så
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
  slutt

  bilde = bilde + 1
  solx = 250 + (bilde * 6) % 1100
  snu
slutt
```

Solen beveger seg fordi `solx` endrer seg hvert bilde. Armene endrer seg fordi `vink` veksler mellom to stillinger. `løkke` fortsetter å tegne nye bilder, og `snu` viser dem.

## 9. Tekst

`skrivtekst` skriver tekst ved markøren og går videre til neste linje:

```crayon
-- version 1
-- translate drawtext skrivtekst
-- translate pen penn

penn black
skrivtekst "Hei!"
skrivtekst "Crayon kan skrive også."
```

Tekststiler er ord som `fet`, `kursiv`, `understreket`, `tynn`, `tung`, `kondensert` og `utvidet`.

```crayon
-- version 1
-- translate bold fet
-- translate drawtext skrivtekst
-- translate italic kursiv

skrivtekst "Stor nyhet" fet
skrivtekst "En stille melding" kursiv
```

## 10. Når noe går galt

Crayon forteller deg filen og linjen når et program har en feil, og snur tilbake til editoren med linjen uthevet.

Vanlige feil:

| Feil | Hva du gjør |
|---|---|
| `penn blurple` | Bruk et ekte X11-fargenavn eller en heksfarge |
| `linje 10 20` | `linje` trenger fire tall |
| `sirkel` | `sirkel` trenger tre tall |
| En manglende `slutt` | Avslutt hver `løkke` og hver `hvis`-blokk |

Kommandoen `hjelp` viser kommandolisten. Inne i editoren viser `hjelp("sirkel")` detaljer om én kommando.

## 11. Hvor du kan gå videre

Prøv å endre fargene, størrelsen på huset eller farten til solen. Legg til flere personer, stjerner eller skyer. Når du føler deg trygg, kan du også skrive `.lua`-skript, som har hele Lua-språket tilgjengelig.

**Ha det gøy med å tegne!**
