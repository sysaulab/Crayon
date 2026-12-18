# Crayon-handboken

**Crayon** är ett ritprogram för alla som vill göra bilder *och* få dem att röra på sig. Du ritar genom att skriva ett **program**: en lista med instruktioner som Crayon följer uppifrån och ned.

Den här handboken börjar med det grundläggande och slutar med en liten animerad scen: ett hus, solen och en familj som vinkar till dig.

Tryck på **ESC** för att vända sidan och se din teckning. Tryck på **ESC** igen för att gå tillbaka till redigeraren.

---

## 1. Ett program är en lista med instruktioner

Ett program är som ett recept. Varje rad säger åt Crayon att göra en sak. Ordningen spelar roll: om du ritar solen efter himlen visas solen ovanpå.

Prova det här i redigeraren och tryck sedan på ESC:

```crayon
-- version 1
-- translate clear rensa
-- translate fullcircle cirkelfylld
-- translate pen penna

rensa skyblue
penna yellow
cirkelfylld 800 300 100
```

`rensa` fyller sidan. `penna` väljer en färg. `cirkelfylld` ritar en fylld cirkel.

## 2. Former

Crayon har enkla ritkommandon. De flesta tar koordinater i pixlar. Duken är **1600 pixlar bred** och **1200 pixlar hög**. Det övre vänstra hörnet är `0 0`; x växer åt höger, y växer nedåt.

| Kommando | Det den ritar |
|---|---|
| `linje x1 y1 x2 y2` | En rak linje |
| `cirkel cx cy r` | En cirkelkontur |
| `cirkelfylld cx cy r` | En fylld cirkel |
| `ellips cx cy rx ry` | En ellipskontur (version 2) |
| `ellipsfylld cx cy rx ry` | En fylld ellips (version 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfylld x y w h` | En fylld rektangel |
| `polygon x1 y1 x2 y2 ...` | En sluten kontur |
| `polygonfylld x1 y1 x2 y2 ...` | En fylld form |
| `prick x y` | En fast prick |
| `fläck x y` | En svag fläck |

Här är ett enkelt hus:

```crayon
-- version 1
-- translate fullpolygon polygonfylld
-- translate fullrectangle rektangelfylld
-- translate pen penna

penna brown
rektangelfylld 550 600 400 300
penna red
polygonfylld 520 600 750 420 980 600
penna black
rektangelfylld 700 760 100 140
penna lightyellow
rektangelfylld 590 670 80 80
rektangelfylld 830 670 80 80
```

## 3. Färger

Använd X11-färgnamn som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Namn med flera ord behöver citattecken. Du kan också använda hexfärger: `#f00` är rött och `#FF0000` är samma röda färg.

```crayon
-- version 1
-- translate fullcircle cirkelfylld
-- translate line linje
-- translate pen penna

penna "light goldenrod yellow"
linje 100 100 500 500
penna #2a9d8f
cirkelfylld 800 600 120
```

## 4. Variabler och matematik

En **variabel** sparar ett värde så att du kan använda det senare. Det gör bilder lättare att ändra.

```crayon
-- version 1
-- translate fullcircle cirkelfylld
-- translate pen penna

mitt_x = 800
mitt_y = 600
radie = 120
penna orange
cirkelfylld mitt_x mitt_y radie
```

Du kan räkna med `+`, `-`, `*` och `/`:

```crayon
-- version 1
-- translate line linje
-- translate pen penna

start = 300
slut_x = start + 500
penna blue
linje start 900 slut_x 900
```

## 5. Att fatta beslut

`om` kör vissa rader bara när något är sant. `annars` kör andra rader när det inte stämmer. `slut` stänger `om`.

```crayon
-- version 1
-- translate drawtext skrivtext
-- translate else annars
-- translate end slut
-- translate if om
-- translate pen penna
-- translate then då

poäng = 7
om poäng > 5 då
  penna green
  skrivtext "Bra jobbat!"
annars
  penna red
  skrivtext "Försök igen"
slut
```

## 6. Att upprepa saker

En `slinga` upprepar raderna inuti sig tills något stoppar den. `bryt` lämnar slingan. `slut` stänger slingan.

```crayon
-- version 1
-- translate break bryt
-- translate end slut
-- translate fullcircle cirkelfylld
-- translate if om
-- translate loop slinga
-- translate pen penna
-- translate then då

penna blue
x = 100
slinga
  cirkelfylld x 300 20
  x = x + 60
  om x > 1000 då
    bryt
  slut
slut
```

## 7. Animering med vänd

Crayon kan visa bilder som i en flipbok. `animering` startar flipboken. Varje gång du anropar `vänd` visar Crayon den aktuella teckningen och väntar på nästa bild. `animeringav` stoppar.

```crayon
-- version 1
-- translate break bryt
-- translate clear rensa
-- translate end slut
-- translate flip vänd
-- translate flipoff animeringav
-- translate flipon animering
-- translate fullcircle cirkelfylld
-- translate if om
-- translate loop slinga
-- translate pen penna
-- translate then då

animering 30
bild = 0
slinga
  rensa skyblue
  penna yellow
  cirkelfylld 200 + bild * 8 300 80
  bild = bild + 1
  om bild > 100 då
    bryt
  slut
  vänd
slut
animeringav
```

Talet efter `animering` är bildfrekvensen: 30 bilder per sekund.

## 8. En hel scen: hus, sol och familj

Nu sätter vi ihop allt. Det här programmet ritar ett hus, en sol och tre personer. Solen rör sig över himlen och personerna vinkar.

```crayon
-- version 1
-- translate clear rensa
-- translate else annars
-- translate end slut
-- translate flip vänd
-- translate flipon animering
-- translate fullcircle cirkelfylld
-- translate fullpolygon polygonfylld
-- translate fullrectangle rektangelfylld
-- translate if om
-- translate line linje
-- translate loop slinga
-- translate pen penna
-- translate then då

animering 30
bild = 0
solx = 250

slinga
  rensa skyblue

  -- sol och strålar
  penna yellow
  cirkelfylld solx 240 90
  linje solx - 140 240 solx - 100 240
  linje solx + 100 240 solx + 140 240
  linje solx 100 solx 140
  linje solx 340 solx 380
  linje solx - 100 140 solx - 70 170
  linje solx + 100 140 solx + 70 170
  linje solx - 100 340 solx - 70 310
  linje solx + 100 340 solx + 70 310

  -- marken
  penna green
  rektangelfylld 0 900 1600 300

  -- huset
  penna brown
  rektangelfylld 550 600 400 300
  penna red
  polygonfylld 520 600 750 420 980 600
  penna black
  rektangelfylld 700 760 100 140
  penna lightyellow
  rektangelfylld 590 670 80 80
  rektangelfylld 830 670 80 80

  -- människorna
  vink = bild % 20

  penna black
  cirkelfylld 1120 760 35
  linje 1120 795 1120 910
  linje 1120 910 1090 990
  linje 1120 910 1150 990

  cirkelfylld 1320 740 35
  linje 1320 775 1320 900
  linje 1320 900 1290 980
  linje 1320 900 1350 980

  cirkelfylld 1220 850 25
  linje 1220 875 1220 960
  linje 1220 960 1200 1010
  linje 1220 960 1240 1010

  -- vinkande armar
  om vink < 10 då
    linje 1120 830 1070 780
    linje 1120 830 1170 830
    linje 1320 810 1270 760
    linje 1320 810 1370 810
    linje 1220 900 1190 860
    linje 1220 900 1250 870
  annars
    linje 1120 830 1070 830
    linje 1120 830 1170 780
    linje 1320 810 1270 810
    linje 1320 810 1370 760
    linje 1220 900 1190 870
    linje 1220 900 1250 860
  slut

  bild = bild + 1
  solx = 250 + (bild * 6) % 1100
  vänd
slut
```

Solen rör sig eftersom `solx` ändras varje bild. Armarna ändras eftersom `vink` växlar mellan två positioner. `slinga` fortsätter att rita nya bilder och `vänd` visar dem.

## 9. Text

`skrivtext` skriver text vid markören och går vidare till nästa rad:

```crayon
-- version 1
-- translate drawtext skrivtext
-- translate pen penna

penna black
skrivtext "Hej!"
skrivtext "Crayon kan skriva också."
```

Textstilar är ord som `fet`, `kursiv`, `understruken`, `tunn`, `tung`, `kondenserad` och `expanderad`.

```crayon
-- version 1
-- translate bold fet
-- translate drawtext skrivtext
-- translate italic kursiv

skrivtext "Stor nyhet" fet
skrivtext "En tyst anteckning" kursiv
```

## 10. När något går fel

Crayon berättar vilken fil och rad felet finns på när ett program har ett fel, och vänder tillbaka till redigeraren med raden markerad.

Vanliga fel:

| Fel | Vad du gör |
|---|---|
| `penna blurple` | Använd ett riktigt X11-färgnamn eller en hexfärg |
| `linje 10 20` | `linje` behöver fyra tal |
| `cirkel` | `cirkel` behöver tre tal |
| Ett saknat `slut` | Stäng varje `slinga` och varje `om` |

Kommandot `hjälp` visar kommandolistan. I redigeraren visar `hjälp("cirkel")` detaljer om ett kommando.

## 11. Var du kan gå vidare

Prova att ändra färgerna, husets storlek eller solens hastighet. Lägg till fler personer, stjärnor eller moln. När du känner dig bekväm kan du också skriva `.lua`-skript, som har hela Lua-språket tillgängligt.

**Ha kul med ritandet!**
