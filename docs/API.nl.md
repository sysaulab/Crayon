# Crayon-API-referentie

Lua-globalen die beschikbaar zijn voor scripts die Crayon uitvoert. Scripts kunnen `.lua`-bestanden of `.crayon`-bestanden zijn (zie `CRAYONLANG.md`). Op macOS is deze referentie ook te vinden onder **Help > Lua-API-referentie**.

## De editor en het omdraaien van de pagina

Elk document leeft in zijn eigen venster, en elk venster is een vel papier. De voorkant is de tekening; de achterkant is een editor voor het script van dat venster. ESC draait de pagina om haar verticale midden met een beetje perspectief. De editor verlaten met ESC voert de buffer uit op een verse pagina, zodat je het resultaat aan de voorkant ziet.

- Een script dat op de opdrachtregel wordt meegegeven, wordt onmiddellijk uitgevoerd en begint met de tekenkant boven. De editor bevat de bron.
- Zonder script opent Crayon één venster op de achterkant van de editor met een klein startprogramma.
- Nieuw Crayon, Nieuw Lua, Openen… en documenten via Finder/`open` openen elk een nieuw venster; een bestand dat al open is, brengt eerder zijn venster naar voren.
- Alleen het venster met focus voert Lua uit, animeert, speelt audio en laat zijn cursor knipperen. Vensters zonder focus bevriezen op hun laatste beeld en hun audio stopt; ze hervatten wanneer ze focus krijgen. Door scripts gemaakte menu's volgen het venster met focus. De instelling **Blijf draaien zonder focus** laat elk venster juist draaien zolang Crayon de actieve app is (invoer en menu's blijven op focus gericht).
- **Crayon > Instellingen…** (Cmd+,) opent een native paneel dat automatisch bewaart: papiertextuur, gamepad, audio-uitvoer, tekstgrootte van de editor, gedrag van achtergrondvensters en de hoofdvolumes voor muziek en geluidseffecten. Wijzigingen gelden meteen voor alle open vensters en blijven bewaard in `~/Library/Application Support/Crayon/preferences.toml`. Het standaardpapier heet **Papier** in Instellingen, maar wordt opgeslagen als `subtle`; `--paper` overschrijft de bewaarde keuze voor één start.
- Elk venster heeft zijn eigen editor (regelnummers, syntaxiskleuren, selectie, ongedaan maken/opnieuw, cursor) en instellingen. De editor bewerkt één bestand tegelijk; er zijn geen tabbladen.
- Bewaren/Bewaren als richten zich op het venster met focus. Venster sluiten biedt aan de wijzigingen van dat venster te bewaren en sluit het daarna. Op macOS blijft de app draaien zonder vensters (Dock/Nieuw/Openen opent er weer een); andere platformen sluiten met het laatste venster. Afsluiten vraagt bevestiging voor elk gewijzigd venster en stopt bij Annuleren.
- Als een uitvoering mislukt, draait dat venster terug naar zijn editor en wordt de foutieve bronregel getint; de uitleg verschijnt in een paneel op volledige grootte direct onder die regel. Fouten zonder bronregel verschijnen in een paneel onderaan. Compilatiefouten houden je in de editor in plaats van naar een lege tekening te draaien.
- ESC is gereserveerd voor het omdraaien en wordt niet aan `key("escape")` van scripts gegeven.

`print` en geldige `help`-uitvoer worden niet in de editor getoond; ze worden alleen voor opdrachtregelstarts naar de terminal geschreven. Fouten met een bronregel verschijnen onder die regel, en alle andere fouten in een paneel onderaan. `help` schrijft de platte `.crayon`-referentie; onderwerpen die alleen in Lua bestaan, zoals `menu`, `music`, `text.*` en `window`, worden als fouten gemeld.

Het **Invoegen**-menu van de editor biedt een kleurkiezer en een doorzoekbaar X11-kleurenpalet (beide alleen macOS), plus taalconstructies en fragmenten voor de teken- en tekst-API. Fragmenten volgen de taal en scriptlocale van het document, vervangen de selectie en worden in één stap ongedaan gemaakt.

## Handleiding

Op macOS opent **Help > Crayon-handleiding** een scrollbare Markdown-gids in een eigen venster. Die introduceert programmeren, legt de taal `.crayon` uit met tabellen en voorbeelden, en bouwt een geanimeerde scène met een huis en een gezin. Het handleidingsvenster sluit met Cmd+W; de documentvensters blijven open.

## API-versiebeheer en lokalisatie


Versie 1 gebruikt de huidige namen (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) en de benoemde gamepad-frontknoppen (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); de oude schrijfwijzen met underscores en de knopnamen van één letter zijn geen aliassen. De gedocumenteerde aliassen `plot`/`rect`/`fullrect` blijven deel van v1. Versie 2 voegt de aanroepen `language()` en `cursor()`, de opdrachten `ellipse`/`fullellipse` (met de alleen Engelse aliassen `oval`/`fulloval`), de `attack`/`release`-enveloppeargumenten van `playnote` en de afbeeldingen-API toe; in versie 1 zijn die namen niet gereserveerd en kunnen ze als gewone identificatoren worden gebruikt.

Een gehost project kan één vocabulaire declareren in de tabel `[localization.language]` van `manifest.toml`: canoniek woord -> gelokaliseerd woord. Die aliassen gelden voor elk script in het project, zijn gereserveerd in variabelenamen en vervangen het Engelse canonieke woord voor dat begrip. Het veld `locale` van het manifest is alleen metadata. De ingebouwde taalbestanden zijn de vertalingen van de app-UI en de bron die de editor gebruikt om vocabulaire voor te stellen. Kleuren, notennamen en cursornamen blijven canoniek Engels. De platte `.crayon`-hulp en API-fouten volgen het projectvocabulaire.

`.lua`-scripts in een project gebruiken de API-versie van het manifest maar blijven alleen Engels voor codewoorden. Ze behouden de echte globalen, verpakt in een versiebewuste proxy die verwijderde API-namen meldt en versiegebonden aanroepen (zoals `language()` of `image` vóór versie 2) tegenhoudt.

Ingebouwde UI-talen zijn `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` en `ko`. Gelokaliseerde `.crayon`-scripts zenden nog steeds canonieke Lua uit, dus de API-tabellen en het Lua-gedrag veranderen niet.

`.crayon`-variabelenamen mogen niet-ASCII-tekens bevatten (bijvoorbeeld Cyrillisch `счёт`). De transpiler vervangt ze door stabiele interne `_cz_…`-namen en herstelt de oorspronkelijke spelling in foutmeldingen; ASCII-namen en `.lua`-scripts blijven ongewijzigd.

De UI-taal van de app volgt de systeemtaal van macOS en kan in Instellingen worden gekozen (**Taal**) of voor één start worden overschreven met `--locale fr`. Nieuwe projecten gebruiken de app-taal om een gelokaliseerd startprogramma en bijbehorende manifest-aliassen te genereren. Taalbestanden zijn ingebouwd en kunnen worden uitgebreid of overschreven in `~/Library/Application Support/Crayon/locales/*.toml`; zie [LOCALIZATION.md](LOCALIZATION.md).

## Fouten

API-fouten worden gemeld met de scriptregel, de functie, het argument en wat werd verwacht:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Opties zijn strikt: booleans vereisen `true` of `false`, getallen vereisen een getal, en onbekende optienamen of -waarden worden gemeld in plaats van stil genegeerd.

## Tekenen

Tekencoördinaten en stralen moeten eindig en binnen ±1e9 zijn. Segmenten en gevulde vormen worden op het doek bijgesneden, zodat zeer grote waarden de app niet kunnen blokkeren; ze tekenen gewoon hun zichtbare deel.

- `line(x1, y1, x2, y2[, color])` — rechte lijn met de huidige pen.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — boog. 0° is rechts, 90° is naar beneden.
- `circle(cx, cy, r[, color])` — omtrek van een cirkel.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — omtrek van een ellips, met horizontale straal `rx` en verticale straal `ry`. `oval` is een Engelse alias (API-versie 2).
- `rectangle(x, y, w, h[, color])` — omtrek van een rechthoek.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — gesloten polygoonomtrek door de punten; opeenvolgende punten worden verbonden en het laatste sluit weer aan op het eerste. Vereist minstens 3 `(x, y)`-paren en een even aantal argumenten.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — gevulde polygoon volgens de even-onevenregel. Vult solide stukken (zoals `fullrectangle`) in plaats van de vage crayonkwast, zodat grote vormen dekkend en goedkoop blijven. Vereist minstens 3 `(x, y)`-paren. `color` is optioneel en accepteert elke kleurnaam of hexwaarde; standaard is de kleur van de actieve pen.
- `fullrectangle(x, y, w, h[, color])` — solide rechthoek.
- `fullcircle(cx, cy, r[, color])` — gevulde cirkel. `color` is optioneel en accepteert elke kleurnaam of hexwaarde.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — gevulde ellips, met horizontale straal `rx` en verticale straal `ry`. `fulloval` is een Engelse alias (API-versie 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — gevulde sector. `color` is optioneel en accepteert elke kleurnaam of hexwaarde.
- `dot(x, y, color?)` — één solide stip met de standaard crayonopaciteit (85%), met de huidige penbreedte. `color` is optioneel.
- `plot(x, y, color?)` — alias voor `dot` (behouden voor compatibiliteit).
- `blot(x, y[, color])` — één vage kwaststempel met de huidige pen. Herhaal hem om je eigen getextureerde streken op te bouwen; `line`, `circle` en `arc` bestaan uit reeksen van zulke stempels. (Dit was het oude gedrag van `plot`.)
- `floodfill(x, y[, color])` — vult het aaneengesloten gebied.
- `clear([color])` — wist de huidige pagina, optioneel gevuld met een kleur.

## Afbeeldingen (API-versie 2, alleen gehoste projecten)

Afbeeldingen zijn lokale bestanden in een `.crapp`-project. Ze worden bij de tekenaanroep in het crayondoek samengevoegd, zodat ze in bronvolgorde tussen lijnen, vullingen en tekst vallen; daarna wordt de papiertextuur over de hele pagina vermenigvuldigd. Ondersteunde formaten zijn PNG, JPEG, GIF (eerste frame), BMP en WebP. Paden worden opgelost ten opzichte van de map van het startbestand en daarna de projecthoofdmap, en moeten binnen de uitvoercache van het project blijven. Ontbrekende, beschadigde, niet-ondersteunde of te grote afbeeldingen tekenen een ondoorzichtige zwarte doos met een rode X en melden één fout zonder het script te stoppen. Het decoderen gebeurt op de achtergrond: een nog niet gereed beeld tekenen is transparant, en de afbeelding verschijnt de volgende keer dat het script haar tekent. De standaardstempel is licht doorschijnend met een alfabloeding van één pixel, zodat het onderliggende crayonwerk vaag zichtbaar blijft; `stamp` overschrijft dat.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — de platte `.crayon`- en Lua-globale. `w` of `h` mag `nil` zijn: één `nil` behoudt de beeldverhouding, beide `nil` gebruiken de natuurlijke grootte.
- `image.load(path)` — geeft een geheel getal als handle, gededupliceerd op opgelost pad. Blokkeert nooit; een slecht pad wordt een `"error"`-item.
- `image.status(id_or_path)` — geeft `"loading"`, `"ready"` of `"error"`.
- `image.size(id)` — natuurlijke breedte en hoogte, of `nil, nil` tot het klaar is.
- `image.draw(id, x, y, opts?)` — opties: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (graden, met de klok mee), `ox`/`oy` (genormaliseerd draaipunt, standaard 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (vermenigvuldigt RGB) en `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — expliciete bestemmingsrechthoek.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — bron-deelrechthoek; de bestemming gebruikt standaard de bronafmeting.
- `image.unload(id)` en `image.clear_cache()` — geven gedecodeerde gegevens vrij. Pixels die al op de huidige pagina zijn gestempeld, blijven tot de pagina wordt gewist of het script opnieuw tekent.
- De afbeeldingen-API is niet beschikbaar voor losse scripts en voor API-versie-1-projecten.

## Pen

- `pen(color)` of `pen(color, radius)` — stelt de kleur in (en optioneel de breedte 1..24).
- `thickness(n)` — stelt de kwaststraal in.
- Kleuren: overal waar een kleur wordt geaccepteerd — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — gebruik je elke X11-kleurnaam, bv. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, of hexnotatie `#f00` / `#FF0000` (3 of 6 cijfers, hoofdletterongevoelig). Het opzoeken is hoofdletterongevoelig en negeert spaties, koppeltekens en underscores. De volledige tabel staat in `assets/x11-colors.txt` (de enige bron van waarheid); stel `CRAYON_COLORS=/path/to/file` in om een alternatieve tabel met dezelfde vorm `R G B name` te gebruiken. Zet in `.crayon`-bestanden namen met meerdere woorden tussen aanhalingstekens: `pen "light goldenrod yellow"`. Onbekende namen en misvormde hex geven een Lua-fout met de scriptlocatie en een korte hint.

## Tekst

Tekst gebruikt het ingebouwde variabele lettertype **Noto Sans Mono**. Coördinaten zijn de linkerbovenhoek van de regelbox (zoals `rectangle`), en de terminalcursor begint op `(16, 16)`. Eén tekstaanroep accepteert hoogstens 10.000 tekens; langere tekenreeksen geven een fout in plaats van de gebeurtenislus te blokkeren.

- `drawtext(text, attributes?, color?)` — terminalachtig afdrukken: tekent bij de cursor en gaat naar de volgende regel (zoals `println`). Standaard is de kleur van de actieve pen. Met twee argumenten wordt een tabel of een erkend stijlsleutelwoord als attributen behandeld; al het andere wordt als kleur behandeld.
- `text.print(text, opts?)` — tekent bij de cursor en schuift horizontaal op. Ingebedde nieuwe regels gaan naar de volgende regel.
- `text.println(text?, opts?)` — drukt af (standaard `""`) en gaat dan naar de volgende regel bij de huidige linkermarge.
- `text.draw(text, x, y, opts?)` — tekent op expliciete coördinaten zonder de cursor te verplaatsen. Nieuwe regels gaan naar beneden.
- `text.at(x, y)` — verplaatst de cursor en stelt de linkermarge in voor volgende regels.
- `text.newline(n?)` — gaat `n` regels naar beneden (standaard `1`) en terug naar de marge.
- `text.pos()` — retourneert de cursor `x, y`.
- `text.attributes(opts)` — voegt blijvende standaardwaarden samen, inclusief `color`.
- `text.reset()` — herstelt standaardattributen/-kleur en zet de cursor terug.
- `text.measure(text, opts?)` — retourneert `width, height` in pixels.

Optietabel:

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

Stijlsleutelwoorden: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (gewicht 900), `condensed`, `expanded`, `underline`. Meerdere mogen in één tekenreeks worden gecombineerd, bv. `"bold italic"`. Omdat `black` een stijlsleutelwoord is, schrijf je `#000000` wanneer je de kleur bedoelt in een verder dubbelzinnige `drawtext` met twee argumenten. De gelokaliseerde aliassen voor het zwarte gewicht (Frans `noir`, Spaans `negra`, Italiaans `nerissimo`, Duits `schwarz`, Russisch `чёрный`) volgen dezelfde regel.

Kleurprioriteit: een `color` in de optietabel, dan een expliciete positionele kleur, dan een blijvende `text.attributes{ color = ... }`, dan de kleur van de actieve pen.

`clear()` zet de cursor terug naar de marge maar behoudt tekstattributen; `canvas.reset()` en `text.reset()` herstellen de standaardwaarden.

## Pagina's (flipboek)

- `flipon(fps)` — schakelt de dubbelgebufferde flipboekmodus in.
- `flip()` — wisselt de buffers en wacht tot het volgende beeld.
- `flipoff()` — schakelt de flipboekmodus uit.

## Tijd en timers (API-versie 2)

- `time()` — seconden actieve looptijd sinds deze uitvoering begon. De klok stopt terwijl het venster gepauzeerd of niet gefocust is (tenzij achtergrondvensters zijn ingeschakeld), dus hij springt nooit na een pauze.
- `wait(seconds)` — pauzeert het draaiende script voor dat aantal seconden actieve tijd. `wait(0)` gaat verder bij de volgende ronde. Alleen het draaiende script mag wachten; menu- en timercallbacks niet.
- `timers.after(delay, fn)` — voert `fn` één keer uit na `delay` actieve seconden. Geeft een timer-id terug.
- `timers.every(interval, fn[, options])` — voert `fn` elke `interval` actieve seconden uit. Geeft een id terug. `options.immediate` vuurt meteen; `options.count` stopt na dat aantal uitvoeringen.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — bedienen een timer; elk geeft `true` terug als het id nog leefde.
- `timers.remaining(id)` — actieve seconden tot de volgende uitvoering, of `nil`.
- `timers.clear()` — annuleert elke timer.

Timercallbacks draaien tussen frames op de hoofd-Lua-status, zoals menucallbacks: ze mogen tekenen en timers wijzigen, maar niet `wait()` aanroepen. Een gepauzeerd project vuurt late callbacks niet in een golf af. `timers.*` bestaat alleen in Lua, omdat `.crayon` geen objectsyntax heeft.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Doek

- `canvas.speed(n)` — tempo 0..10 (0 onmiddellijk, standaard 6).
- `canvas.reset(w, h)` — wijzigt de grootte van/ wist alle pagina's. Elke afmeting moet `1..4096` zijn; grotere waarden geven een fout in plaats van een onbegrensd doek toe te wijzen.
- `canvas.w()`, `canvas.h()` — huidige grootte.

## Invoer

- `key(name)` — waar zolang de toets ingedrukt is.
- `keydown(name)` — waar op de stap waarin de toets werd ingedrukt.
- `keyup(name)` — waar op de stap waarin de toets werd losgelaten.
- `mouse()` — retourneert `x, y` in doekcoördinaten.
- `mouse.window()` — retourneert `x, y` in vensterpixels.
- `mousedown(btn)` — waar zolang de knop ingedrukt is (`left`, `right`, `middle`).
- `mouseclick(btn)` — waar op de stap waarin op de knop werd geklikt.
- `cursor(name)` — kiest de muisaanwijzer (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` herstelt `default`; `none` verbergt hem. **Vereist API version 2.**

Toetsnamen: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC is gereserveerd voor het omdraaien van de pagina en wordt niet aan scripts gegeven.

## Venster en scherm

- `window.width()`, `window.height()` — cliëntgebied in **fysieke pixels**.
- `window.scale()` — DPI-schaalfactor (bijvoorbeeld `2.0` op een Retina-scherm).
- `window.focused()` — waar zolang het tekenvenster toetsenbordfocus heeft.
- `screen.width()`, `screen.height()` — grootte van de primaire monitor in **logische punten**.
- `canvas.w()`, `canvas.h()` — doekresolutie in pixels; die kan verschillen van de venstergrootte omdat het doek wordt geschaald om te passen.

## Instellingen

Elk script krijgt een blijvend TOML-bestand op `~/Library/Application Support/Crayon/settings/<hash>.toml`, waarbij de hash van het genormaliseerde scriptpad is afgeleid. Het script zonder titel/van de editor gebruikt de context `<console>`. Een script verplaatsen of hernoemen begint een nieuw instellingenbestand.

- `setting()` — retourneert een gesorteerde array van sleutels op het hoogste niveau.
- `setting(key)` — retourneert de waarde, of `nil` wanneer de sleutel ontbreekt.
- `setting(key, value)` — bewaart de waarde; `nil` doorgeven verwijdert de sleutel.

Waarden mogen booleans, eindige getallen, tekenreeksen en geneste tabellen zijn (maps of arrays 1..n). Functies, userdata, threads, cyclische tabellen en NaN/oneindig worden met een fout geweigerd.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` is een platte globale functie, dus ze werkt ook in `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Het instellingenbestand is door de gebruiker bewerkbare TOML. Een misvormd bestand wordt bij de start gemeld en het script begint met lege instellingen; een instelling schrijven herschrijft het bestand daarna in genormaliseerde TOML-vorm (commentaar blijft niet bewaard).

### App-voorkeuren (macOS)

**Crayon > Instellingen…** (Cmd+,) opent één native paneel dat bij elke wijziging bewaart, zonder knoppen OK/Annuleren. Voorkeuren gelden voor de hele app (niet per script) en staan in `~/Library/Application Support/Crayon/preferences.toml`:

- **Papier** kiest de standaardtextuur. Intern en op de opdrachtregel blijft de lichte standaard `subtle`; **Perkament** is `parchment` en **Effen wit** is `none`. Een expliciete `--paper`-vlag overschrijft de bewaarde waarde alleen voor die start.
- **Gamepad** kiest **Elke gamepad** (de eerste aangesloten controller) of een specifiek model. Als die niet beschikbaar is, gebruikt Crayon de eerste aangesloten controller.
- **Audio-uitvoer** kiest de systeemstandaard of een apparaat op naam. Een ontbrekend apparaat valt terug op de standaard met een melding; muziek die speelt, herstart op het nieuwe apparaat.
- **Tekstgrootte** schaalt elke editor (Klein, Middel, Groot).
- **Blijf draaien zonder focus** houdt alle vensters draaiend zolang Crayon de actieve app is. Staat het uit, dan draait alleen het venster met focus en stopt audio van vensters zonder focus.
- **Muziek** en **Geluidseffecten** zijn hoofdvolumes (0–100%) die worden vermenigvuldigd met de eigen `music.volume`/`sound`-volumes van elk script.

Wijzigingen gelden meteen voor elk open venster, en nieuwe vensters erven ze.

## Taal

- `language()` — geeft de taalcode van de interface (`"en"`, `"fr"`, `"de"`, …) uit de instellingen of `--locale`, niet de taal van het besturingssysteem of de manifestwoordenschat van het project. **Vereist API version 2.**

## Menu (alleen Lua)

`menu` bouwt native menu's. Scriptmenu's leven aan de **uitvoer**kant van de pagina: de menubalk van de editor toont Bestand en Help, en bij het omdraaien naar de tekening worden die vervangen door de menu's van het script (het Crayon-appmenu blijft beschikbaar). Terugdraaien naar de editor herstelt Bestand en Help.

Het is opzettelijk **geen** deel van `.crayon`: die taal heeft geen objecten of lidtoegang. Menu's horen bij het draaiende script; op macOS blijft het standaard appmenu (Over/Verberg/Afsluiten, inclusief Cmd+Q) naast scriptmenu's staan. De menubalk wordt pas bij de eerste `menu.add` gemaakt, zodat scripts die de API nooit gebruiken de platformstandaard behouden.

Constructors retourneren gehele **handles**. Geef die handles terug om items te wijzigen of te verwijderen.

- `menu.add(title)` — voegt een menu op het hoogste niveau toe; retourneert een handle.
- `menu.add(title, items)` — hetzelfde, en voegt daarna elk item uit de array `items` toe.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — voegt een genest menu toe onder een menuhandle.
- `menu.item(parent, label, opts?)` — voegt een item toe aan een menuhandle.
- `menu.separator(parent)` — voegt een scheidingslijn toe.
- `menu.remove(handle)` — verwijdert één item. Een menu verwijderen verwijdert ook zijn afstammelingen en maakt hun Lua-callbacks vrij.
- `menu.clear()` — verwijdert elk door een script gemaakt menu en item.
- `menu.set_enabled(handle, enabled)` — schakelt een menu/item in of uit.
- `menu.set_checked(handle, checked)` — stelt de status van een aanvinkitem in.
- `menu.set_label(handle, text)` — wijzigt het label van een menu of item.

De tabel `opts` voor `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Een array `items` mag bevatten:

- een tekenreeks: een itemlabel (`"-"` of `"---"` voegt een scheidingslijn toe),
- een tabel met `label` (of `text`, of `[1]`) plus eventuele `opts`-velden,
- een tabel met `separator = true`.

Aanvinkitems wisselen native wanneer erop wordt geklikt; de callback kan `menu.set_checked(handle, value)` aanroepen om de status expliciet te bewaren:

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

Versnellers gebruiken de syntax van `muda`: eerst modifiers, dan één toets, bijvoorbeeld `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` is Command op macOS en Control elders). Ongeldige syntax geeft een Lua-fout. Versnelleractivatie is native op macOS; op Windows hangt ze af van de berichtenlus van de app die versnellers vertaalt, wat winit momenteel niet doet, dus behandel de tekenreeks daar als een getoonde sneltoetshint.

Callbacks draaien vanuit de hoofdlus, buiten het renderen en buiten de native menutracking, dus ze mogen tekenen, het doek wijzigen of menu's toevoegen/verwijderen (inclusief hun eigen item). `canvas.reset(w, h)` roept ook `menu.clear()` aan, omdat het een verse scène start.

Op Linux/BSD bouwt Crayon `muda` zonder GTK; menu-aanroepen worden geaccepteerd maar hebben geen zichtbaar effect.

## Bestandspaden

Vijf aanroepen nemen een bestandspad: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` en de padvorm van `playsound(id or path)`. Een absoluut pad wordt ongewijzigd gebruikt. Een relatief pad wordt opgelost ten opzichte van de map van het draaiende script — de map met het scriptbestand — en niet ten opzichte van de huidige werkmap van Crayon. Het samenvoegen is puur lexicaal: Crayon breidt `~` niet uit, normaliseert `..` niet, controleert niet of het bestand bestaat en beperkt de toegang niet tot een sandbox.

Een scriptmap bestaat zodra het script een bestand heeft: een dat op de opdrachtregel is meegegeven, vanuit Finder of met `open` is geopend, of in de editor is geopend of opgeslagen. Crayon canonicaliseert het scriptpad wanneer dat kan (anders blijft het pad zoals geschreven), zodat een symbolisch gekoppeld script vanuit de map van het echte bestand wordt opgelost. Een naamloos document en standaardinvoer (stdin) hebben geen scriptbestand, dus relatieve paden blijven zoals geschreven en het besturingssysteem lost ze op ten opzichte van de werkmap van het proces, die afhangt van hoe Crayon is gestart (een start via Finder of Dock gebruikt meestal `/`). Opslaan als geeft een naamloze buffer een pad, zodat latere runs naast het opgeslagen bestand worden opgelost. Het instellingenbestand per script op `~/Library/Application Support/Crayon/settings/<hash>.toml` staat los van padresolutie en verandert niet.

`.crayon`-scripts hebben geen `io`, `os`, `package`, `load`, `loadfile`, `dofile` of `require`; `savepng`, `playmusic` en `playsound` zijn hun enige toegang tot het bestandssysteem, en ze volgen de bovenstaande regels. `.lua`-scripts krijgen de echte globale variabelen. `dofile` en `loadfile` zijn omhuld om relatieve namen op te lossen zoals de vijf aanroepen hierboven. `package.path` krijgt het voorvoegsel `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, zodat `require` eerst naast het script zoekt en dan terugvalt op het werkmaprelatieve `./?.lua` en de systeempaden; `package.cpath` blijft ongewijzigd. De overige kernfuncties — `io.open`, `io.lines`, `os.remove`, `os.rename` en de rest van `io` en `os` — worden niet aangepast en blijven relatief ten opzichte van de werkmap van het proces.

Bijvoorbeeld: `music.load("sounds/theme.mid")` in `/Users/me/art/game.lua` opent `/Users/me/art/sounds/theme.mid`; dezelfde aanroep vanuit een naamloze buffer of standaardinvoer opent `sounds/theme.mid` ten opzichte van de werkmap van het proces. Gebruik een absoluut pad wanneer het resultaat niet mag afhangen van hoe het script is gestart.

## Muziek (MIDI via SoundFont)

- `music.load(path)` — laadt een `.mid`-lied. Relatieve paden worden naast het script opgelost; zie het gedeelte Bestandspaden.
- `music.play()` — start de weergave.
- `music.pause()` — pauzeert de weergave.
- `music.stop()` — stopt de weergave.
- `music.loop(enabled)` — schakelt herhalen in of uit.
- `music.tempo(n)` — stelt de tempovermenigvuldiger in.
- `music.volume(v)` — stelt het volume in van `0` tot `2` (standaard `0.7`); waarden buiten dat bereik worden begrensd. Het algemene muziekvolume in Instellingen schaalt het resultaat.
- `music.playing()` — waar zolang er wordt afgespeeld.

Muziek pauzeert automatisch wanneer het venster de focus verliest (met „Blijf draaien zonder focus“ uit) of wanneer Crayon wordt gedeactiveerd, en gaat bij terugkeer van de focus verder vanaf dezelfde positie. Een expliciete `music.pause()` blijft gepauzeerd. Met die voorkeur uit stopt het wisselen van focus tussen twee documentvensters nog steeds de audio van het vorige venster in plaats van die te hervatten, en geluidseffecten stoppen wanneer de muziek op deze manier wordt gepauzeerd. Als er geen audio-uitvoerapparaat kan worden geopend, slagen `music.load` en `music.play` nog steeds stilzwijgend; `music.playing()` blijft dan onwaar.

## Geluid (samples en stemmen)

- `sound.load(path)` — laadt een geluid; retourneert een id. Relatieve paden worden naast het script opgelost; zie het gedeelte Bestandspaden.
- `sound.play(id, opts?)` — speelt één keer. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — start een stem; retourneert een stem-id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — past de toonhoogteverhouding van een lopende stem aan.
- `sound.volume(voice_id, vol)` — past het volume van een lopende stem aan.
- `sound.stop(voice_id?)` — stopt één stem, of alle stemmen wanneer weggelaten.

## Gemak (kindvriendelijk)

- `playmusic(path)` — laadt en speelt een muziekbestand. Relatieve paden worden naast het script opgelost; zie het gedeelte Bestandspaden.
- `playsound(id or path)` — speelt een geluids-id of laadt en speelt een bestand. Als een pad wordt opgegeven, wordt het naast het script opgelost; zie het gedeelte Bestandspaden.
- `playnote(note, duration?, volume?, attack?, release?)` — speelt een noot (getal in Hz of naam zoals "C4"); standaardduur 0,3 s, standaardvolume 1,0 (0–1). API-versie 2 voegt de optionele enveloptijden `attack` en `release` in seconden toe: de noot fadet in gedurende `attack` en uit gedurende de laatste `release` seconden, met vol volume daartussen. `attack` is standaard 0,01 s en `release` de rest van de noot. Een van beide doorgeven in versie 1 is een fout.

## Gamepad

- `gp(name)` — waar zolang de knop ingedrukt is. Knoppen: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — waar op de stap waarin de knop werd ingedrukt.
- `gpup(name)` — waar op de stap waarin de knop werd losgelaten.
- `gpaxis(name)` — aswaarde in -1..1. Assen: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — waar wanneer een gamepad is aangesloten.

Triggers kunnen als knoppen (`lt`/`rt`) of als assen aankomen, afhankelijk van de controller en het platform; beide controleren is de draagbare keuze.

## Uitvoer

- `savepng(path)` — bewaart de huidige pagina als PNG. Legt de buffer vast waarnaar actief wordt getekend; roep dit aan nadat je een pagina hebt samengesteld en vóór `flip()`. Relatieve paden worden naast het script opgelost; zie het gedeelte Bestandspaden.
- `fps(n)` — stelt de beeldsnelheid van het flipboek in.
- `help(topic)` — toont hulp. Drukt alleen platte `.crayon`-onderwerpen af; opdrachtregelstarts schrijven naar de terminal, terwijl het venster normale uitvoer niet toont. Onderwerpen die alleen in Lua bestaan (`menu`, `music`, `sound`, `window`, `text`, `reset`) worden als fouten gemeld.
