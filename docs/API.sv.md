# Crayon-API-referens

Lua-globaler som är tillgängliga för skript som körs av Crayon. Skript kan vara `.lua`-filer eller `.crayon`-filer (se `CRAYONLANG.md`). På macOS finns den här referensen även under **Hjälp > Lua-API-referens**.

## Redigeraren och sidvändningen

Varje dokument bor i sitt eget fönster, och varje fönster är ett ark papper. Framsidan är teckningen; baksidan är en redigerare för skriptet i det fönstret. ESC vänder sidan runt sin lodräta mitt med lite perspektiv. När du lämnar redigeraren med ESC körs bufferten på en ny sida, så att du ser resultatet på framsidan.

- Ett skript som anges på kommandoraden körs direkt och börjar med ritsidan upp. Redigeraren innehåller dess källkod.
- Utan något skript startar Crayon ett fönster på redigerarens baksida med ett litet startprogram.
- Ny Crayon, Ny Lua, Öppna… och dokument från Finder/`open` öppnar var sitt nya fönster; om du öppnar en fil som redan är öppen fokuseras dess fönster i stället.
- Bara det fokuserade fönstret kör Lua, animerar, spelar ljud och blinkar textmarkören. Icke-fokuserade fönster fryser på sin senaste bild och deras ljud stoppas; de fortsätter när de får fokus. Skriptskapade menyer följer det fokuserade fönstret. Inställningen **Fortsätt köra utan fokus** låter i stället varje fönster köra så länge Crayon är den aktiva appen (inmatning och menyer hålls kvar vid det fokuserade fönstret).
- **Crayon > Inställningar…** (Cmd+,) öppnar en inbyggd panel som sparas automatiskt: papperstextur, handkontroll, ljudutgång, textstorlek i redigeraren, beteende för bakgrundsfönster och huvudvolymer för musik och ljudeffekter. Ändringar gäller omedelbart i alla öppna fönster och sparas i `~/Library/Application Support/Crayon/preferences.toml`. Standardpappret kallas **Papper** i Inställningar men lagras som `subtle`; `--paper` åsidosätter det sparade valet för en körning.
- Varje fönster har sin egen redigerare (radnummer, syntaxfärger, markering, ångra/gör om, textmarkör) och sina egna inställningar. Redigeraren skriver en fil i taget; det finns inga flikar.
- Spara/Spara som gäller det fokuserade fönstret. Stäng fönstret erbjuder att spara ändringarna i det fönstret och stänger det sedan. På macOS fortsätter appen utan fönster (Dock/Ny/Öppna öppnar ett igen); andra plattformar avslutas med det sista fönstret. Avsluta frågar för varje ändrat fönster och avbryter vid Avbryt.
- När en körning misslyckas vänder det fönstret tillbaka till sin redigerare och den felande källraden färgas; förklaringen visas i en fullstor panel direkt under raden. Fel utan källrad visas i en panel längst ned. Kompileringsfel håller dig kvar i redigeraren i stället för att vända till en tom teckning.
- ESC är reserverat för sidvändningen och levereras inte till skriptens `key("escape")`.

`print` och giltig `help`-utdata visas inte i fönstrets redigerare; de skrivs bara till terminalen vid kommandoradsstarter. Fel med en källrad visas under den raden, och alla andra fel visas i en panel längst ned. `help` skriver den platta `.crayon`-referensen; enbart Lua-tabellämnen som `menu`, `music`, `text.*` och `window` rapporteras som fel.

Redigerarens **Infoga**-meny erbjuder en färgväljare och en sökbar X11-färgpalett (båda endast på macOS), plus språkkonstruktioner och API-utdrag för teckning/text. Utdragen följer dokumentets språk och skriptspråk, ersätter markeringen och ångras i ett steg.

## Handboken

På macOS öppnar **Hjälp > Crayon-handboken** en rullningsbar Markdown-guide i ett eget fönster. Den introducerar programmering, förklarar `.crayon`-språket med tabeller och exempel och bygger en animerad scen med hus och familj. Handboksfönstret kan stängas med Cmd+W; dokumentfönstren stannar öppna.

## API-versionering och lokalisering


Version 1 använder de nuvarande namnen (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) och de namngivna framknapparna på handkontrollen (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); de gamla understrecksstavningarna och enbokstavsknappnamnen är inte alias. De dokumenterade aliasen `plot`/`rect`/`fullrect` är fortfarande en del av v1. Version 2 lägger till anropen `language()` och `cursor()`, kommandona `ellipse`/`fullellipse` (med de endast engelska aliasen `oval`/`fulloval`), `attack`/`release`-enveloppargumenten till `playnote` och bild-API:t; i version 1 är dessa namn inte reserverade och kan användas som vanliga identifierare.

Ett värdprojekt kan deklarera en vokabulär i tabellen `[localization.language]` i `manifest.toml`: kanoniskt ord -> lokaliserat ord. Dessa alias gäller för varje skript i projektet, är reserverade i variabelnamn och ersätter det engelska kanoniska ordet för begreppet. Manifestets `locale`-fält är bara metadata. De inbyggda språkfilerna är appens UI-översättningar och källan redigeraren använder för att föreslå vokabulär. Färger, notnamn och markörnamn förblir kanonisk engelska. Den platta `.crayon`-hjälpen och API-felen följer projektets vokabulär.

`.lua`-skript i ett projekt använder manifestets API-version men förblir endast engelska för kodord. De behåller de riktiga globalerna, inslagna i en versionsmedveten proxy som rapporterar borttagna API-namn och håller tillbaka versionsstyrda anrop (som `language()` eller `image` före version 2).

Inbyggda UI-språk är `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` och `ko`. Lokaliserade `.crayon`-skript skickar fortfarande ut kanonisk Lua, så API-tabellerna och Lua-beteendet ändras inte.

`.crayon`-variabelnamn får använda icke-ASCII-tecken (till exempel kyrilliska `счёт`). Transpilatorn ersätter dem med stabila interna `_cz_…`-namn och återställer den ursprungliga stavningen i felmeddelanden; ASCII-namn och `.lua`-skript är oförändrade.

Appens UI-språk följer macOS systemspråk och kan väljas i Inställningar (**Språk**) eller åsidosättas för en körning med `--locale fr`. Nya projekt använder appspråket för att generera ett lokaliserat startprogram och matchande manifestalias. Språkfiler är inbäddade och kan utökas eller åsidosättas i `~/Library/Application Support/Crayon/locales/*.toml`; se [LOCALIZATION.md](LOCALIZATION.md).

## Fel

API-misstag rapporteras med skriptraden, funktionen, argumentet och vad som förväntades:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Alternativ är strikta: booleska värden kräver `true` eller `false`, tal kräver ett tal, och okända alternativnamn eller -värden rapporteras i stället för att tyst ignoreras.

## Teckning

Teckningskoordinater och radier måste vara ändliga och inom ±1e9. Segment och fyllda former klipps till duken, så mycket stora värden inte kan blockera appen; de ritar helt enkelt sin synliga del.

- `line(x1, y1, x2, y2[, color])` — rak linje med aktuell penna.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — båge. 0° är åt höger, 90° är nedåt.
- `circle(cx, cy, r[, color])` — cirkelkontur.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — ellipskontur, med horisontell radie `rx` och vertikal radie `ry`. `oval` är ett engelskt alias (API-version 2).
- `rectangle(x, y, w, h[, color])` — rektangelkontur.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — sluten polygonkontur genom punkterna; på varandra följande punkter förbinds och den sista kopplas tillbaka till den första. Kräver minst 3 `(x, y)`-par och ett jämnt antal argument.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — fylld polygon enligt jämn-udda-regeln. Fyller solida spann (som `fullrectangle`) i stället för den svaga Crayon-penseln, så stora former förblir täckande och billiga. Behöver minst 3 `(x, y)`-par. `color` är valfritt och accepterar alla färgnamn eller hexvärden; det använder den aktiva pennfärgen som standard.
- `fullrectangle(x, y, w, h[, color])` — solid rektangel.
- `fullcircle(cx, cy, r[, color])` — fylld cirkel. `color` är valfritt och accepterar alla färgnamn eller hexvärden.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — fylld ellips, med horisontell radie `rx` och vertikal radie `ry`. `fulloval` är ett engelskt alias (API-version 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — fylld sektor. `color` är valfritt och accepterar alla färgnamn eller hexvärden.
- `dot(x, y, color?)` — en solid prick med standard-Crayon-täckning (85 %), med aktuell pennbredd. `color` är valfritt.
- `plot(x, y, color?)` — alias för `dot` (behållet för kompatibilitet).
- `blot(x, y[, color])` — ett svagt penselavtryck med aktuell penna. Upprepa det för att bygga egna texturerade drag; `line`, `circle` och `arc` är byggda av sekvenser av dessa. (Detta var `plot`s gamla beteende.)
- `floodfill(x, y[, color])` — fyll sammanhängande område.
- `clear([color])` — rensa aktuell sida, eventuellt fylld med en färg.

## Bilder (API-version 2, endast värdprojekt)

Bilder är lokala filer i ett `.crapp`-projekt. De sammanfogas i kritduken vid ritanropet, så de blandas med linjer, fyllningar och text i källordning; papperstexturen multipliceras sedan över hela sidan. Format som stöds är PNG, JPEG, GIF (första bildrutan), BMP och WebP. Sökvägar löses mot startfilens mapp och sedan projektroten och måste stanna i projektets körcache. Saknade, skadade, ostödda eller för stora bilder ritar en ogenomskinlig svart ruta med ett rött X och rapporterar ett fel utan att stoppa skriptet. Avkodningen sker i bakgrunden: att rita en bild som ännu inte är klar är genomskinligt, och bilden visas nästa gång skriptet ritar den. Standardstämpeln är lätt genomskinlig med en alfa-utbredning på en pixel, så underliggande kritarbete förblir svagt synligt; `stamp` åsidosätter det.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — den platta `.crayon`- och Lua-globalen. `w` eller `h` får vara `nil`: en `nil` bevarar bildförhållandet, båda `nil` använder den naturliga storleken.
- `image.load(path)` — returnerar ett heltalshandtag, deduplicerat efter upplöst sökväg. Blockerar aldrig; en felaktig sökväg blir en `"error"`-post.
- `image.status(id_or_path)` — returnerar `"loading"`, `"ready"` eller `"error"`.
- `image.size(id)` — naturlig bredd och höjd, eller `nil, nil` tills den är klar.
- `image.draw(id, x, y, opts?)` — alternativ: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (grader, medurs), `ox`/`oy` (normaliserad pivot, standard 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multiplicerar RGB) och `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — explicit destinationsrektangel.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — källans delrektangel; destinationen använder som standard källans storlek.
- `image.unload(id)` och `image.clear_cache()` — frigör avkodade data. Pixlar som redan stämplats på den aktuella sidan finns kvar tills sidan rensas eller skriptet ritar om.
- Bild-API:t är inte tillgängligt för lösa skript eller för projekt med API-version 1.

## Penna

- `pen(color)` eller `pen(color, radius)` — ange färg (och valfri bredd 1..24).
- `thickness(n)` — ange penselradie.
- Färger: överallt där en färg accepteras — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — använd ett X11-färgnamn, t.ex. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, eller hexnotation `#f00` / `#FF0000` (3 eller 6 siffror, skiftlägesokänsligt). Uppslagningen är skiftlägesokänslig och ignorerar mellanslag, bindestreck och understreck. Den fullständiga tabellen finns i `assets/x11-colors.txt` (enda källan); sätt `CRAYON_COLORS=/path/to/file` för att använda en alternativ tabell med samma `R G B name`-form. I `.crayon`-filer måste namn med flera ord stå inom citattecken: `pen "light goldenrod yellow"`. Okända namn och felaktig hex ger ett Lua-fel med skriptplatsen och en kort ledtråd.

## Text

Text använder det inbäddade variabla typsnittet **Noto Sans Mono**. Koordinaterna är radrutans övre vänstra hörn (som `rectangle`), och terminalmarkören börjar på `(16, 16)`. Ett textanrop accepterar högst 10 000 tecken; längre strängar ger ett fel i stället för att blockera händelseloopen.

- `drawtext(text, attributes?, color?)` — terminalutskrift: ritar vid markören och går till nästa rad (som `println`). Använder den aktiva pennfärgen som standard. Med två argument behandlas en tabell eller ett känt stilnyckelord som attribut; allt annat behandlas som en färg.
- `text.print(text, opts?)` — ritar vid markören och går vidare horisontellt. Inbäddade radbrytningar går till nästa rad.
- `text.println(text?, opts?)` — skriv ut (standard `""`) och gå sedan till nästa rad vid aktuell vänstermarginal.
- `text.draw(text, x, y, opts?)` — rita vid uttryckliga koordinater utan att flytta markören. Radbrytningar går nedåt.
- `text.at(x, y)` — flytta markören och ange vänstermarginalen för följande rader.
- `text.newline(n?)` — flytta ned `n` rader (standard `1`) och tillbaka till marginalen.
- `text.pos()` — returnerar markörens `x, y`.
- `text.attributes(opts)` — slå samman bestående standardvärden, inklusive `color`.
- `text.reset()` — återställ standardattribut/färg och nollställ markören.
- `text.measure(text, opts?)` — returnerar `width, height` i pixlar.

Tabell med alternativ:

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

Stilnyckelsträngar: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (vikt 900), `condensed`, `expanded`, `underline`. Flera kan kombineras i en sträng, t.ex. `"bold italic"`. Eftersom `black` är ett stilnyckelord skriver du `#000000` när du menar färgen i en annars tvetydig `drawtext` med två argument. De lokaliserade aliasen för svart vikt (svensk `svart`, norsk `svart`, fransk `noir`, spansk `negra`, italiensk `nerissimo`, tysk `schwarz`, rysk `чёрный`) följer samma regel.

Färgprioritet: en `color` i alternativtabellen, sedan en uttrycklig positionsfärg, sedan en bestående `text.attributes{ color = ... }`, sedan den aktiva pennfärgen.

`clear()` nollställer markören till marginalen men behåller textattributen; `canvas.reset()` och `text.reset()` återställer standardvärdena.

## Sidor (flipbok)

- `flipon(fps)` — aktivera dubbelbuffrat flipboksläge.
- `flip()` — byt buffertar och vänta till nästa bild.
- `flipoff()` — inaktivera flipboksläget.

## Tid och timers (API-version 2)

- `time()` — sekunder aktiv körtid sedan den här körningen startade. Klockan stannar medan fönstret är pausat eller utan fokus (om inte bakgrundsfönster är på), så den hoppar aldrig efter en paus.
- `wait(seconds)` — pausar det körande skriptet i så många sekunder aktiv tid. `wait(0)` fortsätter vid nästa varv. Bara det körande skriptet får vänta; meny- och timer-callbacks får inte.
- `timers.after(delay, fn)` — kör `fn` en gång efter `delay` aktiva sekunder. Returnerar ett timer-id.
- `timers.every(interval, fn[, options])` — kör `fn` varje `interval` aktiva sekunder. Returnerar ett id. `options.immediate` utlöses direkt; `options.count` stoppar efter så många körningar.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — styr en timer; var och en returnerar `true` om id:t fortfarande levde.
- `timers.remaining(id)` — aktiva sekunder till nästa utlösning, eller `nil`.
- `timers.clear()` — avbryter alla timers.

Timer-callbacks körs mellan bildrutor i Luas huvudtillstånd, som meny-callbacks: de får rita och ändra timers men inte anropa `wait()`. Ett pausat projekt utlöser inte sena callbacks i en skur. `timers.*` finns bara i Lua, eftersom `.crayon` inte har objektsyntax.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Duk

- `canvas.speed(n)` — takt 0..10 (0 omedelbart, standard 6).
- `canvas.reset(w, h)` — ändra storlek/rensa alla sidor. Varje dimension måste vara `1..4096`; större värden ger ett fel i stället för att allokera en obegränsad duk.
- `canvas.w()`, `canvas.h()` — aktuell storlek.

## Inmatning

- `key(name)` — sant medan den hålls nedtryckt.
- `keydown(name)` — sant i steget då den trycks ned.
- `keyup(name)` — sant i steget då den släpps.
- `mouse()` — returnerar `x, y` i dukkoordinater.
- `mouse.window()` — returnerar `x, y` i fönsterpixlar.
- `mousedown(btn)` — sant medan den hålls nedtryckt (`left`, `right`, `middle`).
- `mouseclick(btn)` — sant i steget då det klickas.
- `cursor(name)` — väljer muspekaren (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` återställer `default`; `none` döljer den. **Kräver API version 2.**

Tangentnamn: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC är reserverat för sidvändningen och levereras inte till skript.

## Fönster och skärm

- `window.width()`, `window.height()` — klientområde i **fysiska pixlar**.
- `window.scale()` — DPI-skalningsfaktor (till exempel `2.0` på en Retina-skärm).
- `window.focused()` — sant medan ritfönstret har tangentbordsfokus.
- `screen.width()`, `screen.height()` — primärskärmens storlek i **logiska punkter**.
- `canvas.w()`, `canvas.h()` — dukupplösning i pixlar; den kan skilja sig från fönsterstorleken eftersom duken skalas för att passa.

## Inställningar

Varje skript får en bestående TOML-fil på `~/Library/Application Support/Crayon/settings/<hash>.toml`, där hashen härleds från den normaliserade skriptsökvägen. Det namnlösa/redigerarskriptet använder kontexten `<console>`. Om du flyttar eller byter namn på ett skript börjar en ny inställningsfil.

- `setting()` — returnerar en sorterad matris med nycklar på översta nivån.
- `setting(key)` — returnerar värdet, eller `nil` när nyckeln saknas.
- `setting(key, value)` — sparar värdet; att skicka `nil` tar bort nyckeln.

Värden kan vara booleska, ändliga tal, strängar och nästlade tabeller (maps eller 1..n-matriser). Funktioner, userdata, trådar, cykliska tabeller och NaN/Infinity avvisas med ett fel.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` är en platt global funktion, så den fungerar även i `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Inställningsfilen är användarredigerbar TOML. En felaktig fil rapporteras vid start, och skriptet börjar med tomma inställningar; när en inställning sedan skrivs skrivs filen om i normaliserad TOML-form (kommentarer bevaras inte).

### Appinställningar (macOS)

**Crayon > Inställningar…** (Cmd+,) öppnar en inbyggd panel som sparas vid varje ändring, utan OK/Avbryt-knappar. Inställningarna gäller hela appen (inte per skript) och ligger i `~/Library/Application Support/Crayon/preferences.toml`:

- **Papper** väljer standardtexturen. Internt och på kommandoraden förblir den ljusa standarden `subtle`; **Pergament** är `parchment` och **Vit** är `none`. En uttrycklig `--paper`-flagga åsidosätter det sparade värdet bara för den körningen.
- **Handkontroll** väljer **Valfri handkontroll** (den första anslutna kontrollen) eller en bestämd modell. Om den är otillgänglig använder Crayon den första anslutna kontrollen.
- **Ljudutgång** väljer systemstandarden eller en namngiven enhet. En saknad enhet faller tillbaka till standarden med ett meddelande; musik som spelas startar om på den nya enheten.
- **Textstorlek i redigeraren** skalar alla redigerare (Liten, Medel, Stor).
- **Fortsätt köra utan fokus** låter alla fönster köra så länge Crayon är den aktiva appen. När den är av körs bara det fokuserade fönstret, och ljud i icke-fokuserade fönster stoppas.
- **Musik** och **Ljudeffekter** är huvudvolymer (0–100 %) som multipliceras med varje skripts egna `music.volume`/`sound`-volymer.

Ändringar gäller omedelbart för alla öppna fönster, och nya fönster ärver dem.

## Språk

- `language()` — returnerar gränssnittets språkkod (`"en"`, `"fr"`, `"de"`, …) från inställningarna eller `--locale`, inte operativsystemets språk eller projektets manifestordförråd. **Kräver API version 2.**

## Meny (endast Lua)

`menu` bygger inbyggda menyer. Skriptmenyer lever på **runner**-sidan av arket: redigerarens menyrad visar Arkiv och Hjälp, och när du vänder till teckningen ersätts de av skriptets menyer (Crayon-appmenyn finns kvar). När du vänder tillbaka till redigeraren återställs Arkiv och Hjälp.

Den är med avsikt **inte** en del av `.crayon`: det språket har inga objekt eller medlemsåtkomst. Menyer tillhör det körande skriptet; på macOS behålls standardappmenyn (Om/Dölj/Avsluta, inklusive Cmd+Q) tillsammans med skriptmenyerna. Menyraden skapas först vid det första `menu.add`, så skript som aldrig använder API:et behåller plattformens standard.

Konstruktörer returnerar heltals-**handtag**. Skicka tillbaka handtagen för att ändra eller ta bort poster.

- `menu.add(title)` — lägg till en meny på översta nivån; returnerar ett handtag.
- `menu.add(title, items)` — samma sak, lägg sedan till varje post i `items`-matrisen.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — lägg till en nästlad meny under ett menyhandtag.
- `menu.item(parent, label, opts?)` — lägg till ett element i ett menyhandtag.
- `menu.separator(parent)` — lägg till en avdelare.
- `menu.remove(handle)` — ta bort en post. Att ta bort en meny tar även bort dess underordnade element och deras Lua-återanrop.
- `menu.clear()` — ta bort alla skriptskapade menyer och element.
- `menu.set_enabled(handle, enabled)` — aktivera eller inaktivera en meny/ett element.
- `menu.set_checked(handle, checked)` — ange tillståndet för ett kryssruteelement.
- `menu.set_label(handle, text)` — ändra etiketten för en meny eller ett element.

`opts`-tabellen för `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

En `items`-matris kan innehålla:

- en sträng: en elementetikett (`"-"` eller `"---"` lägger till en avdelare),
- en tabell med `label` (eller `text`, eller `[1]`) plus eventuella `opts`-fält,
- en tabell med `separator = true`.

Kryssruteelement växlar inbyggt när de klickas; återanropet kan anropa `menu.set_checked(handle, value)` för att spara tillståndet uttryckligen:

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

Acceleratorer använder `muda`s syntax: modifierare först, sedan en tangent, till exempel `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` är Command på macOS och Control på andra håll). Ogiltig syntax ger ett Lua-fel. Aktivering av acceleratorer är inbyggd på macOS; på Windows beror den på att applikationens meddelandeloop översätter acceleratorerna, vilket winit inte gör för närvarande, så behandla strängen där som en visad genvägstips.

Återanrop körs från huvudloopen, utanför rendering och utanför inbyggd menyspårning, så de kan rita, ändra duken eller lägga till/ta bort menyer (inklusive sin egen post). `canvas.reset(w, h)` anropar också `menu.clear()`, eftersom det startar en ny scen.

På Linux/BSD bygger Crayon `muda` utan GTK; menyanrop accepteras men har ingen synlig effekt.

## Filsökvägar

Fem anrop tar en filsökväg: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` och sökvägsformen av `playsound(id or path)`. En absolut sökväg används precis som den skrivs. En relativ sökväg löses mot mappen för skriptet som körs — mappen som innehåller skriptfilen — och inte mot Crayons aktuella arbetskatalog. Sammanslagningen är rent lexikalisk: Crayon expanderar inte `~`, normaliserar inte `..`, kontrollerar inte om filen finns och begränsar inte åtkomsten till en sandlåda.

En skriptmapp finns när skriptet har en fil: en som angavs på kommandoraden, öppnades från Finder eller med `open`, eller öppnades eller sparades i editorn. Crayon kanoniserar skriptsökvägen när den kan (annars behålls sökvägen som skriven), så ett symboliskt länkat skript löses från mappen för den riktiga filen. Ett dokument utan namn och standardinmatning (stdin) har ingen skriptfil, så relativa sökvägar förblir som skrivna och operativsystemet löser dem mot processens arbetskatalog, som beror på hur Crayon startades (en start från Finder eller Dock använder vanligtvis `/`). Spara som ger en namnlös buffert en sökväg, så senare körningar löses bredvid den sparade filen. Inställningsfilen per skript i `~/Library/Application Support/Crayon/settings/<hash>.toml` har inget med sökvägslösning att göra och ändras inte.

`.crayon`-skript har ingen `io`, `os`, `package`, `load`, `loadfile`, `dofile` eller `require`; `savepng`, `playmusic` och `playsound` är deras enda åtkomst till filsystemet, och de följer reglerna ovan. `.lua`-skript får de riktiga globalerna. `dofile` och `loadfile` är inpackade för att lösa relativa namn som de fem anropen ovan. `package.path` får prefixet `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, så `require` letar bredvid skriptet innan den faller tillbaka på den arbetskatalogrelativa `./?.lua` och systemvägarna; `package.cpath` är orörd. De övriga kärnfunktionerna — `io.open`, `io.lines`, `os.remove`, `os.rename` och resten av `io` och `os` — justeras inte och förblir relativa till processens arbetskatalog.

Till exempel öppnar `music.load("sounds/theme.mid")` i `/Users/me/art/game.lua` filen `/Users/me/art/sounds/theme.mid`; samma anrop från en namnlös buffert eller standardinmatning öppnar `sounds/theme.mid` relativt processens arbetskatalog. Använd en absolut sökväg när resultatet inte får bero på hur skriptet startades.

## Musik (MIDI via SoundFont)

- `music.load(path)` — ladda en `.mid`-sång. Relativa sökvägar löses bredvid skriptet; se avsnittet Filsökvägar.
- `music.play()` — starta uppspelningen.
- `music.pause()` — pausa uppspelningen.
- `music.stop()` — stoppa uppspelningen.
- `music.loop(enabled)` — slå på/av looping.
- `music.tempo(n)` — ange tempomultiplikator.
- `music.volume(v)` — ange volym från `0` till `2` (standard `0.7`); värden utanför intervallet begränsas. Huvudvolymen för musik i Inställningar skalar resultatet.
- `music.playing()` — sant medan den spelar.

Musik pausas automatiskt när fönstret tappar fokus (med ”Fortsätt köra utan fokus” av) eller när Crayon avaktiveras, och återupptas från samma position när fokus återkommer. En uttrycklig `music.pause()` förblir pausad. Med den inställningen av stoppas fortfarande ljudet från föregående fönster när fokus flyttas mellan två dokumentfönster, i stället för att återupptas, och ljudeffekter stoppas när musiken pausas på detta sätt. Om ingen ljudutgångsenhet kan öppnas lyckas `music.load` och `music.play` ändå tyst; `music.playing()` förblir då falsk.

## Ljud (samplingar och röster)

- `sound.load(path)` — ladda ett ljud; returnerar ett id. Relativa sökvägar löses bredvid skriptet; se avsnittet Filsökvägar.
- `sound.play(id, opts?)` — spela en gång. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — starta en röst; returnerar röst-id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — justera tonhöjden för en pågående röst.
- `sound.volume(voice_id, vol)` — justera volymen för en pågående röst.
- `sound.stop(voice_id?)` — stoppa en röst, eller alla röster om det utelämnas.

## Bekvämligheter (barnvänliga)

- `playmusic(path)` — ladda och spela en musikfil. Relativa sökvägar löses bredvid skriptet; se avsnittet Filsökvägar.
- `playsound(id or path)` — spela ett ljud-id eller ladda+spela en fil. När en sökväg anges löses den bredvid skriptet; se avsnittet Filsökvägar.
- `playnote(note, duration?, volume?, attack?, release?)` — spela en not (tal i Hz eller namn som "C4"); standardlängd 0,3 s, standardvolym 1,0 (0–1). API-version 2 lägger till de valfria enveloptiderna `attack` och `release` i sekunder: noten tonar in under `attack` och ut under de sista `release` sekunderna och håller full volym däremellan. `attack` är 0,01 s som standard och `release` resten av noten. Att ange någon av dem i version 1 är ett fel.

## Handkontroll

- `gp(name)` — sant medan den hålls nedtryckt. Knappar: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — sant i steget då den trycks ned.
- `gpup(name)` — sant i steget då den släpps.
- `gpaxis(name)` — axelvärde i -1..1. Axlar: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — sant när en handkontroll är ansluten.

Utlösare kan komma som knappar (`lt`/`rt`) eller som axlar beroende på kontroll och plattform; att kontrollera båda är det portabla valet.

## Utdata

- `savepng(path)` — spara aktuell sida som PNG. Fångar bufferten som aktivt ritas; anropa efter att en sida är färdig och före `flip()`. Relativa sökvägar löses bredvid skriptet; se avsnittet Filsökvägar.
- `fps(n)` — ange bildfrekvens för flipboken.
- `help(topic)` — visa hjälp. Skriver bara platta `.crayon`-ämnen; kommandoradskörningar skriver till terminalen, medan fönstret inte visar vanlig utdata. Enbart Lua-ämnen (`menu`, `music`, `sound`, `window`, `text`, `reset`) rapporteras som fel.
