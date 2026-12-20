# Crayon-håndboken

**Crayon** er et tegneprogram for folk som vil lage bilder *og* få dem til å bevege seg. Du tegner ved å skrive et **program**: en liste med instruksjoner som Crayon følger fra toppen og ned.

Denne håndboken begynner med det grunnleggende og slutter med en liten animert scene: et hus, solen og en familie som vinker til deg.

Trykk **ESC** for å snu siden og se tegningen. Trykk **ESC** igjen for å gå tilbake til editoren.

---

## 1. Et program er en liste med instruksjoner

Et program er som en oppskrift. Hver linje forteller Crayon å gjøre én ting. Rekkefølgen betyr noe: hvis du tegner solen etter himmelen, vises solen oppå.

Prøv dette i editoren, og trykk deretter ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`tøm` fyller siden. `penn` velger en farge. `sirkelfylt` tegner en fylt sirkel.

## 2. Former

Crayon har enkle tegnekommandoer. De fleste tar koordinater i piksler. Lerretet er **1600 piksler bredt** og **1200 piksler høyt**. Øverste venstre hjørne er `0 0`; x vokser mot høyre, y vokser nedover.

| Kommando | Det den tegner |
|---|---|
| `linje x1 y1 x2 y2` | En rett linje |
| `sirkel cx cy r` | En sirkelkontur |
| `sirkelfylt cx cy r` | En fylt sirkel |
| `ellipse cx cy rx ry` | En ellipsekontur (krever et prosjekt med API-versjon 2) |
| `ellipsefylt cx cy rx ry` | En fylt ellipse (krever et prosjekt med API-versjon 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfylt x y w h` | Et fylt rektangel |
| `polygon x1 y1 x2 y2 ...` | En lukket kontur |
| `polygonfylt x1 y1 x2 y2 ...` | En fylt form |
| `prikk x y` | Én fast prikk |
| `flekk x y` | Én svak flekk |

Her er et enkelt hus:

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

## 3. Farger

Bruk X11-fargenavn som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Navn med flere ord trenger anførselstegn. Du kan også bruke heksfarger: `#f00` er rødt, og `#FF0000` er samme røde farge.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variabler og matematikk

En **variabel** lagrer en verdi slik at du kan bruke den senere. Det gjør bilder lettere å endre.

```crayon

midt_x = 800
midt_y = 600
radius = 120
pen orange
fullcircle midt_x midt_y radius
```

Du kan regne med `+`, `-`, `*` og `/`:

```crayon

start = 300
slutt_x = start + 500
pen blue
line start 900 slutt_x 900
```

## 5. Å ta valg

`hvis` kjører noen linjer bare når noe er sant. `ellers` kjører andre linjer ellers. `slutt` avslutter `hvis`.

```crayon

poeng = 7
if poeng > 5 then
  pen green
  drawtext "Bra jobbet!"
else
  pen red
  drawtext "Prøv igjen"
end
```

## 6. Å gjenta ting

En `løkke` gjentar linjene inni seg til noe stopper den. `stopp` forlater løkken. `slutt` avslutter løkken.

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

## 7. Animasjon med snu

Crayon kan vise bilder som i en flipbok. `animasjon` starter flipboken. Hver gang du kaller `snu`, viser Crayon den gjeldende tegningen og venter på neste bilde. `animasjonav` stopper.

```crayon

flipon 30
bilde = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + bilde * 8 300 80
  bilde = bilde + 1
  if bilde > 100 then
    break
  end
  flip
end
flipoff
```

Tallet etter `animasjon` er bildefrekvensen: 30 bilder per sekund.

## 8. En hel scene: hus, sol og familie

Nå setter vi alt sammen. Dette programmet tegner et hus, en sol og tre personer. Solen beveger seg over himmelen, og personene vinker.

```crayon

flipon 30
bilde = 0
solx = 250

loop
  clear skyblue

  -- sol og stråler
  pen yellow
  fullcircle solx 240 90
  line solx - 140 240 solx - 100 240
  line solx + 100 240 solx + 140 240
  line solx 100 solx 140
  line solx 340 solx 380
  line solx - 100 140 solx - 70 170
  line solx + 100 140 solx + 70 170
  line solx - 100 340 solx - 70 310
  line solx + 100 340 solx + 70 310

  -- bakken
  pen green
  fullrectangle 0 900 1600 300

  -- huset
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- folkene
  vink = bilde % 20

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

  -- vinkende armer
  if vink < 10 then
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

  bilde = bilde + 1
  solx = 250 + (bilde * 6) % 1100
  flip
end
```

Solen beveger seg fordi `solx` endrer seg hvert bilde. Armene endrer seg fordi `vink` veksler mellom to stillinger. `løkke` fortsetter å tegne nye bilder, og `snu` viser dem.

## 9. Tekst

`skrivtekst` skriver tekst ved markøren og går videre til neste linje:

```crayon

pen black
drawtext "Hei!"
drawtext "Crayon kan skrive også."
```

Tekststiler er ord som `fet`, `kursiv`, `understreket`, `tynn`, `tung`, `kondensert` og `utvidet`.

```crayon

drawtext "Stor nyhet" bold
drawtext "En stille melding" italic
```

Prosjekter kan også vise bilder. `drawimage "assets/picture.png" 100 100 320 240` stempler et lokalt bilde inn i tegningen, i samme rekkefølge som fargestiftstrekene. Bildet ligger på papiret som tegningen, og en manglende eller ødelagt fil viser en svart boks med et rødt X i stedet for å stoppe programmet. Bilder fungerer i prosjekter med API-versjon 2; løse skript blir værende på versjon 1.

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

De fleste skript er **løse skript**: én `.crayon`- eller `.lua`-fil som kjører for seg selv. Løse skript bruker alltid API-versjon 1 og engelske kommando- og nøkkelordnavn. Et **prosjekt** er en `.crapp`-fil som samler skript, bilder og et manifest. Manifestets `api_version`-felt velger prosjektets API-versjon, 1 eller 2, og kan gi kommandoer og nøkkelord oversatte navn gjennom `[localization.language]`. Fanen **Detaljer** viser API-versjonen og språket; nye prosjekter som opprettes mens appen er på et annet språk, får det tilsvarende oversatte ordforrådet.


**Ha det gøy med å tegne!**
