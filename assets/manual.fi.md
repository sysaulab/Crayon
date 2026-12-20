# Crayon-käsikirja

**Crayon** on piirto-ohjelma niille, jotka haluavat tehdä kuvia *ja* saada ne liikkumaan. Piirrät kirjoittamalla **ohjelman**: luettelon käskyistä, joita Crayon seuraa ylhäältä alas.

Tämä käsikirja alkaa perusteista ja päättyy pieneen animoituun kohtaukseen: talo, aurinko ja perhe, joka vilkuttaa sinulle.

Paina **ESC** kääntääksesi sivun ja nähdäksesi piirustuksesi. Paina **ESC** uudelleen palataksesi editoriin.

---

## 1. Ohjelma on luettelo käskyistä

Ohjelma on kuin resepti. Jokainen rivi kertoo Crayonille, mitä tehdä. Järjestyksellä on väliä: jos piirrät auringon taivaan jälkeen, aurinko tulee päällimmäiseksi.

Kokeile tätä editorissa ja paina sitten ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`tyhjennä` täyttää sivun. `kynä` valitsee värin. `ympyrätäytetty` piirtää täytetyn ympyrän.

## 2. Muodot

Crayonissa on yksinkertaisia piirtokäskyjä. Useimmat ottavat koordinaatteja pikseleinä. Piirtoalue on **1600 pikseliä leveä** ja **1200 pikseliä korkea**. Vasen yläkulma on `0 0`; x kasvaa oikealle, y kasvaa alaspäin.

| Käsky | Mitä se piirtää |
|---|---|
| `viiva x1 y1 x2 y2` | Suora viiva |
| `ympyrä cx cy r` | Ympyrän ääriviiva |
| `ympyrätäytetty cx cy r` | Täytetty ympyrä |
| `ellipsi cx cy rx ry` | Ellipsin ääriviiva (vaatii projektin, jonka API-versio on 2) |
| `ellipsitäytetty cx cy rx ry` | Täytetty ellipsi (vaatii projektin, jonka API-versio on 2) |
| `suorakaide x y w h` | Suorakaiteen ääriviiva |
| `suorakaidetäytetty x y w h` | Täytetty suorakaide |
| `monikulmio x1 y1 x2 y2 ...` | Suljettu ääriviiva |
| `monikulmiotäytetty x1 y1 x2 y2 ...` | Täytetty muoto |
| `piste x y` | Yksi kiinteä piste |
| `tahra x y` | Yksi vaalea piste |

Tässä on yksinkertainen talo:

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

## 3. Värit

Käytä X11-värinimiä, kuten `red`, `skyblue`, `lightyellow` tai `light goldenrod yellow`. Moniosaiset nimet tarvitsevat lainausmerkit. Voit käyttää myös heksavärejä: `#f00` on punainen ja `#FF0000` on sama punainen.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Muuttujat ja matematiikka

**Muuttuja** tallentaa arvon, jotta voit käyttää sitä myöhemmin. Se tekee kuvien muuttamisesta helpompaa.

```crayon

cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

Voit laskea merkinnöillä `+`, `-`, `*` ja `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Valintojen tekeminen

`jos` suorittaa joitakin rivejä vain, kun jokin on tosi. `muuten` suorittaa muita rivejä. `loppu` sulkee `jos`-lohkon.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "Hienoa työtä!"
else
  pen red
  drawtext "Yritä uudelleen"
end
```

## 6. Asioiden toistaminen

`silmukka` toistaa sisällään olevat rivit, kunnes jokin pysäyttää sen. `katkaise` poistuu silmukasta. `loppu` sulkee silmukan.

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

## 7. Animaatio käännöllä

Crayon voi näyttää ruutuja kuin flippikirja. `animaatio` käynnistää flippikirjan. Joka kerta kun kutsut `käännä`, Crayon näyttää nykyisen piirustuksen ja odottaa seuraavaa ruutua. `animaatiopois` pysäyttää sen.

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

Luku `animaatio`-komennon jälkeen on ruutunopeus: 30 ruutua sekunnissa.

## 8. Kokonainen kohtaus: talo, aurinko ja perhe

Nyt laitetaan kaikki yhteen. Tämä ohjelma piirtää talon, auringon ja kolme ihmistä. Aurinko liikkuu taivaan poikki ja ihmiset vilkuttavat.

```crayon

flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- aurinko ja säteet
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

  -- maa
  pen green
  fullrectangle 0 900 1600 300

  -- talo
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- ihmiset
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

  -- vilkuttavat kädet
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

Aurinko liikkuu, koska `sunx` muuttuu joka ruudulla. Kädet muuttuvat, koska `wave` vaihtelee kahden asennon välillä. `silmukka` jatkaa uusien ruutujen piirtämistä ja `käännä` näyttää ne.

## 9. Teksti

`kirjoitateksti` kirjoittaa tekstiä kohdistimen kohdalle ja siirtyy seuraavalle riville:

```crayon

pen black
drawtext "Hei!"
drawtext "Crayon osaa myös kirjoittaa."
```

Tekstityylit ovat sanoja, kuten `lihavoitu`, `kursiivi`, `alleviivattu`, `ohut`, `raskas`, `kapea` ja `leveä`.

```crayon

drawtext "Iso uutinen" bold
drawtext "Hiljainen huomautus" italic
```

Projektit voivat näyttää myös kuvia. `drawimage "assets/picture.png" 100 100 320 240` leimaa paikallisen kuvan piirustukseen liitukynänvetojen järjestyksessä. Kuva istuu paperilla kuten piirustus, ja puuttuva tai rikkinäinen tiedosto näyttää mustan ruudun, jossa on punainen X, sen sijaan että ohjelma pysähtyisi. Kuvat toimivat projekteissa, joiden API-versio on 2; irralliset skriptit pysyvät versiossa 1.

## 10. Kun jokin menee pieleen

Crayon kertoo tiedoston ja rivin, kun ohjelmassa on virhe, ja kääntyy takaisin editoriin korostaen rivin.

Yleisiä virheitä:

| Virhe | Mitä tehdä |
|---|---|
| `kynä blurple` | Käytä oikeaa X11-värinimeä tai heksaväriä |
| `viiva 10 20` | `viiva` tarvitsee neljä lukua |
| `ympyrä` | `ympyrä` tarvitsee kolme lukua |
| Puuttuva `loppu` | Sulje jokainen `silmukka` ja `jos` |

Komento `ohje` näyttää komentoluettelon. Editorissa `ohje("viiva")` näyttää yhden komennon tiedot.

## 11. Minne seuraavaksi

Kokeile muuttaa värejä, talon kokoa tai auringon nopeutta. Lisää ihmisiä, tähtiä tai pilviä. Kun tunnet olosi varmaksi, voit kirjoittaa myös `.lua`-skriptejä, joissa koko Lua-kieli on käytettävissä.

Useimmat skriptit ovat **irrallisia skriptejä**: yksi `.crayon`- tai `.lua`-tiedosto, joka toimii itsestään. Irralliset skriptit käyttävät aina API-versiota 1 ja englanninkielisiä komentojen ja avainsanojen nimiä. **Projekti** on `.crapp`-tiedosto, joka kokoaa skriptejä, kuvia ja manifestin. Manifestin `api_version`-kenttä valitsee projektin API-version, 1 tai 2, ja voi antaa komennoille ja avainsanoille käännettyjä nimiä taulun `[localization.language]` kautta. **Tiedot**-välilehti näyttää API-version ja kielen; uudet projektit, jotka luodaan sovelluksen ollessa toisella kielellä, sisältävät vastaavan käännetyn sanaston.


**Hauskaa piirtämistä!**
