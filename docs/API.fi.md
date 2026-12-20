# Crayon-API-viite

Crayonin suorittamille skripteille tarjolla olevat Lua-globaalit. Skriptit voivat olla `.lua`-tiedostoja tai `.crayon`-tiedostoja (katso `CRAYONLANG.md`). macOS:ssä tämä viite on myös kohdassa **Ohje > Lua-API-viite**.

## Editori ja sivunkääntö

Jokainen asiakirja elää omassa ikkunassaan, ja jokainen ikkuna on yksi paperiarkki. Etupuoli on piirustus; takapuoli on kyseisen ikkunan skriptin editori. ESC kääntää sivun pystykeskikohtansa ympäri pienellä perspektiivillä. Kun poistut editorista painamalla ESC, puskuri suoritetaan puhtaalla sivulla, joten näet tuloksen etupuolella.

- Komentoriviltä annettu skripti suoritetaan heti ja alkaa piirustuspuoli ylöspäin. Editori säilyttää sen lähdekoodin.
- Ilman skriptiä Crayon avaa yhden ikkunan editorin takapuolelle pienen aloitusohjelman kanssa.
- Uusi Crayon, Uusi Lua, Avaa… ja Finderin/`open`-komennon asiakirjat avaavat kukin uuden ikkunan; jos tiedosto on jo auki, sen ikkuna saa kohdistuksen.
- Vain kohdistettu ikkuna suorittaa Luaa, animoi, toistaa ääntä ja vilkuttaa kohdistinta. Kohdistamattomat ikkunat pysähtyvät viimeiseen ruutuunsa ja niiden ääni pysähtyy; ne jatkavat, kun ne saavat kohdistuksen. Skriptin luomat valikot seuraavat kohdistettua ikkunaa. Asetus **Jatka käyntiä ilman kohdistusta** antaa sen sijaan kaikkien ikkunoiden käydä, kun Crayon on aktiivinen sovellus (syöte ja valikot pysyvät kohdistettuina).
- **Crayon > Asetukset…** (Cmd+,) avaa natiivin automaattisesti tallentavan paneelin: paperin tekstuuri, ohjain, äänilähtö, editorin tekstin koko, taustalla olevien ikkunoiden toiminta sekä musiikin ja äänitehosteiden kokonaisvoimakkuus. Muutokset tulevat heti voimaan kaikissa avoimissa ikkunoissa ja tallentuvat tiedostoon `~/Library/Application Support/Crayon/preferences.toml`. Oletuspaperin nimi on Asetuksissa **Paperi**, mutta se tallennetaan arvolla `subtle`; `--paper` ohittaa tallennetun valinnan yhden käynnistyksen ajaksi.
- Jokaisella ikkunalla on oma editorinsa (rivinumerot, syntaksin värit, valinta, kumoa/tee uudelleen, kohdistin) ja omat asetuksensa. Editori käsittelee yhtä tiedostoa kerrallaan; välilehtiä ei ole.
- Tallenna/Tallenna nimellä kohdistuu kohdistettuun ikkunaan. Sulje ikkuna tarjoaa kyseisen ikkunan muutosten tallentamista ja sulkee sen sitten. macOS:ssä sovellus jatkaa ilman ikkunoita (Dock/Uusi/Avaa avaa yhden uudelleen); muilla alustoilla sovellus sulkeutuu viimeisen ikkunan mukana. Lopeta kysyy jokaisesta muutetusta ikkunasta ja keskeyttää, jos valitaan Peruuta.
- Kun suoritus epäonnistuu, kyseinen ikkuna kääntyy takaisin editoriinsa ja virheellinen lähderivi sävytetään; selitys näkyy täysikokoisessa paneelissa suoraan rivin alla. Virheet, joilla ei ole lähderiviä, näkyvät alareunaan kiinnitetyssä paneelissa. Kääntövirheet pitävät sinut editorissa sen sijaan, että sivu kääntyisi tyhjään piirustukseen.
- ESC on varattu sivunkäännölle, eikä sitä välitetä skriptien `key("escape")`-kutsulle.

`print` ja kelvollinen `help`-tuloste eivät näy ikkunaeditorissa; ne tulostetaan terminaaliin vain komentorivikäynnistyksissä. Virheet, joilla on lähderivi, näkyvät kyseisen rivin alla, ja kaikki muut virheet näkyvät alapaneelissa. `help` kirjoittaa `.crayon`-kielen tasaisen viitteen; vain Luassa olevat taulukkoaiheet, kuten `menu`, `music`, `text.*` ja `window`, raportoidaan virheinä.

Editorin **Lisää**-valikko tarjoaa värinvalitsimen ja haettavan X11-väripaletin (molemmat vain macOS:ssä) sekä kielirakenteita ja piirto-/teksti-API:n katkelmia. Katkelmat noudattavat asiakirjan kieltä ja skriptin kieliasetusta, korvaavat valinnan ja kumoutuvat yhdellä askeleella.

## Käsikirja

macOS:ssä **Ohje > Crayon-käsikirja** avaa vieritettävän Markdown-oppaan omaan ikkunaansa. Se esittelee ohjelmoinnin, selittää `.crayon`-kielen taulukoiden ja esimerkkien avulla ja rakentaa animoidun talo- ja perhekohtauksen. Käsikirjaikkunan voi sulkea Cmd+W:llä; asiakirjaikkunat pysyvät auki.

## API-versiointi ja lokalisointi


Versio 1 käyttää nykyisiä nimiä (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) ja nimettyjä ohjaimen etupainikkeita (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); vanhat alaviivalliset kirjoitusasut ja yhden kirjaimen painikkeiden nimet eivät ole aliaksia. Dokumentoidut `plot`/`rect`/`fullrect`-aliakset ovat edelleen osa v1:tä. Versio 2 lisää `language()`- ja `cursor()`-kutsut, `ellipse`/`fullellipse`-komennot (vain englanninkielisin aliaksin `oval`/`fulloval`), `playnote`-komennon `attack`/`release`-verhokäyräargumentit ja kuva-API:n; versiossa 1 nämä nimet eivät ole varattuja, ja niitä voi käyttää tavallisina tunnisteina.

Isännöity projekti voi ilmoittaa yhden sanaston `manifest.toml`-tiedoston taulukossa `[localization.language]`: kanoninen sana -> lokalisoitu sana. Nämä aliakset koskevat kaikkia projektin skriptejä, on varattu muuttujien nimistä ja korvaa kyseisen käsitteen englanninkielisen kanonisen sanan. Manifestin `locale`-kenttä on vain metatietoa. Sisäänrakennetut kielitiedostot ovat sovelluksen käyttöliittymän käännöksiä ja lähde, josta editori ehdottaa sanastoa. Värit, nuottien nimet ja kohdistimien nimet pysyvät kanonisena englantiina. Tasainen `.crayon`-ohje ja API-virheet noudattavat projektin sanastoa.

Projektin `.lua`-skriptit käyttävät manifestin API-versiota mutta pysyvät koodisanojen osalta vain englanniksi. Ne säilyttävät todelliset globaalit käärittynä versiotietoiseen proxyyn, joka ilmoittaa poistetut API-nimet ja pidättää versiosta riippuvat kutsut (kuten `language()` tai `image` ennen versiota 2).

Sisäänrakennetut käyttöliittymäkielet ovat `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` ja `ko`. Lokalisoidut `.crayon`-skriptit tuottavat edelleen kanonista Luaa, joten API-taulukot ja Luan toiminta eivät muutu.

`.crayon`-muuttujien nimet voivat käyttää muita kuin ASCII-merkkejä (esimerkiksi kyrillinen `счёт`). Kääntäjä korvaa ne vakaina sisäisinä `_cz_…`-niminä ja palauttaa alkuperäisen kirjoitusasun virheilmoituksiin; ASCII-nimet ja `.lua`-skriptit pysyvät ennallaan.

Sovelluksen käyttöliittymän kieli seuraa macOS:n järjestelmäkieltä, ja sen voi valita Asetuksista (**Kieli**) tai ohittaa käynnistyksessä valitsimella `--locale fr`. Uudet projektit käyttävät sovelluksen kieltä lokalisoidun aloitusohjelman ja vastaavien manifestialiasten luomiseen. Kielitiedostot ovat sisäänrakennettuja, ja niitä voi laajentaa tai ohittaa kansiossa `~/Library/Application Support/Crayon/locales/*.toml`; katso [LOCALIZATION.md](LOCALIZATION.md).

## Virheet

API-virheet raportoidaan skriptin rivin, funktion, argumentin ja odotetun asian kanssa:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Asetukset ovat tiukkoja: totuusarvot vaativat `true` tai `false`, luvut vaativat luvun, ja tuntemattomat asetusnimet tai -arvot raportoidaan sen sijaan, että ne jätettäisiin hiljaisesti huomiotta.

## Piirtäminen

Piirtokoordinaattien ja säteiden täytyy olla äärellisiä ja välillä ±1e9. Janat ja täytetyt muodot leikataan piirtoalueeseen, joten hyvin suuret arvot eivät voi estää sovellusta; ne piirtävät yksinkertaisesti näkyvän osansa.

- `line(x1, y1, x2, y2[, color])` — suora viiva nykyisellä kynällä.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — kaari. 0° on oikealla, 90° alaspäin.
- `circle(cx, cy, r[, color])` — ympyrän ääriviiva.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — ellipsin ääriviiva, jossa vaakasäde `rx` ja pystysäde `ry`. `oval` on englanninkielinen alias (API-versio 2).
- `rectangle(x, y, w, h[, color])` — suorakaiteen ääriviiva.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — suljettu monikulmion ääriviiva pisteiden kautta; peräkkäiset pisteet yhdistetään ja viimeinen yhdistetään takaisin ensimmäiseen. Tarvitaan vähintään 3 `(x, y)`-paria ja parillinen määrä argumentteja.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — täytetty monikulmio even-odd-säännöllä. Täyttää kiinteät alueet (kuten `fullrectangle`) eikä vaaleaa kynänjälkeä, joten suuret muodot pysyvät peittävinä ja edullisina. Tarvitaan vähintään 3 `(x, y)`-paria. `color` on valinnainen ja hyväksyy minkä tahansa värinimen tai heksa-arvon; se käyttää oletuksena aktiivisen kynän väriä.
- `fullrectangle(x, y, w, h[, color])` — kiinteä suorakaide.
- `fullcircle(cx, cy, r[, color])` — täytetty ympyrä. `color` on valinnainen ja hyväksyy minkä tahansa värinimen tai heksa-arvon.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — täytetty ellipsi, jossa vaakasäde `rx` ja pystysäde `ry`. `fulloval` on englanninkielinen alias (API-versio 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — täytetty sektori. `color` on valinnainen ja hyväksyy minkä tahansa värinimen tai heksa-arvon.
- `dot(x, y, color?)` — yksi kiinteä piste tavallisella väriliidun peittävyydellä (85 %) nykyistä kynän leveyttä käyttäen. `color` on valinnainen.
- `plot(x, y, color?)` — `dot`-komennon alias (säilytetty yhteensopivuuden vuoksi).
- `blot(x, y[, color])` — yksi vaalea kynänjälki nykyisellä kynällä. Toista se rakentaaksesi omia teksturoituja vetoja; `line`, `circle` ja `arc` rakentuvat näiden sarjoista. (Tämä oli `plot`-komennon vanha toiminta.)
- `floodfill(x, y[, color])` — täytä yhtenäinen alue.
- `clear([color])` — tyhjennä nykyinen sivu ja täytä se halutessasi värillä.

## Kuvat (API-versio 2, vain isännöidyt projektit)

Kuvat ovat paikallisia tiedostoja `.crapp`-projektin sisällä. Ne yhdistetään väriliitutauluun piirtokutsun hetkellä, joten ne lomittuvat viivojen, täyttöjen ja tekstin kanssa lähdekoodin järjestyksessä; paperitekstuuri kerrotaan sen jälkeen koko sivun yli. Tuetut muodot ovat PNG, JPEG, GIF (ensimmäinen kuva), BMP ja WebP. Polut ratkaistaan suhteessa aloitustiedoston kansioon ja sitten projektin juureen, ja niiden on pysyttävä projektin suoritusvälimuistissa. Puuttuva, vioittunut, tukematon tai liian suuri kuva piirtää läpinäkymättömän mustan laatikon, jossa on punainen X, ja ilmoittaa yhden virheen pysäyttämättä skriptiä. Purkaminen tapahtuu taustalla: vielä valmiin kuvan piirtäminen on läpinäkyvää, ja kuva ilmestyy seuraavan kerran, kun skripti piirtää sen. Oletusleima on hieman läpikuultava ja sen alfareuna vuotaa yhden pikselin, joten alla oleva väriliitutyö pysyy hämärästi näkyvissä; `stamp` korvaa sen.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — tasainen `.crayon`- ja Lua-globaali. `w` tai `h` voi olla `nil`: yksi `nil` säilyttää kuvasuhteen, molemmat `nil` käyttävät luonnollista kokoa.
- `image.load(path)` — palauttaa kokonaislukukahvan, joka on deduplikoitu ratkaistun polun mukaan. Ei koskaan blokkaa; virheellisestä polusta tulee `"error"`-merkintä.
- `image.status(id_or_path)` — palauttaa `"loading"`, `"ready"` tai `"error"`.
- `image.size(id)` — luonnollinen leveys ja korkeus tai `nil, nil`, kunnes kuva on valmis.
- `image.draw(id, x, y, opts?)` — asetukset: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (astetta, myötäpäivään), `ox`/`oy` (normalisoitu kääntöpiste, oletus 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (kertoo RGB:n) ja `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — selkeä kohdesuorakaide.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — lähteen alisuorakaide; kohde käyttää oletuksena lähteen kokoa.
- `image.unload(id)` ja `image.clear_cache()` — vapauttavat puretut tiedot. Nykyiselle sivulle jo leimatut pikselit säilyvät, kunnes sivu tyhjennetään tai skripti piirtää uudelleen.
- Kuva-API ei ole käytettävissä irrallisille skripteille eikä API-version 1 projekteille.

## Kynä

- `pen(color)` tai `pen(color, radius)` — aseta väri (ja valinnainen leveys 1..24).
- `thickness(n)` — aseta kynän säde.
- Värit: kaikkialla, missä väri hyväksytään — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — käytä mitä tahansa X11-värinimeä, esim. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, tai heksakirjoitusta `#f00` / `#FF0000` (3 tai 6 numeroa, kirjainkoosta riippumatta). Haku ei erota kirjainkokoja ja jättää huomiotta välilyönnit, yhdysmerkit ja alaviivat. Täydellinen taulukko on tiedostossa `assets/x11-colors.txt` (ainoa totuuden lähde); aseta `CRAYON_COLORS=/path/to/file` käyttääksesi vaihtoehtoista taulukkoa, jonka muoto on sama `R G B name`. `.crayon`-tiedostoissa lainaa moniosaiset nimet: `pen "light goldenrod yellow"`. Tuntemattomat nimet ja virheellinen heksa nostavat Lua-virheen skriptin sijainnin ja lyhyen vihjeen kanssa.

## Teksti

Teksti käyttää sisäänrakennettua **Noto Sans Mono** -muuttujafonttia. Koordinaatit ovat rivilaatikon vasen yläkulma (kuten `rectangle`), ja päätteen kohdistin alkaa kohdasta `(16, 16)`. Yksi tekstikutsu hyväksyy enintään 10 000 merkkiä; pidemmät merkkijonot nostavat virheen sen sijaan, että ne estäisivät tapahtumasilmukan.

- `drawtext(text, attributes?, color?)` — päätetyylinen tulostus: piirtää kohdistimeen ja siirtyy seuraavalle riville (kuten `println`). Oletuksena käytetään aktiivisen kynän väriä. Kahdella argumentilla taulukko tai tunnistettu tyyliavainsana tulkitaan attribuuteiksi; kaikki muu tulkitaan väriksi.
- `text.print(text, opts?)` — piirrä kohdistimeen ja siirry vaakasuunnassa. Sisäiset rivinvaihdot siirtyvät seuraavalle riville.
- `text.println(text?, opts?)` — tulosta (oletus `""`) ja siirry sitten seuraavalle riville nykyisellä vasemmalla marginaalilla.
- `text.draw(text, x, y, opts?)` — piirrä annettuihin koordinaatteihin siirtämättä kohdistinta. Rivinvaihdot siirtyvät alaspäin.
- `text.at(x, y)` — siirrä kohdistin ja aseta vasen marginaali seuraaville riveille.
- `text.newline(n?)` — siirry `n` riviä alas (oletus `1`) ja takaisin marginaaliin.
- `text.pos()` — palauttaa kohdistimen `x, y`.
- `text.attributes(opts)` — yhdistä pysyvät oletusarvot, mukaan lukien `color`.
- `text.reset()` — palauta oletusattribuutit/-väri ja nollaa kohdistin.
- `text.measure(text, opts?)` — palauttaa `width, height` pikseleinä.

Asetustaulukko:

```lua
{
  size = 18,             -- 6..256 pixels
  weight = 400,          -- variable 'wght' axis, 100..900
  width = 100,           -- variable 'wdth' axis, 62.5..100
  italic = false,        -- synthetic oblique
  underline = false,
  line_height = 1.25,    -- 0.5..4.0
  letter_spacing = 0,    -- -10..50 pixels
  color = "red",         -- optional persistent/explicit override
}
```

Tyyliavainsanat merkkijonoina: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (paino 900), `condensed`, `expanded`, `underline`. Useita voi yhdistää yhteen merkkijonoon, esim. `"bold italic"`. Koska `black` on tyyliavainsana, kirjoita `#000000`, kun tarkoitat väriä muuten monitulkintaisessa kaksiparametrisessa `kirjoitateksti`-kutsussa. Mustan painon lokalisoidut aliakset (suomi `musta`, ranska `noir`, espanja `negra`, italia `nerissimo`, saksa `schwarz`, venäjä `чёрный`) noudattavat samaa sääntöä.

Värin prioriteetti: asetustaulukon `color`, sitten nimenomainen sijaintiväri, sitten pysyvä `text.attributes{ color = ... }` ja lopuksi aktiivisen kynän väri.

`clear()` nollaa kohdistimen marginaaliin mutta säilyttää tekstin attribuutit; `canvas.reset()` ja `text.reset()` palauttavat oletusarvot.

## Sivut (flippikirja)

- `flipon(fps)` — ota kaksipuskuroitu flippikirjatila käyttöön.
- `flip()` — vaihda puskurit ja odota seuraavaa ruutua.
- `flipoff()` — poista flippikirjatila käytöstä.

## Aika ja ajastimet (API-versio 2)

- `time()` — aktiivisen ajon sekunnit tämän ajon alusta. Kello pysähtyy, kun ikkuna on tauolla tai ilman kohdistusta (ellei taustaIkkunoita ole käytössä), joten se ei koskaan hypi tauon jälkeen.
- `wait(seconds)` — keskeyttää käynnissä olevan skriptin annetuksi aktiiviseksi ajaksi. `wait(0)` jatkaa seuraavalla kierroksella. Vain käynnissä oleva skripti voi odottaa; valikon ja ajastimen takaisinkutsut eivät.
- `timers.after(delay, fn)` — suorittaa `fn`:n kerran `delay` aktiivisen sekunnin jälkeen. Palauttaa ajastimen tunnisteen.
- `timers.every(interval, fn[, options])` — suorittaa `fn`:n joka `interval` aktiivisen sekunnin välein. Palauttaa tunnisteen. `options.immediate` laukeaa heti; `options.count` pysähtyy annetun suoritusmäärän jälkeen.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — ohjaavat ajastinta; kukin palauttaa `true`, jos tunniste oli vielä elossa.
- `timers.remaining(id)` — aktiiviset sekunnit seuraavaan laukeamiseen tai `nil`.
- `timers.clear()` — peruuttaa kaikki ajastimet.

Ajastinten takaisinkutsut ajetaan kuvien välissä Luasn päätilassa, kuten valikon takaisinkutsut: ne voivat piirtää ja muuttaa ajastimia, mutta eivät kutsua `wait()`:ia. Tauolla oleva projekti ei laukaise myöhässä olevia takaisinkutsuja ryöppynä. `timers.*` on vain Luassa, koska `.crayon`-kielessä ei ole oliosyntaksia.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Piirtoalue

- `canvas.speed(n)` — tahti 0..10 (0 välitön, oletus 6).
- `canvas.reset(w, h)` — muuta kokoa/tyhjennä kaikki sivut. Kummankin ulottuvuuden täytyy olla `1..4096`; suuremmat arvot nostavat virheen sen sijaan, että varattaisiin rajoittamaton piirtoalue.
- `canvas.w()`, `canvas.h()` — nykyinen koko.

## Syöte

- `key(name)` — tosi, kun sitä pidetään painettuna.
- `keydown(name)` — tosi askeleella, jolla se painettiin.
- `keyup(name)` — tosi askeleella, jolla se vapautettiin.
- `mouse()` — palauttaa `x, y` piirtoalueen koordinaatteina.
- `mouse.window()` — palauttaa `x, y` ikkunan pikseleinä.
- `mousedown(btn)` — tosi, kun sitä pidetään painettuna (`left`, `right`, `middle`).
- `mouseclick(btn)` — tosi askeleella, jolla sitä klikattiin.
- `cursor(name)` — valitsee hiiren osoittimen (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` palauttaa `default`; `none` piilottaa sen. **Vaatii API version 2.**

Näppäinten nimet: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC on varattu sivun kääntämiselle, eikä sitä välitetä skripteille.

## Ikkuna ja näyttö

- `window.width()`, `window.height()` — asiakasalue **fyysisinä pikseleinä**.
- `window.scale()` — DPI-skaalauskerroin (esimerkiksi `2.0` Retina-näytöllä).
- `window.focused()` — tosi, kun piirustusikkunalla on näppäimistökohdistus.
- `screen.width()`, `screen.height()` — ensisijaisen näytön koko **loogisina pisteinä**.
- `canvas.w()`, `canvas.h()` — piirtoalueen tarkkuus pikseleinä; se voi poiketa ikkunan koosta, koska piirtoalue skaalataan sopimaan.

## Asetukset

Jokainen skripti saa pysyvän TOML-tiedoston osoitteessa `~/Library/Application Support/Crayon/settings/<hash>.toml`, jossa hash johdetaan normalisoidusta skriptipolusta. Nimettömänä/editorissa oleva skripti käyttää `<console>`-kontekstia. Skriptin siirtäminen tai uudelleennimeäminen aloittaa uuden asetustiedoston.

- `setting()` — palauttaa lajitellun taulukon ylimmän tason avaimista.
- `setting(key)` — palauttaa arvon tai `nil`, kun avain puuttuu.
- `setting(key, value)` — tallentaa arvon; `nil` poistaa avaimen.

Arvot voivat olla totuusarvoja, äärellisiä lukuja, merkkijonoja ja sisäkkäisiä taulukoita (karttoja tai 1..n-taulukoita). Funktiot, userdata, säikeet, sykliset taulukot ja NaN/Infinity hylätään virheellä.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` on tasainen globaali funktio, joten se toimii myös `.crayon`-tiedostoissa:

```crayon
setting volume 0.7
volume = setting("volume")
```

Asetustiedosto on käyttäjän muokattavissa olevaa TOML:ia. Virheellinen tiedosto raportoidaan käynnistyksessä, ja skripti alkaa tyhjillä asetuksilla; asetuksen kirjoittaminen kirjoittaa tiedoston uudelleen normalisoituun TOML-muotoon (kommentit eivät säily).

### Sovelluksen asetukset (macOS)

**Crayon > Asetukset…** (Cmd+,) avaa yhden natiivin paneelin, joka tallentaa jokaisesta muutoksesta ilman OK/Peruuta-painikkeita. Asetukset ovat sovelluskohtaisia (eivät skriptikohtaisia), ja ne sijaitsevat tiedostossa `~/Library/Application Support/Crayon/preferences.toml`:

- **Paperi** valitsee oletustekstuurin. Sisäisesti ja komentorivillä vaalea oletus on edelleen `subtle`; **Pergamentti** on `parchment` ja **Valkoinen** on `none`. Nimenomainen `--paper`-valitsin ohittaa tallennetun arvon vain kyseisen käynnistyksen ajan.
- **Ohjain** valitsee **Mikä tahansa ohjain** (ensimmäinen yhdistetty ohjain) tai tietyn mallin. Jos se ei ole saatavilla, Crayon käyttää ensimmäistä yhdistettyä ohjainta.
- **Äänilähtö** valitsee järjestelmän oletuksen tai nimetyn laitteen. Puuttuva laite palaa oletukseen viestin kanssa; musiikki käynnistyy uudelleen uudella laitteella.
- **Tekstin koko** skaalaa jokaisen editorin (Pieni, Keskikoko, Suuri).
- **Jatka käyntiä ilman kohdistusta** pitää kaikki ikkunat käynnissä, kun Crayon on aktiivinen sovellus. Kun se on pois päältä, vain kohdistettu ikkuna käy ja kohdistamattomien ääni pysähtyy.
- **Musiikki** ja **Äänitehosteet** ovat kokonaisvoimakkuuksia (0–100 %), jotka kerrotaan kunkin skriptin omilla `music.volume`/`sound`-voimakkuuksilla.

Muutokset tulevat heti voimaan kaikissa avoimissa ikkunoissa, ja uudet ikkunat perivät ne.

## Kieli

- `language()` — palauttaa käyttöliittymän kielikoodin (`"en"`, `"fr"`, `"de"`, …) asetuksista tai `--locale`-valitsimesta, ei käyttöjärjestelmän kieltä tai projektin manifestin sanastoa. **Vaatii API version 2.**

## Valikko (vain Lua)

`menu` rakentaa natiiveja valikkoja. Skriptivalikot elävät sivun **runner**-puolella: editorin valikkorivi näyttää Tiedosto ja Ohje, ja kun käännät piirustukseen, ne korvataan skriptin valikoilla (Crayon-sovellusvalikko pysyy saatavilla). Takaisin editoriin kääntäminen palauttaa Tiedosto- ja Ohje-valikot.

Se ei ole tarkoituksella **osa** `.crayon`-kieltä: siinä kielessä ei ole objekteja eikä jäsenkäyttöä. Valikot kuuluvat käynnissä olevalle skriptille; macOS:ssä tavallinen sovellusvalikko (Tietoja/Kätke/Lopeta, mukaan lukien Cmd+Q) pidetään skriptivalikoiden rinnalla. Valikkorivi luodaan laiskasti ensimmäisellä `menu.add`-kutsulla, joten skriptit, jotka eivät koskaan käytä API:a, pitävät alustan oletuksen.

Konstruktorit palauttavat kokonaisluku-**kahvoja**. Anna kahvat takaisin muuttaaksesi tai poistaaksesi merkintöjä.

- `menu.add(title)` — lisää ylimmän tason valikko; palauttaa kahvan.
- `menu.add(title, items)` — sama, ja lisää sitten jokainen `items`-taulukon merkintä.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — lisää sisäkkäinen valikko valikkokahvan alle.
- `menu.item(parent, label, opts?)` — lisää merkintä valikkokahvaan.
- `menu.separator(parent)` — lisää erotinviiva.
- `menu.remove(handle)` — poista yksi merkintä. Valikon poistaminen poistaa myös sen alivalikot ja pudottaa niiden Lua-takaisinkutsut.
- `menu.clear()` — poista kaikki skriptin luomat valikot ja merkinnät.
- `menu.set_enabled(handle, enabled)` — ota valikko/merkintä käyttöön tai poista se käytöstä.
- `menu.set_checked(handle, checked)` — aseta valintamerkintäkohdan tila.
- `menu.set_label(handle, text)` — muuta valikon tai merkinnän selitettä.

`menu.item`-komennon `opts`-taulukko:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

`items`-taulukko voi sisältää:

- merkkijonon: merkinnän selite (`"-"` tai `"---"` lisää erottimen),
- taulukon, jossa on `label` (tai `text` tai `[1]`) sekä mahdolliset `opts`-kentät,
- taulukon, jossa on `separator = true`.

Valintamerkintäkohdat vaihtuvat natiivisti klikattaessa; takaisinkutsu voi kutsua `menu.set_checked(handle, value)` tallentaakseen tilan selkeästi:

```lua
local tools = menu.add("Tools")
local grid = false
local grid_item
grid_item = menu.item(tools, "Show grid", {
  checked = grid,
  on_click = function()
    grid = not grid
    menu.set_checked(grid_item, grid)
  end,
})
menu.separator(tools)
menu.item(tools, "Clear", { on_click = function() clear() end })
```

Kiihdyttimet käyttävät `muda`n syntaksia: ensin muunnosnäppäimet, sitten yksi näppäin, esimerkiksi `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` on Command macOS:ssä ja Control muualla). Virheellinen syntaksi nostaa Lua-virheen. Kiihdyttimien aktivointi on natiivia macOS:ssä; Windowsissa se riippuu siitä, että sovelluksen viestisilmukka kääntää kiihdyttimet, mitä winit ei tällä hetkellä tee, joten käsittele merkkijonoa siellä näytettynä pikanäppäinvihjeenä.

Takaisinkutsut suoritetaan pääsilmukasta, renderöinnin ja natiivin valikkoseurannan ulkopuolelta, joten ne voivat piirtää, muuttaa piirtoaluetta tai lisätä/poistaa valikoita (mukaan lukien oman merkintänsä). `canvas.reset(w, h)` kutsuu myös `menu.clear()`-funktiota, koska se aloittaa uuden kohtauksen.

Linux/BSD:llä Crayon rakentaa `muda`n ilman GTK:ta; valikkokutsut hyväksytään, mutta niillä ei ole näkyvää vaikutusta.

## Tiedostopolut

Viisi kutsua ottaa tiedostopolun: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` ja `playsound(id or path)` -kutsun polkumuoto. Absoluuttinen polku käytetään sellaisenaan. Suhteellinen polku ratkaistaan käynnissä olevan skriptin hakemistosta — hakemistosta, joka sisältää skriptitiedoston — eikä Crayonin nykyisestä työhakemistosta. Yhdistäminen on puhtaasti leksikaalista: Crayon ei laajenna `~`-merkintää, ei normalisoi `..`-merkintää, ei tarkista, onko tiedosto olemassa, eikä rajoita pääsyä hiekkalaatikkoon.

Skriptihakemisto on olemassa aina, kun skriptillä on tiedosto: komentoriviltä annettu, Finderista tai `open`-komennolla avattu taikka editorissa avattu tai tallennettu. Crayon kanonisoi skriptin polun, kun se voi (muuten polku säilyy kirjoitetussa muodossa), joten symbolisella linkillä varustettu skripti ratkaistaan todellisen tiedoston hakemistosta. Nimettömällä asiakirjalla ja vakiosyötteellä (stdin) ei ole skriptitiedostoa, joten suhteelliset polut pysyvät kirjoitetussa muodossa ja käyttöjärjestelmä ratkaisee ne prosessin työhakemistosta, joka riippuu siitä, miten Crayon käynnistettiin (Finder- tai Dock-käynnistys käyttää yleensä polkua `/`). Tallenna nimellä antaa nimettömälle puskurille polun, joten myöhemmät ajot ratkaistaan tallennetun tiedoston vierestä. Skriptikohtainen asetustiedosto sijainnissa `~/Library/Application Support/Crayon/settings/<hash>.toml` ei liity polkujen ratkaisemiseen eikä muutu.

`.crayon`-skripteillä ei ole `io`, `os`, `package`, `load`, `loadfile`, `dofile` eikä `require`; `savepng`, `playmusic` ja `playsound` ovat niiden ainoa pääsy tiedostojärjestelmään, ja ne noudattavat yllä olevia sääntöjä. `.lua`-skriptit saavat todelliset globaalit. `dofile` ja `loadfile` on kääritty ratkaisemaan suhteelliset nimet kuten viisi yllä olevaa kutsua. `package.path`-arvon eteen lisätään `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, joten `require` etsii skriptin vierestä ennen kuin se palaa CWD-suhteelliseen `./?.lua`-polkuun ja järjestelmäpolkuihin; `package.cpath` pysyy muuttumattomana. Muut ydinfunktiot — `io.open`, `io.lines`, `os.remove`, `os.rename` ja loput `io`- ja `os`-kirjastoista — eivät mukaudu ja pysyvät suhteellisina prosessin työhakemistoon.

Esimerkiksi `music.load("sounds/theme.mid")` tiedostossa `/Users/me/art/game.lua` avaa tiedoston `/Users/me/art/sounds/theme.mid`; sama kutsu nimettömästä puskurista tai vakiosyötteestä avaa tiedoston `sounds/theme.mid` suhteessa prosessin työhakemistoon. Käytä absoluuttista polkua, kun tuloksen ei pidä riippua siitä, miten skripti käynnistettiin.

## Musiikki (MIDI SoundFontin kautta)

- `music.load(path)` — lataa `.mid`-kappale. Suhteelliset polut ratkaistaan skriptin vieressä; katso Tiedostopolut-osio.
- `music.play()` — aloita toisto.
- `music.pause()` — keskeytä toisto.
- `music.stop()` — pysäytä toisto.
- `music.loop(enabled)` — kytke silmukka päälle/pois.
- `music.tempo(n)` — aseta tempon kerroin.
- `music.volume(v)` — aseta äänenvoimakkuus välille `0`–`2` (oletus `0.7`); välin ulkopuoliset arvot rajataan. Asetusten musiikin päävoimakkuus skaalaa tulosta.
- `music.playing()` — tosi toiston aikana.

Musiikki pysähtyy automaattisesti, kun ikkuna menettää kohdistuksen (kun ”Jatka käyntiä ilman kohdistusta” on pois päältä) tai kun Crayon deaktivoidaan, ja jatkuu samasta kohdasta, kun kohdistus palaa. Erillinen `music.pause()` pysyy pysäytettynä. Kun asetus on pois päältä, kohdistuksen siirtäminen kahden asiakirjaikkunan välillä pysäyttää edelleen edellisen ikkunan äänen sen jatkamisen sijaan, ja äänitehosteet pysähtyvät, kun musiikki keskeytetään tällä tavalla. Jos äänilähtölaitetta ei voi avata, `music.load` ja `music.play` onnistuvat silti äänettömästi; `music.playing()` jää silloin epätodeksi.

## Ääni (näytteet ja äänet)

- `sound.load(path)` — lataa ääni; palauttaa id:n. Suhteelliset polut ratkaistaan skriptin vieressä; katso Tiedostopolut-osio.
- `sound.play(id, opts?)` — toista kerran. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — aloita ääni; palauttaa äänen id:n. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — säädä käynnissä olevan äänen sävelkorkeussuhdetta.
- `sound.volume(voice_id, vol)` — säädä käynnissä olevan äänen voimakkuutta.
- `sound.stop(voice_id?)` — pysäytä yksi ääni tai kaikki äänet, jos parametri jätetään pois.

## Kätevät toiminnot (lapsiystävälliset)

- `playmusic(path)` — lataa ja toista musiikkitiedosto. Suhteelliset polut ratkaistaan skriptin vieressä; katso Tiedostopolut-osio.
- `playsound(id or path)` — toista äänen id tai lataa ja toista tiedosto. Kun polku annetaan, se ratkaistaan skriptin vieressä; katso Tiedostopolut-osio.
- `playnote(note, duration?, volume?, attack?, release?)` — toista nuotti (luku hertseinä tai nimi kuten "C4"); oletuskesto 0,3 s ja oletusäänenvoimakkuus 1,0 (0–1). API-versio 2 lisää valinnaiset verhokäyräajat `attack` ja `release` sekunteina: nuotti häivytetään sisään `attack`-ajan ja ulos viimeisten `release`-sekuntien aikana täydellä äänenvoimakkuudella välissä. `attack` on oletuksena 0,01 s ja `release` nuotin loppuosa. Kummankin antaminen versiossa 1 on virhe.

## Ohjain

- `gp(name)` — tosi, kun sitä pidetään painettuna. Painikkeet: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — tosi askeleella, jolla se painettiin.
- `gpup(name)` — tosi askeleella, jolla se vapautettiin.
- `gpaxis(name)` — akselin arvo välillä -1..1. Akselit: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — tosi, kun ohjain on yhdistetty.

Liipaisimet voivat saapua painikkeina (`lt`/`rt`) tai akseleina ohjaimesta ja alustasta riippuen; molempien tarkistaminen on siirrettävä vaihtoehto.

## Tuloste

- `savepng(path)` — tallenna nykyinen sivu PNG:nä. Kaappaa puskurin, johon parhaillaan piirretään; kutsu sivun kokoamisen jälkeen ja ennen `flip()`-kutsua. Suhteelliset polut ratkaistaan skriptin vieressä; katso Tiedostopolut-osio.
- `fps(n)` — aseta flippikirjan ruutunopeus.
- `help(topic)` — näytä ohje. Tulostaa vain tasaiset `.crayon`-aiheet; komentorivikäynnistys tulostaa terminaaliin, kun taas ikkuna ei näytä tavallista tulostetta. Vain Luassa olevat aiheet (`menu`, `music`, `sound`, `window`, `text`, `reset`) raportoidaan virheinä.
