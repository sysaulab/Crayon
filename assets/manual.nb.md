# Crayon-håndboken

**Crayon** er et tegneprogram for folk som vil lage bilder *og* få dem til å bevege seg. Du tegner ved å skrive et **program**: en liste med instruksjoner som Crayon følger fra toppen og ned.

Denne håndboken begynner med det grunnleggende og slutter med en liten animert scene: et hus, solen og en familie som vinker til deg.

Trykk **ESC** for å snu siden og se tegningen. Trykk **ESC** igjen for å gå tilbake til editoren.

---

## 1. Et program er en liste med instruksjoner

Et program er som en oppskrift. Hver linje forteller Crayon å gjøre én ting. Rekkefølgen betyr noe: hvis du tegner solen etter himmelen, vises solen oppå.

Prøv dette i editoren, og trykk deretter ESC:

```crayon
-- locale nb
tøm skyblue
penn yellow
sirkel_fylt 800 300 100
```

`tøm` fyller siden. `penn` velger en farge. `sirkel_fylt` tegner en fylt sirkel.

## 2. Former

Crayon har enkle tegnekommandoer. De fleste tar koordinater i piksler. Lerretet er **1600 piksler bredt** og **1200 piksler høyt**. Øverste venstre hjørne er `0 0`; x vokser mot høyre, y vokser nedover.

| Kommando | Det den tegner |
|---|---|
| `linje x1 y1 x2 y2` | En rett linje |
| `sirkel cx cy r` | En sirkelkontur |
| `sirkel_fylt cx cy r` | En fylt sirkel |
| `rektangel x y w h` | En rektangelkontur |
| `rektangel_fylt x y w h` | Et fylt rektangel |
| `polygon x1 y1 x2 y2 ...` | En lukket kontur |
| `polygon_fylt x1 y1 x2 y2 ...` | En fylt form |
| `prikk x y` | Én fast prikk |
| `flekk x y` | Én svak flekk |

Her er et enkelt hus:

```crayon
-- locale nb
penn brown
rektangel_fylt 550 600 400 300
penn red
polygon_fylt 520 600 750 420 980 600
penn black
rektangel_fylt 700 760 100 140
penn lightyellow
rektangel_fylt 590 670 80 80
rektangel_fylt 830 670 80 80
```

## 3. Farger

Bruk X11-fargenavn som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Navn med flere ord trenger anførselstegn. Du kan også bruke heksfarger: `#f00` er rødt, og `#FF0000` er samme røde farge.

```crayon
-- locale nb
penn "light goldenrod yellow"
linje 100 100 500 500
penn #2a9d8f
sirkel_fylt 800 600 120
```

## 4. Variabler og matematikk

En **variabel** lagrer en verdi slik at du kan bruke den senere. Det gjør bilder lettere å endre.

```crayon
-- locale nb
midt_x = 800
midt_y = 600
radius = 120
penn orange
sirkel_fylt midt_x midt_y radius
```

Du kan regne med `+`, `-`, `*` og `/`:

```crayon
-- locale nb
start = 300
slutt_x = start + 500
penn blue
linje start 900 slutt_x 900
```

## 5. Å ta valg

`hvis` kjører noen linjer bare når noe er sant. `ellers` kjører andre linjer ellers. `slutt` avslutter `hvis`.

```crayon
-- locale nb
poeng = 7
hvis poeng > 5 så
  penn green
  skriv_tekst "Bra jobbet!"
ellers
  penn red
  skriv_tekst "Prøv igjen"
slutt
```

## 6. Å gjenta ting

En `løkke` gjentar linjene inni seg til noe stopper den. `stopp` forlater løkken. `slutt` avslutter løkken.

```crayon
-- locale nb
penn blue
x = 100
løkke
  sirkel_fylt x 300 20
  x = x + 60
  hvis x > 1000 så
    stopp
  slutt
slutt
```

## 7. Animasjon med snu

Crayon kan vise bilder som i en flipbok. `animasjon` starter flipboken. Hver gang du kaller `snu`, viser Crayon den gjeldende tegningen og venter på neste bilde. `animasjon_av` stopper.

```crayon
-- locale nb
animasjon 30
bilde = 0
løkke
  tøm skyblue
  penn yellow
  sirkel_fylt 200 + bilde * 8 300 80
  bilde = bilde + 1
  hvis bilde > 100 så
    stopp
  slutt
  snu
slutt
animasjon_av
```

Tallet etter `animasjon` er bildefrekvensen: 30 bilder per sekund.

## 8. En hel scene: hus, sol og familie

Nå setter vi alt sammen. Dette programmet tegner et hus, en sol og tre personer. Solen beveger seg over himmelen, og personene vinker.

```crayon
-- locale nb
animasjon 30
bilde = 0
solx = 250

løkke
  tøm skyblue

  -- sol og stråler
  penn yellow
  sirkel_fylt solx 240 90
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
  rektangel_fylt 0 900 1600 300

  -- huset
  penn brown
  rektangel_fylt 550 600 400 300
  penn red
  polygon_fylt 520 600 750 420 980 600
  penn black
  rektangel_fylt 700 760 100 140
  penn lightyellow
  rektangel_fylt 590 670 80 80
  rektangel_fylt 830 670 80 80

  -- folkene
  vink = bilde % 20

  penn black
  sirkel_fylt 1120 760 35
  linje 1120 795 1120 910
  linje 1120 910 1090 990
  linje 1120 910 1150 990

  sirkel_fylt 1320 740 35
  linje 1320 775 1320 900
  linje 1320 900 1290 980
  linje 1320 900 1350 980

  sirkel_fylt 1220 850 25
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

`skriv_tekst` skriver tekst ved markøren og går videre til neste linje:

```crayon
-- locale nb
penn black
skriv_tekst "Hei!"
skriv_tekst "Crayon kan skrive også."
```

Tekststiler er ord som `fet`, `kursiv`, `understreket`, `tynn`, `tung`, `kondensert` og `utvidet`.

```crayon
-- locale nb
skriv_tekst "Stor nyhet" fet
skriv_tekst "En stille melding" kursiv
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
