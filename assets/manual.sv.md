# Crayon-handboken

**Crayon** är ett ritprogram för alla som vill göra bilder *och* få dem att röra på sig. Du ritar genom att skriva ett **program**: en lista med instruktioner som Crayon följer uppifrån och ned.

Den här handboken börjar med det grundläggande och slutar med en liten animerad scen: ett hus, solen och en familj som vinkar till dig.

Tryck på **ESC** för att vända sidan och se din teckning. Tryck på **ESC** igen för att gå tillbaka till redigeraren.

---

## 1. Ett program är en lista med instruktioner

Ett program är som ett recept. Varje rad säger åt Crayon att göra en sak. Ordningen spelar roll: om du ritar solen efter himlen visas solen ovanpå.

Prova det här i redigeraren och tryck sedan på ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`rensa` fyller sidan. `penna` väljer en färg. `cirkelfylld` ritar en fylld cirkel.

## 2. Former

Crayon har enkla ritkommandon. De flesta tar koordinater i pixlar. Duken är **1600 pixlar bred** och **1200 pixlar hög**. Det övre vänstra hörnet är `0 0`; x växer åt höger, y växer nedåt.

| Kommando | Det den ritar |
|---|---|
| `linje x1 y1 x2 y2` | En rak linje |
| `cirkel cx cy r` | En cirkelkontur |
| `cirkelfylld cx cy r` | En fylld cirkel |
| `ellips cx cy rx ry` | En ellipskontur (kräver ett projekt med API-version 2) |
| `ellipsfylld cx cy rx ry` | En fylld ellips (kräver ett projekt med API-version 2) |
| `rektangel x y w h` | En rektangelkontur |
| `rektangelfylld x y w h` | En fylld rektangel |
| `polygon x1 y1 x2 y2 ...` | En sluten kontur |
| `polygonfylld x1 y1 x2 y2 ...` | En fylld form |
| `prick x y` | En fast prick |
| `fläck x y` | En svag fläck |

Här är ett enkelt hus:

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

## 3. Färger

Använd X11-färgnamn som `red`, `skyblue`, `lightyellow` eller `light goldenrod yellow`. Namn med flera ord behöver citattecken. Du kan också använda hexfärger: `#f00` är rött och `#FF0000` är samma röda färg.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variabler och matematik

En **variabel** sparar ett värde så att du kan använda det senare. Det gör bilder lättare att ändra.

```crayon

mitt_x = 800
mitt_y = 600
radie = 120
pen orange
fullcircle mitt_x mitt_y radie
```

Du kan räkna med `+`, `-`, `*` och `/`:

```crayon

start = 300
slut_x = start + 500
pen blue
line start 900 slut_x 900
```

## 5. Att fatta beslut

`om` kör vissa rader bara när något är sant. `annars` kör andra rader när det inte stämmer. `slut` stänger `om`.

```crayon

poäng = 7
if poäng > 5 then
  pen green
  drawtext "Bra jobbat!"
else
  pen red
  drawtext "Försök igen"
end
```

## 6. Att upprepa saker

En `slinga` upprepar raderna inuti sig tills något stoppar den. `bryt` lämnar slingan. `slut` stänger slingan.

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

## 7. Animering med vänd

Crayon kan visa bilder som i en flipbok. `animering` startar flipboken. Varje gång du anropar `vänd` visar Crayon den aktuella teckningen och väntar på nästa bild. `animeringav` stoppar.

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

Talet efter `animering` är bildfrekvensen: 30 bilder per sekund.

## 8. En hel scen: hus, sol och familj

Nu sätter vi ihop allt. Det här programmet ritar ett hus, en sol och tre personer. Solen rör sig över himlen och personerna vinkar.

```crayon

flipon 30
bild = 0
solx = 250

loop
  clear skyblue

  -- sol och strålar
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

  -- marken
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

  -- människorna
  vink = bild % 20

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

  -- vinkande armar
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

  bild = bild + 1
  solx = 250 + (bild * 6) % 1100
  flip
end
```

Solen rör sig eftersom `solx` ändras varje bild. Armarna ändras eftersom `vink` växlar mellan två positioner. `slinga` fortsätter att rita nya bilder och `vänd` visar dem.

## 9. Text

`skrivtext` skriver text vid markören och går vidare till nästa rad:

```crayon

pen black
drawtext "Hej!"
drawtext "Crayon kan skriva också."
```

Textstilar är ord som `fet`, `kursiv`, `understruken`, `tunn`, `tung`, `kondenserad` och `expanderad`.

```crayon

drawtext "Stor nyhet" bold
drawtext "En tyst anteckning" italic
```

Projekt kan också visa bilder. `drawimage "assets/picture.png" 100 100 320 240` stämplar en lokal bild i teckningen, i samma ordning som kritstrecken. Bilden ligger på papperet som teckningen, och en saknad eller trasig fil visar en svart ruta med ett rött X i stället för att stoppa programmet. Bilder fungerar i projekt med API-version 2; lösa skript stannar på version 1.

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

De flesta skript är **lösa skript**: en `.crayon`- eller `.lua`-fil som körs för sig själv. Lösa skript använder alltid API-version 1 och engelska namn på kommandon och nyckelord. Ett **projekt** är en `.crapp`-fil som samlar skript, bilder och ett manifest. Manifestets `api_version`-fält väljer projektets API-version, 1 eller 2, och kan ge kommandon och nyckelord översatta namn genom `[localization.language]`. Fliken **Detaljer** visar API-versionen och språket; nya projekt som skapas medan appen är på ett annat språk innehåller motsvarande översatta ordförråd.


**Ha kul med ritandet!**
