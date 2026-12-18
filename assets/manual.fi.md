# Crayon-käsikirja

**Crayon** on piirto-ohjelma niille, jotka haluavat tehdä kuvia *ja* saada ne liikkumaan. Piirrät kirjoittamalla **ohjelman**: luettelon käskyistä, joita Crayon seuraa ylhäältä alas.

Tämä käsikirja alkaa perusteista ja päättyy pieneen animoituun kohtaukseen: talo, aurinko ja perhe, joka vilkuttaa sinulle.

Paina **ESC** kääntääksesi sivun ja nähdäksesi piirustuksesi. Paina **ESC** uudelleen palataksesi editoriin.

---

## 1. Ohjelma on luettelo käskyistä

Ohjelma on kuin resepti. Jokainen rivi kertoo Crayonille, mitä tehdä. Järjestyksellä on väliä: jos piirrät auringon taivaan jälkeen, aurinko tulee päällimmäiseksi.

Kokeile tätä editorissa ja paina sitten ESC:

```crayon
-- version 1
-- translate clear tyhjennä
-- translate fullcircle ympyrätäytetty
-- translate pen kynä

tyhjennä skyblue
kynä yellow
ympyrätäytetty 800 300 100
```

`tyhjennä` täyttää sivun. `kynä` valitsee värin. `ympyrätäytetty` piirtää täytetyn ympyrän.

## 2. Muodot

Crayonissa on yksinkertaisia piirtokäskyjä. Useimmat ottavat koordinaatteja pikseleinä. Piirtoalue on **1600 pikseliä leveä** ja **1200 pikseliä korkea**. Vasen yläkulma on `0 0`; x kasvaa oikealle, y kasvaa alaspäin.

| Käsky | Mitä se piirtää |
|---|---|
| `viiva x1 y1 x2 y2` | Suora viiva |
| `ympyrä cx cy r` | Ympyrän ääriviiva |
| `ympyrätäytetty cx cy r` | Täytetty ympyrä |
| `ellipsi cx cy rx ry` | Ellipsin ääriviiva (versio 2) |
| `ellipsitäytetty cx cy rx ry` | Täytetty ellipsi (versio 2) |
| `suorakaide x y w h` | Suorakaiteen ääriviiva |
| `suorakaidetäytetty x y w h` | Täytetty suorakaide |
| `monikulmio x1 y1 x2 y2 ...` | Suljettu ääriviiva |
| `monikulmiotäytetty x1 y1 x2 y2 ...` | Täytetty muoto |
| `piste x y` | Yksi kiinteä piste |
| `tahra x y` | Yksi vaalea piste |

Tässä on yksinkertainen talo:

```crayon
-- version 1
-- translate fullpolygon monikulmiotäytetty
-- translate fullrectangle suorakaidetäytetty
-- translate pen kynä

kynä brown
suorakaidetäytetty 550 600 400 300
kynä red
monikulmiotäytetty 520 600 750 420 980 600
kynä black
suorakaidetäytetty 700 760 100 140
kynä lightyellow
suorakaidetäytetty 590 670 80 80
suorakaidetäytetty 830 670 80 80
```

## 3. Värit

Käytä X11-värinimiä, kuten `red`, `skyblue`, `lightyellow` tai `light goldenrod yellow`. Moniosaiset nimet tarvitsevat lainausmerkit. Voit käyttää myös heksavärejä: `#f00` on punainen ja `#FF0000` on sama punainen.

```crayon
-- version 1
-- translate fullcircle ympyrätäytetty
-- translate line viiva
-- translate pen kynä

kynä "light goldenrod yellow"
viiva 100 100 500 500
kynä #2a9d8f
ympyrätäytetty 800 600 120
```

## 4. Muuttujat ja matematiikka

**Muuttuja** tallentaa arvon, jotta voit käyttää sitä myöhemmin. Se tekee kuvien muuttamisesta helpompaa.

```crayon
-- version 1
-- translate fullcircle ympyrätäytetty
-- translate pen kynä

cx = 800
cy = 600
r = 120
kynä orange
ympyrätäytetty cx cy r
```

Voit laskea merkinnöillä `+`, `-`, `*` ja `/`:

```crayon
-- version 1
-- translate line viiva
-- translate pen kynä

left = 300
right = left + 500
kynä blue
viiva left 900 right 900
```

## 5. Valintojen tekeminen

`jos` suorittaa joitakin rivejä vain, kun jokin on tosi. `muuten` suorittaa muita rivejä. `loppu` sulkee `jos`-lohkon.

```crayon
-- version 1
-- translate drawtext kirjoitateksti
-- translate else muuten
-- translate end loppu
-- translate if jos
-- translate pen kynä
-- translate then niin

score = 7
jos score > 5 niin
  kynä green
  kirjoitateksti "Hienoa työtä!"
muuten
  kynä red
  kirjoitateksti "Yritä uudelleen"
loppu
```

## 6. Asioiden toistaminen

`silmukka` toistaa sisällään olevat rivit, kunnes jokin pysäyttää sen. `katkaise` poistuu silmukasta. `loppu` sulkee silmukan.

```crayon
-- version 1
-- translate break katkaise
-- translate end loppu
-- translate fullcircle ympyrätäytetty
-- translate if jos
-- translate loop silmukka
-- translate pen kynä
-- translate then niin

kynä blue
x = 100
silmukka
  ympyrätäytetty x 300 20
  x = x + 60
  jos x > 1000 niin
    katkaise
  loppu
loppu
```

## 7. Animaatio käännöllä

Crayon voi näyttää ruutuja kuin flippikirja. `animaatio` käynnistää flippikirjan. Joka kerta kun kutsut `käännä`, Crayon näyttää nykyisen piirustuksen ja odottaa seuraavaa ruutua. `animaatiopois` pysäyttää sen.

```crayon
-- version 1
-- translate break katkaise
-- translate clear tyhjennä
-- translate end loppu
-- translate flip käännä
-- translate flipoff animaatiopois
-- translate flipon animaatio
-- translate fullcircle ympyrätäytetty
-- translate if jos
-- translate loop silmukka
-- translate pen kynä
-- translate then niin

animaatio 30
frame = 0
silmukka
  tyhjennä skyblue
  kynä yellow
  ympyrätäytetty 200 + frame * 8 300 80
  frame = frame + 1
  jos frame > 100 niin
    katkaise
  loppu
  käännä
loppu
animaatiopois
```

Luku `animaatio`-komennon jälkeen on ruutunopeus: 30 ruutua sekunnissa.

## 8. Kokonainen kohtaus: talo, aurinko ja perhe

Nyt laitetaan kaikki yhteen. Tämä ohjelma piirtää talon, auringon ja kolme ihmistä. Aurinko liikkuu taivaan poikki ja ihmiset vilkuttavat.

```crayon
-- version 1
-- translate clear tyhjennä
-- translate else muuten
-- translate end loppu
-- translate flip käännä
-- translate flipon animaatio
-- translate fullcircle ympyrätäytetty
-- translate fullpolygon monikulmiotäytetty
-- translate fullrectangle suorakaidetäytetty
-- translate if jos
-- translate line viiva
-- translate loop silmukka
-- translate pen kynä
-- translate then niin

animaatio 30
frame = 0
sunx = 250

silmukka
  tyhjennä skyblue

  -- aurinko ja säteet
  kynä yellow
  ympyrätäytetty sunx 240 90
  viiva sunx - 140 240 sunx - 100 240
  viiva sunx + 100 240 sunx + 140 240
  viiva sunx 100 sunx 140
  viiva sunx 340 sunx 380
  viiva sunx - 100 140 sunx - 70 170
  viiva sunx + 100 140 sunx + 70 170
  viiva sunx - 100 340 sunx - 70 310
  viiva sunx + 100 340 sunx + 70 310

  -- maa
  kynä green
  suorakaidetäytetty 0 900 1600 300

  -- talo
  kynä brown
  suorakaidetäytetty 550 600 400 300
  kynä red
  monikulmiotäytetty 520 600 750 420 980 600
  kynä black
  suorakaidetäytetty 700 760 100 140
  kynä lightyellow
  suorakaidetäytetty 590 670 80 80
  suorakaidetäytetty 830 670 80 80

  -- ihmiset
  wave = frame % 20

  kynä black
  ympyrätäytetty 1120 760 35
  viiva 1120 795 1120 910
  viiva 1120 910 1090 990
  viiva 1120 910 1150 990

  ympyrätäytetty 1320 740 35
  viiva 1320 775 1320 900
  viiva 1320 900 1290 980
  viiva 1320 900 1350 980

  ympyrätäytetty 1220 850 25
  viiva 1220 875 1220 960
  viiva 1220 960 1200 1010
  viiva 1220 960 1240 1010

  -- vilkuttavat kädet
  jos wave < 10 niin
    viiva 1120 830 1070 780
    viiva 1120 830 1170 830
    viiva 1320 810 1270 760
    viiva 1320 810 1370 810
    viiva 1220 900 1190 860
    viiva 1220 900 1250 870
  muuten
    viiva 1120 830 1070 830
    viiva 1120 830 1170 780
    viiva 1320 810 1270 810
    viiva 1320 810 1370 760
    viiva 1220 900 1190 870
    viiva 1220 900 1250 860
  loppu

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  käännä
loppu
```

Aurinko liikkuu, koska `sunx` muuttuu joka ruudulla. Kädet muuttuvat, koska `wave` vaihtelee kahden asennon välillä. `silmukka` jatkaa uusien ruutujen piirtämistä ja `käännä` näyttää ne.

## 9. Teksti

`kirjoitateksti` kirjoittaa tekstiä kohdistimen kohdalle ja siirtyy seuraavalle riville:

```crayon
-- version 1
-- translate drawtext kirjoitateksti
-- translate pen kynä

kynä black
kirjoitateksti "Hei!"
kirjoitateksti "Crayon osaa myös kirjoittaa."
```

Tekstityylit ovat sanoja, kuten `lihavoitu`, `kursiivi`, `alleviivattu`, `ohut`, `raskas`, `kapea` ja `leveä`.

```crayon
-- version 1
-- translate bold lihavoitu
-- translate drawtext kirjoitateksti
-- translate italic kursiivi

kirjoitateksti "Iso uutinen" lihavoitu
kirjoitateksti "Hiljainen huomautus" kursiivi
```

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

**Hauskaa piirtämistä!**
