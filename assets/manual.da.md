# Crayon-manualen

**Crayon** er et tegneprogram til folk, der vil lave billeder *og* få dem til at bevæge sig. Du tegner ved at skrive et **program**: en liste af instruktioner, som Crayon følger fra top til bund.

Denne manual begynder med det grundlæggende og slutter med en lille animeret scene: et hus, solen og en familie, der vinker til dig.

Tryk på **ESC** for at vende siden og se din tegning. Tryk på **ESC** igen for at komme tilbage til editoren.

---

## 1. Et program er en liste af instruktioner

Et program er som en opskrift. Hver linje fortæller Crayon, at den skal gøre én ting. Rækkefølgen betyder noget: hvis du tegner solen efter himlen, kommer solen ovenpå.

Prøv dette i editoren, og tryk derefter på ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`ryd` fylder siden. `pen` vælger en farve. `cirkelfyldt` tegner en fyldt cirkel.

## 2. Former

Crayon har enkle tegnekommandoer. De fleste tager koordinater i pixels. Lærredet er **1600 pixels bredt** og **1200 pixels højt**. Øverste venstre hjørne er `0 0`; x vokser mod højre, y vokser nedad.

| Kommando | Hvad den tegner |
|---|---|
| `linje x1 y1 x2 y2` | En lige linje |
| `cirkel cx cy r` | En cirkelkontur |
| `cirkelfyldt cx cy r` | En fyldt cirkel |
| `ellipse cx cy rx ry` | En ellipsekontur (kræver et projekt med API-version 2) |
| `ellipsefyldt cx cy rx ry` | Et fyldt ellipse (kræver et projekt med API-version 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfyldt x y w h` | Et fyldt rektangel |
| `polygon x1 y1 x2 y2 ...` | En lukket kontur |
| `polygonfyldt x1 y1 x2 y2 ...` | En fyldt form |
| `prik x y` | En enkelt fast prik |
| `plet x y` | En enkelt svag prik |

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

## 3. Farver

Brug X11-farvenavne som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Navne med flere ord skal stå i anførselstegn. Du kan også bruge hex-farver: `#f00` er rød, og `#FF0000` er den samme røde.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variabler og matematik

En **variabel** gemmer en værdi, så du kan bruge den senere. Det gør billeder lettere at ændre.

```crayon

cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

Du kan regne med `+`, `-`, `*` og `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. At træffe valg

`hvis` kører kun nogle linjer, når noget er sandt. `ellers` kører andre linjer i stedet. `slut` lukker `hvis`.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "Godt klaret!"
else
  pen red
  drawtext "Prøv igen"
end
```

## 6. At gentage ting

En `løkke` gentager linjerne indeni, indtil noget stopper den. `bryd` forlader løkken. `slut` lukker løkken.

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

## 7. Animation med drej

Crayon kan vise billeder som i en flipbog. `animation` starter flipbogen. Hver gang du kalder `drej`, viser Crayon den aktuelle tegning og venter på næste billede. `animationfra` stopper.

```crayon

flipon 30
frame = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + frame * 8 300 80
  frame = frame + 1
  if frame > 100 then
    break
  end
  flip
end
flipoff
```

Tallet efter `animation` er billedhastigheden: 30 billeder i sekundet.

## 8. En hel scene: hus, sol og familie

Nu samler vi det hele. Dette program tegner et hus, en sol og tre mennesker. Solen bevæger sig hen over himlen, og menneskene vinker.

```crayon

flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- sol og stråler
  pen yellow
  fullcircle sunx 240 90
  line sunx - 140 240 sunx - 100 240
  line sunx + 100 240 sunx + 140 240
  line sunx 100 sunx 140
  line sunx 340 sunx 380
  line sunx - 100 140 sunx - 70 170
  line sunx + 100 140 sunx + 70 170
  line sunx - 100 340 sunx - 70 310
  line sunx + 100 340 sunx + 70 310

  -- jord
  pen green
  fullrectangle 0 900 1600 300

  -- hus
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- mennesker
  wave = frame % 20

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

  -- vinkende arme
  if wave < 10 then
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

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  flip
end
```

Solen bevæger sig, fordi `sunx` ændrer sig for hvert billede. Armene ændrer sig, fordi `wave` skifter mellem to stillinger. `løkke` bliver ved med at tegne nye billeder, og `drej` viser dem.

## 9. Tekst

`skrivtekst` skriver tekst ved markøren og går videre til næste linje:

```crayon

pen black
drawtext "Hej!"
drawtext "Crayon kan også skrive."
```

Tekststile er ord som `fed`, `kursiv`, `understreget`, `tynd`, `tung`, `kondenseret` og `udvidet`.

```crayon

drawtext "Stor nyhed" bold
drawtext "En stille note" italic
```

Projekter kan også vise billeder. `drawimage "assets/picture.png" 100 100 320 240` sætter et lokalt billede ind i tegningen i samme rækkefølge som farvekridtstregerne. Billedet ligger på papiret som tegningen, og en manglende eller ødelagt fil viser en sort boks med et rødt X i stedet for at stoppe programmet. Billeder virker i projekter med API-version 2; løse scripts forbliver på version 1.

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

De fleste scripts er **løse scripts**: én `.crayon`- eller `.lua`-fil, der kører for sig selv. Løse scripts bruger altid API-version 1 og engelske kommando- og nøgleordnavne. Et **projekt** er en `.crapp`-fil, der samler scripts, billeder og et manifest. Manifestets `api_version`-felt vælger projektets API-version, 1 eller 2, og kan give kommandoer og nøgleord oversatte navne gennem `[localization.language]`. Fanen **Detaljer** viser API-versionen og sproget; nye projekter, der oprettes, mens appen er på et andet sprog, får det tilsvarende oversatte ordforråd.


**God fornøjelse med at tegne!**
