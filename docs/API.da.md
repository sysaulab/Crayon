# Crayon-API-reference

Lua-globale funktioner, som er tilgængelige for scripts, der køres af Crayon. Scripts kan være `.lua`-filer eller `.crayon`-filer (se `CRAYONLANG.md`). På macOS findes denne reference også under **Hjælp > Lua-API-reference**.

## Editoren og sidevendingen

Hvert dokument lever i sit eget vindue, og hvert vindue er et ark papir. Forsiden er tegningen; bagsiden er en editor til det vindues script. ESC vender siden omkring dens lodrette midte med lidt perspektiv. Når du forlader editoren ved at trykke på ESC, køres bufferen på en frisk side, så du ser resultatet på forsiden.

- Et script, der gives på kommandolinjen, kører straks og starter med tegnesiden opad. Editoren beholder dets kilde.
- Uden et script starter Crayon ét vindue på editorens bagside med et lille startprogram.
- Ny Crayon, Ny Lua, Åbn… og Finder-/`open`-dokumenter åbner hver et nyt vindue; hvis en fil allerede er åben, fokuseres dens vindue i stedet.
- Kun det fokuserede vindue kører Lua, animerer, afspiller lyd og blinker med markøren. Vinduer uden fokus fryser på deres sidste billede, og deres lyd stopper; de fortsætter, når de får fokus. Script-oprettede menuer følger det fokuserede vindue. Indstillingen **Kør videre uden fokus** lader i stedet alle vinduer køre, mens Crayon er den aktive app (input og menuer forbliver fokuserede).
- **Crayon > Indstillinger…** (Cmd+,) åbner et indbygget panel, der gemmer automatisk: papirtekstur, gamepad, lydudgang, tekststørrelse i editoren, adfærd for vinduer i baggrunden og mastervolumen for musik/lydeffekter. Ændringer gælder straks for alle åbne vinduer og gemmes i `~/Library/Application Support/Crayon/preferences.toml`. Standardpapiret hedder **Papir** i Indstillinger, men gemmes som `subtle`; `--paper` tilsidesætter det gemte valg for en enkelt start.
- Hvert vindue har sin egen editor (linjenumre, syntaksfarver, markering, fortryd/gentag, markør) og sine egne indstillinger. Editoren redigerer én fil ad gangen; der er ingen faner.
- Gem/Gem som gælder for det fokuserede vindue. Luk vindue tilbyder at gemme det vindues ændringer og lukker det derefter. På macOS fortsætter appen uden vinduer (Dock/Ny/Åbn åbner et igen); andre platforme afslutter med det sidste vindue. Afslut spørger for hvert ændret vindue og afbryder ved Annuller.
- Når en kørsel mislykkes, vender det pågældende vindue tilbage til sin editor, og den fejlende kildelinje farves; forklaringen vises i et panel i fuld størrelse direkte under linjen. Fejl uden en kildelinje vises i et panel nederst. Kompileringsfejl holder dig i editoren i stedet for at vende til en tom tegning.
- ESC er reserveret til sidevendingen og sendes ikke til scripts' `key("escape")`.

`print` og gyldig `help`-output vises ikke i editorvinduet; de udskrives kun til terminalen ved kommandolinjestart. Fejl med en kildelinje vises under den linje, og alle andre fejl vises i et panel nederst. `help` skriver den flade `.crayon`-reference; tabel-emner, der kun findes i Lua, som `menu`, `music`, `text.*` og `window`, rapporteres som fejl.

Editorens **Indsæt**-menu tilbyder en farvevælger og en søgbar X11-farvepalet (begge kun macOS) samt sprogkonstruktioner og API-uddrag til tegning/tekst. Uddrag følger dokumentets sprog og scriptets sprogindstilling, erstatter markeringen og fortrydes i ét trin.

## Manual

På macOS åbner **Hjælp > Crayon-manual** en rulbar Markdown-guide i sit eget vindue. Den introducerer programmering, forklarer `.crayon`-sproget med tabeller og eksempler og bygger en animeret scene med hus og familie. Manualvinduet kan lukkes med Cmd+W; dokumentvinduerne forbliver åbne.

## API-versionering og lokalisering


Version 1 bruger de nuværende navne (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) og de navngivne frontknapper på gamepaden (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); de gamle understregningsstavemåder og etbogstavs-knappenavnene er ikke aliaser. De dokumenterede aliaser `plot`/`rect`/`fullrect` er stadig en del af v1. Version 2 tilføjer kaldene `language()` og `cursor()`, kommandoerne `ellipse`/`fullellipse` (med de kun engelske aliaser `oval`/`fulloval`), `attack`/`release`-envelope-argumenterne til `playnote` og billed-API'en; i version 1 er disse navne ikke reserverede og kan bruges som almindelige identifikatorer.

Et hostet projekt kan erklære et ordforråd i tabellen `[localization.language]` i `manifest.toml`: kanonisk ord -> lokaliseret ord. Disse aliaser gælder for hvert script i projektet, er reserverede i variabelnavne og erstatter det engelske kanoniske ord for begrebet. Manifestets `locale`-felt er kun metadata. De indbyggede sprogfiler er appens UI-oversættelser og den kilde, editoren bruger til at foreslå ordforråd. Farver, nodenavne og markørnavne forbliver kanonisk engelsk. Den flade `.crayon`-hjælp og API-fejlene følger projektets ordforråd.

`.lua`-scripts i et projekt bruger manifestets API-version men forbliver kun engelske for kodeord. De beholder de rigtige globaler, pakket ind i en versionsbevidst proxy, der rapporterer fjernede API-navne og tilbageholder versionsstyrede kald (som `language()` eller `image` før version 2).

Indbyggede UI-sprog er `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` og `ko`. Lokaliserede `.crayon`-scripts udsender stadig kanonisk Lua, så API-tabellerne og Lua-adfærden ændres ikke.

`.crayon`-variabelnavne må bruge ikke-ASCII-tegn (for eksempel kyrillisk `счёт`). Transpileren erstatter dem med stabile interne `_cz_…`-navne og gendanner den oprindelige stavemåde i fejlmeddelelser; ASCII-navne og `.lua`-scripts er uændrede.

Appens UI-sprog følger macOS' systemsprog og kan vælges i Indstillinger (**Sprog**) eller tilsidesættes for en start med `--locale fr`. Nye projekter bruger appens sprog til at generere et lokaliseret startprogram og matchende manifest-aliaser. Sprogfilerne er indbyggede og kan udvides eller tilsidesættes i `~/Library/Application Support/Crayon/locales/*.toml`; se [LOCALIZATION.md](LOCALIZATION.md).

## Fejl

API-fejl rapporteres med scriptets linje, funktionen, argumentet og det, der blev forventet:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Indstillinger er strenge: boolske værdier kræver `true` eller `false`, tal kræver et tal, og ukendte indstillingsnavne eller -værdier rapporteres i stedet for stiltiende at ignoreres.

## Tegning

Tegnekoordinater og radier skal være endelige og inden for ±1e9. Segmenter og fyldte former klippes til lærredet, så store værdier ikke kan blokere appen; de tegner simpelthen den synlige del.

- `line(x1, y1, x2, y2[, color])` — lige linje med den aktuelle pen.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — bue. 0° er til højre, 90° nedad.
- `circle(cx, cy, r[, color])` — cirkelkontur.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — ellipsekontur, med vandret radius `rx` og lodret radius `ry`. `oval` er et engelsk alias (API-version 2).
- `rectangle(x, y, w, h[, color])` — rektangelkontur.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — lukket polygonkontur gennem punkterne; på hinanden følgende punkter forbindes, og det sidste forbindes tilbage til det første. Kræver mindst 3 `(x, y)`-par og et lige antal argumenter.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — fyldt polygon efter even-odd-reglen. Fylder faste stræk (som `fullrectangle`) i stedet for den svage crayonpensel, så store former forbliver uigennemsigtige og billige. Kræver mindst 3 `(x, y)`-par. `color` er valgfri og accepterer ethvert farvenavn eller hex-værdi; den bruger som standard den aktive penfarve.
- `fullrectangle(x, y, w, h[, color])` — fast rektangel.
- `fullcircle(cx, cy, r[, color])` — fyldt cirkel. `color` er valgfri og accepterer ethvert farvenavn eller hex-værdi.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — fyldt ellipse, med vandret radius `rx` og lodret radius `ry`. `fulloval` er et engelsk alias (API-version 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — fyldt sektor. `color` er valgfri og accepterer ethvert farvenavn eller hex-værdi.
- `dot(x, y, color?)` — en fast prik med standard-crayonopacitet (85%), med den aktuelle penbredde. `color` er valgfri.
- `plot(x, y, color?)` — alias for `dot` (beholdt for kompatibilitet).
- `blot(x, y[, color])` — ét svagt penselstempel med den aktuelle pen. Gentag det for at bygge dine egne teksturerede strøg; `line`, `circle` og `arc` er bygget af sekvenser af disse. (Dette var `plot`s gamle adfærd.)
- `floodfill(x, y[, color])` — udfyld sammenhængende område.
- `clear([color])` — ryd den aktuelle side, eventuelt med en farve.

## Billeder (API-version 2, kun hosted-projekter)

Billeder er lokale filer i et `.crapp`-projekt. De sammensættes i crayon-lærredet ved tegnekaldet, så de blandes med linjer, fyld og tekst i kildeorden; derefter multipliceres papirteksturen over hele siden. Understøttede formater er PNG, JPEG, GIF (første billede), BMP og WebP. Stier løses i forhold til indgangsfilens mappe og derefter projektroden og skal blive i projektets kørselscache. Manglende, beskadigede, ikke-understøttede eller for store billeder tegner en uigennemsigtig sort boks med et rødt X og rapporterer én fejl uden at stoppe scriptet. Afkodningen sker i baggrunden: at tegne et billede, der endnu ikke er klar, er gennemsigtigt, og billedet vises næste gang, scriptet tegner det. Standardstemplet er let gennemskinneligt med en alfablødning på én pixel, så det underliggende crayon-arbejde forbliver svagt synligt; `stamp` tilsidesætter det.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — den flade `.crayon`- og Lua-global. `w` eller `h` må være `nil`: én `nil` bevarer billedformatet, begge `nil` bruger den naturlige størrelse.
- `image.load(path)` — returnerer et heltalshandle, dedupliceret efter opløst sti. Blokerer aldrig; en dårlig sti bliver en `"error"`-post.
- `image.status(id_or_path)` — returnerer `"loading"`, `"ready"` eller `"error"`.
- `image.size(id)` — naturlig bredde og højde, eller `nil, nil` indtil den er klar.
- `image.draw(id, x, y, opts?)` — valgmuligheder: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (grader, med uret), `ox`/`oy` (normaliseret pivot, standard 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multiplicerer RGB) og `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — eksplicit destinationsrektangel.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — kildens delrektangel; destinationen bruger som standard kildens størrelse.
- `image.unload(id)` og `image.clear_cache()` — frigør afkodede data. Pixels, der allerede er stemplet på den aktuelle side, bliver, indtil siden ryddes, eller scriptet tegner igen.
- Billed-API'en er ikke tilgængelig for løse scripts eller for projekter med API-version 1.

## Pen

- `pen(color)` eller `pen(color, radius)` — sæt farve (og valgfri bredde 1..24).
- `thickness(n)` — sæt penselradius.
- Farver: overalt hvor en farve accepteres — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — brug ethvert X11-farvenavn, f.eks. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, eller hex-notation `#f00` / `#FF0000` (3 eller 6 cifre, uden forskel på store og små bogstaver). Opslag er uden forskel på store og små bogstaver og ignorerer mellemrum, bindestreger og understregninger. Den komplette tabel findes i `assets/x11-colors.txt` (den eneste sandhedskilde); sæt `CRAYON_COLORS=/path/to/file` for at bruge en alternativ tabel med samme form `R G B name`. I `.crayon`-filer skal navne med flere ord stå i anførselstegn: `pen "light goldenrod yellow"`. Ukendte navne og forkert hex udløser en Lua-fejl med scriptets placering og et kort hint.

## Tekst

Tekst bruger den indbyggede **Noto Sans Mono**-variabelfont. Koordinater er øverste venstre hjørne af linjeboksen (som `rectangle`), og terminalmarkøren starter ved `(16, 16)`. Et enkelt tekstkald accepterer højst 10.000 tegn; længere strenge udløser en fejl i stedet for at blokere hændelsesløkken.

- `drawtext(text, attributes?, color?)` — terminal-lignende udskrift: tegner ved markøren og går videre til næste linje (som `println`). Bruger som standard den aktive penfarve. Med to argumenter behandles en tabel eller et genkendt stilnøgleord som attributter; alt andet behandles som en farve.
- `text.print(text, opts?)` — tegn ved markøren og flyt vandret frem. Indlejrede linjeskift går videre til næste linje.
- `text.println(text?, opts?)` — udskriv (standard `""`), og flyt derefter til næste linje ved den aktuelle venstre margen.
- `text.draw(text, x, y, opts?)` — tegn ved eksplicitte koordinater uden at flytte markøren. Linjeskift går nedad.
- `text.at(x, y)` — flyt markøren og sæt venstre margen for følgende linjer.
- `text.newline(n?)` — flyt `n` linjer ned (standard `1`) og tilbage til margenen.
- `text.pos()` — returnerer markørens `x, y`.
- `text.attributes(opts)` — flet vedvarende standardværdier, inklusive `color`.
- `text.reset()` — gendan standardattributter/-farve og nulstil markøren.
- `text.measure(text, opts?)` — returnerer `width, height` i pixels.

Indstillingstabel:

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

Stilnøgleord som strenge: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (vægt 900), `condensed`, `expanded`, `underline`. Flere kan kombineres i én streng, f.eks. `"bold italic"`. Fordi `black` er et stilnøgleord, skal du skrive `#000000`, når du mener farven i en ellers tvetydig `skrivtekst` med to argumenter. De lokaliserede aliaser for den sorte vægt (dansk `sort`, fransk `noir`, spansk `negra`, italiensk `nerissimo`, tysk `schwarz`, russisk `чёрный`) følger samme regel.

Farveprioritet: en `color` i indstillingstabellen, derefter en eksplicit positionsfarve, derefter en vedvarende `text.attributes{ color = ... }`, derefter den aktive penfarve.

`clear()` nulstiller markøren til margenen, men bevarer tekstattributter; `canvas.reset()` og `text.reset()` gendanner standardværdierne.

## Sider (flipbog)

- `flipon(fps)` — aktivér dobbeltbufferet flipbogstilstand.
- `flip()` — skift buffere og vent til næste billede.
- `flipoff()` — deaktivér flipbogstilstand.

## Tid og timere (API-version 2)

- `time()` — sekunder aktiv køretid siden denne kørsel startede. Uret stopper, mens vinduet er sat på pause eller ikke har fokus (medmindre baggrundsvinduer er slået til), så det springer aldrig efter en pause.
- `wait(seconds)` — sætter det kørende script på pause i så mange sekunder aktiv tid. `wait(0)` fortsætter ved næste runde. Kun det kørende script må vente; menu- og timer-callbacks må ikke.
- `timers.after(delay, fn)` — kører `fn` én gang efter `delay` aktive sekunder. Returnerer et timer-id.
- `timers.every(interval, fn[, options])` — kører `fn` hvert `interval` aktive sekund. Returnerer et id. `options.immediate` udløses med det samme; `options.count` stopper efter så mange kørsler.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — styrer en timer; hver returnerer `true`, hvis id'et stadig var aktivt.
- `timers.remaining(id)` — aktive sekunder til næste udløsning, eller `nil`.
- `timers.clear()` — annullerer alle timere.

Timer-callbacks kører mellem billeder i Luas hovedtilstand, som menu-callbacks: de må tegne og ændre timere, men ikke kalde `wait()`. Et projekt på pause udløser ikke sene callbacks i en byge. `timers.*` findes kun i Lua, fordi `.crayon` ikke har objektsyntaks.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Lærred

- `canvas.speed(n)` — tempo 0..10 (0 øjeblikkeligt, standard 6).
- `canvas.reset(w, h)` — ændr størrelse/ryd alle sider. Hver dimension skal være `1..4096`; større værdier udløser en fejl i stedet for at allokere et ubegrænset lærred.
- `canvas.w()`, `canvas.h()` — aktuel størrelse.

## Input

- `key(name)` — sand, mens den holdes nede.
- `keydown(name)` — sand i det trin, den trykkes ned.
- `keyup(name)` — sand i det trin, den slippes.
- `mouse()` — returnerer `x, y` i lærredskoordinater.
- `mouse.window()` — returnerer `x, y` i vinduespixels.
- `mousedown(btn)` — sand, mens den holdes nede (`left`, `right`, `middle`).
- `mouseclick(btn)` — sand i det trin, der klikkes.
- `cursor(name)` — vælger musemarkøren (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` gendanner `default`; `none` skjuler den. **Kræver API version 2.**

Tastenavne: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC er reserveret til at vende siden og sendes ikke til scripts.

## Vindue og skærm

- `window.width()`, `window.height()` — klientområde i **fysiske pixels**.
- `window.scale()` — DPI-skaleringsfaktor (for eksempel `2.0` på en Retina-skærm).
- `window.focused()` — sand, mens tegnevinduet har tastaturfokus.
- `screen.width()`, `screen.height()` — primærskærmens størrelse i **logiske punkter**.
- `canvas.w()`, `canvas.h()` — lærredsopløsning i pixels; den kan afvige fra vinduesstørrelsen, fordi lærredet skaleres for at passe.

## Indstillinger

Ethvert script får en vedvarende TOML-fil ved `~/Library/Application Support/Crayon/settings/<hash>.toml`, hvor hashen er udledt af den normaliserede scriptsti. Scriptet uden titel/editoren bruger konteksten `<console>`. Flytning eller omdøbning af et script starter en ny indstillingsfil.

- `setting()` — returnerer et sorteret array af topniveau-nøgler.
- `setting(key)` — returnerer værdien eller `nil`, når nøglen mangler.
- `setting(key, value)` — gemmer værdien; hvis du sender `nil`, fjernes nøglen.

Værdier kan være boolske værdier, endelige tal, strenge og indlejrede tabeller (maps eller 1..n-arrays). Funktioner, userdata, tråde, cykliske tabeller og NaN/Infinity afvises med en fejl.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` er en flad global funktion, så den virker også i `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Indstillingsfilen er TOML, som brugeren kan redigere. En forkert fil rapporteres ved start, og scriptet begynder med tomme indstillinger; når en indstilling skrives, omskrives filen i normaliseret TOML-form (kommentarer bevares ikke).

### Appindstillinger (macOS)

**Crayon > Indstillinger…** (Cmd+,) åbner ét indbygget panel, der gemmer ved hver ændring, uden OK/Annuller-knapper. Indstillingerne gælder for hele appen (ikke pr. script) og ligger i `~/Library/Application Support/Crayon/preferences.toml`:

- **Papir** vælger standardteksturen. Internt og på kommandolinjen forbliver den lyse standard `subtle`; **Pergament** er `parchment` og **Hvidt** er `none`. Et eksplicit `--paper`-flag tilsidesætter den gemte værdi kun for den start.
- **Gamepad** vælger **Enhver gamepad** (den første tilsluttede controller) eller en bestemt model. Hvis den ikke er tilgængelig, bruger Crayon den første tilsluttede controller.
- **Lydudgang** vælger systemstandarden eller en navngiven enhed. En manglende enhed falder tilbage til standarden med en meddelelse; musik afspilles igen på den nye enhed.
- **Tekststørrelse** skalerer hver editor (Lille, Mellem, Stor).
- **Kør videre uden fokus** holder alle vinduer kørende, mens Crayon er den aktive app. Når den er slået fra, kører kun det fokuserede vindue, og lyd i vinduer uden fokus stopper.
- **Musik** og **Lydeffekter** er mastervolumen (0–100 %), som ganges med hvert scripts egne `music.volume`/`sound`-volumen.

Ændringer gælder straks for alle åbne vinduer, og nye vinduer arver dem.

## Sprog

- `language()` — returnerer brugerfladens sprogkode (`"en"`, `"fr"`, `"de"`, …) fra indstillingerne eller `--locale`, ikke operativsystemets sprog eller projektets manifestordforråd. **Kræver API version 2.**

## Menu (kun Lua)

`menu` bygger indbyggede menuer. Scriptmenuer lever på **runner**-siden af arket: editorens menulinje viser Filer og Hjælp, og når du vender til tegningen, erstattes de af scriptets menuer (Crayon-appmenuen forbliver tilgængelig). Når du vender tilbage til editoren, gendannes Filer og Hjælp.

Det er med vilje **ikke** en del af `.crayon`: dette sprog har ingen objekter eller medlemsadgang. Menuer tilhører det kørende script; på macOS bevares standardappmenuen (Om/Skjul/Afslut, inklusive Cmd+Q) sammen med scriptmenuerne. Menulinjen oprettes dovent ved det første `menu.add`, så scripts, der aldrig bruger API'et, beholder platformens standard.

Konstruktører returnerer heltals-**håndtag**. Send håndtagene tilbage for at ændre eller fjerne poster.

- `menu.add(title)` — tilføj en topniveau-menu; returnerer et håndtag.
- `menu.add(title, items)` — det samme, og tilføj derefter hver post i `items`-arrayet.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — tilføj en indlejret menu under et menuhåndtag.
- `menu.item(parent, label, opts?)` — tilføj en post til et menuhåndtag.
- `menu.separator(parent)` — tilføj en skillelinje.
- `menu.remove(handle)` — fjern én post. Fjernelse af en menu fjerner også dens efterkommere og dropper deres Lua-callbacks.
- `menu.clear()` — fjern alle script-oprettede menuer og poster.
- `menu.set_enabled(handle, enabled)` — aktivér eller deaktivér en menu/post.
- `menu.set_checked(handle, checked)` — sæt tilstanden for en afkrydsningspost.
- `menu.set_label(handle, text)` — ændr en menu- eller postetikette.

`opts`-tabellen for `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Et `items`-array kan indeholde:

- en streng: en postetikette (`"-"` eller `"---"` tilføjer en skillelinje),
- en tabel med `label` (eller `text` eller `[1]`) plus eventuelle `opts`-felter,
- en tabel med `separator = true`.

Afkrydsningsposter skifter nativt, når de klikkes; callbacken kan kalde `menu.set_checked(handle, value)` for at gemme tilstanden eksplicit:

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

Acceleratorer bruger `muda`s syntaks: først modifikatorer, derefter én tast, for eksempel `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` er Command på macOS og Control andre steder). Ugyldig syntaks udløser en Lua-fejl. Acceleratoraktivering er nativ på macOS; på Windows afhænger den af, at applikationens meddelelsesløkke oversætter acceleratorer, hvilket winit ikke gør i øjeblikket, så behandl strengen der som et vist genvejstip.

Callbacks kører fra hovedløkken, uden for rendering og uden for nativ menutracking, så de kan tegne, ændre lærredet eller tilføje/fjerne menuer (inklusive deres egen post). `canvas.reset(w, h)` kalder også `menu.clear()`, fordi det starter en ny scene.

På Linux/BSD bygger Crayon `muda` uden GTK; menu-kald accepteres, men har ingen synlig effekt.

## Filstier

Fem kald tager en filsti: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` og stiformen i `playsound(id or path)`. En absolut sti bruges præcis som skrevet. En relativ sti løses i forhold til mappen for det kørende script — mappen, der indeholder scriptfilen — og ikke i forhold til Crayons aktuelle arbejdsmappe. Sammenføjningen er rent leksikalsk: Crayon udvider ikke `~`, normaliserer ikke `..`, kontrollerer ikke, om filen findes, og begrænser ikke adgangen til en sandkasse.

Der findes en scriptmappe, når scriptet har en fil: en, der er angivet på kommandolinjen, åbnet fra Finder eller med `open`, eller åbnet eller gemt i editoren. Crayon kanoniserer scriptstien, når den kan (ellers bevares stien som skrevet), så et symbolsk linket script løses fra mappen med den rigtige fil. Et dokument uden navn og standardinput (stdin) har ingen scriptfil, så relative stier forbliver som skrevet, og operativsystemet løser dem i forhold til processens arbejdsmappe, som afhænger af, hvordan Crayon blev startet (en start fra Finder eller Dock bruger normalt `/`). Gem som giver en navnløs buffer en sti, så senere kørsler løses ved siden af den gemte fil. Indstillingsfilen pr. script i `~/Library/Application Support/Crayon/settings/<hash>.toml` har intet med stiøsning at gøre og ændres ikke.

`.crayon`-scripts har ingen `io`, `os`, `package`, `load`, `loadfile`, `dofile` eller `require`; `savepng`, `playmusic` og `playsound` er deres eneste adgang til filsystemet, og de følger reglerne ovenfor. `.lua`-scripts får de rigtige globale variabler. `dofile` og `loadfile` er pakket ind for at løse relative navne som de fem kald ovenfor. `package.path` får præfikset `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, så `require` leder ved siden af scriptet, før den falder tilbage på den arbejdsmapperelative `./?.lua` og systemstierne; `package.cpath` er urørt. De øvrige kernefunktioner — `io.open`, `io.lines`, `os.remove`, `os.rename` og resten af `io` og `os` — justeres ikke og forbliver relative til processens arbejdsmappe.

For eksempel åbner `music.load("sounds/theme.mid")` i `/Users/me/art/game.lua` filen `/Users/me/art/sounds/theme.mid`; det samme kald fra en navnløs buffer eller standardinput åbner `sounds/theme.mid` i forhold til processens arbejdsmappe. Brug en absolut sti, når resultatet ikke må afhænge af, hvordan scriptet blev startet.

## Musik (MIDI via SoundFont)

- `music.load(path)` — indlæs en `.mid`-sang. Relative stier løses ved siden af scriptet; se afsnittet Filstier.
- `music.play()` — start afspilning.
- `music.pause()` — sæt afspilning på pause.
- `music.stop()` — stop afspilning.
- `music.loop(enabled)` — slå gentagelse til/fra.
- `music.tempo(n)` — indstil tempomultiplikator.
- `music.volume(v)` — indstil volumen fra `0` til `2` (standard `0.7`); værdier uden for intervallet begrænses. Hovedlydstyrken for musik i Indstillinger skalerer resultatet.
- `music.playing()` — sand, mens den afspiller.

Musik sættes automatisk på pause, når vinduet mister fokus (med »Kør videre uden fokus« slået fra), eller når Crayon deaktiveres, og fortsætter fra samme position, når fokus vender tilbage. En eksplicit `music.pause()` forbliver sat på pause. Med den indstilling slået fra stopper lyden fra det forrige vindue stadig, når fokus flyttes mellem to dokumentvinduer, i stedet for at fortsætte, og lydeffekter stopper, når musikken sættes på pause på denne måde. Hvis der ikke kan åbnes en lydudgangsenhed, lykkes `music.load` og `music.play` stadig i stilhed; `music.playing()` forbliver da falsk.

## Lyd (samples og stemmer)

- `sound.load(path)` — indlæs en lyd; returnerer et id. Relative stier løses ved siden af scriptet; se afsnittet Filstier.
- `sound.play(id, opts?)` — afspil én gang. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — start en stemme; returnerer stemme-id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — juster tonehøjdeforholdet for en kørende stemme.
- `sound.volume(voice_id, vol)` — juster volumen for en kørende stemme.
- `sound.stop(voice_id?)` — stop én stemme eller alle stemmer, hvis den udelades.

## Nemme funktioner (for børn)

- `playmusic(path)` — indlæs og afspil en musikfil. Relative stier løses ved siden af scriptet; se afsnittet Filstier.
- `playsound(id or path)` — afspil et lyd-id eller indlæs+afspil en fil. Når en sti angives, løses den ved siden af scriptet; se afsnittet Filstier.
- `playnote(note, duration?, volume?, attack?, release?)` — afspil en node (tal i Hz eller navn som "C4"); standardvarighed 0,3 s, standardvolumen 1,0 (0–1). API-version 2 tilføjer de valgfrie kuvertider `attack` og `release` i sekunder: noden toner ind over `attack` og ud over de sidste `release` sekunder og holder fuld lydstyrke imellem; `attack` er som standard 0,01 s, og `release` er resten af noden. Angives en af dem i version 1, er det en fejl.

## Gamepad

- `gp(name)` — sand, mens den holdes nede. Knapper: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — sand i det trin, den trykkes ned.
- `gpup(name)` — sand i det trin, den slippes.
- `gpaxis(name)` — akseværdi i -1..1. Akser: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — sand, når en gamepad er tilsluttet.

Triggere kan komme som knapper (`lt`/`rt`) eller som akser afhængigt af controller og platform; at tjekke begge er den portable løsning.

## Output

- `savepng(path)` — gem den aktuelle side som PNG. Optager den buffer, der aktivt tegnes i; kald efter du har sammensat en side og før `flip()`. Relative stier løses ved siden af scriptet; se afsnittet Filstier.
- `fps(n)` — indstil flipbogens billedhastighed.
- `help(topic)` — vis hjælp. Udskriver kun flade `.crayon`-emner; kommandolinjestart udskriver til terminalen, mens vinduet ikke viser normal output. Emner, der kun findes i Lua (`menu`, `music`, `sound`, `window`, `text`, `reset`), rapporteres som fejl.
