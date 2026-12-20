# Crayon API-referanse

Lua-globaler som er tilgjengelige for skript som kjøres av Crayon. Skript kan være `.lua`-filer eller `.crayon`-filer (se `CRAYONLANG.md`). På macOS finnes denne referansen også under **Hjelp > Lua-API-referanse**.

## Editor og sidesnuingen

Ethvert dokument bor i sitt eget vindu, og hvert vindu er ett ark papir. Forsiden er tegningen; baksiden er en editor for skriptet i det vinduet. ESC snur siden rundt sin loddrette midtlinje med et lite perspektiv. Når du forlater editoren med ESC, kjøres bufferen på en fersk side, slik at du ser resultatet på forsiden.

- Et skript som gis på kommandolinjen, kjøres med en gang og starter med tegnesiden opp. Editoren inneholder kildekoden.
- Uten noe skript starter Crayon ett vindu på baksiden av editoren med et lite startprogram.
- Ny Crayon, Ny Lua, Åpne… og dokumenter fra Finder/`open` åpner hvert sitt nye vindu; hvis du åpner en fil som allerede er åpen, fokuseres vinduet i stedet.
- Bare det fokuserte vinduet kjører Lua, animerer, spiller lyd og blinker tekstmarkøren. Vinduer uten fokus fryser på siste bilde og lyden stopper; de fortsetter når de får fokus. Skriptopprettede menyer følger det fokuserte vinduet. Innstillingen **Fortsett å kjøre uten fokus** lar i stedet hvert vindu kjøre så lenge Crayon er den aktive appen (inndata og menyer holder seg til det fokuserte vinduet).
- **Crayon > Innstillinger…** (Cmd+,) åpner et nativt panel som lagres automatisk: papirtekstur, spillkontroller, lydutgang, tekststørrelse i editoren, oppførsel for vinduer i bakgrunnen og hovedvolum for musikk og lydeffekter. Endringer gjelder umiddelbart i alle åpne vinduer og lagres i `~/Library/Application Support/Crayon/preferences.toml`. Standardpapiret heter **Papir** i Innstillinger, men lagres som `subtle`; `--paper` overstyrer det lagrede valget for én kjøring.
- Hvert vindu har sin egen editor (linjenumre, syntaksfarger, utvalg, angre/gjenta, tekstmarkør) og egne innstillinger. Editoren skriver én fil om gangen; det finnes ingen faner.
- Lagre/Lagre som gjelder det fokuserte vinduet. Lukk vinduet tilbyr å lagre endringene i det vinduet og lukker det deretter. På macOS fortsetter appen uten vinduer (Dock/Ny/Åpne åpner et nytt); andre plattformer avsluttes med det siste vinduet. Avslutt spør for hvert endrede vindu og avbryter ved Avbryt.
- Når en kjøring mislykkes, snur det vinduet tilbake til editoren sin, og den aktuelle kildelinjen farges; forklaringen vises i et fullstørrelsespanel rett under linjen. Feil uten kildelinje vises i et panel nederst. Kompileringsfeil holder deg i editoren i stedet for å snu til en tom tegning.
- ESC er reservert for sidesnuingen og sendes ikke til skriptenes `key("escape")`.

`print` og gyldig `help`-utdata vises ikke i vinduets editor; de skrives bare til terminalen ved oppstart fra kommandolinjen. Feil med en kildelinje vises under den linjen, og alle andre feil vises i et panel nederst. `help` skriver den flate `.crayon`-referansen; tabelltemaer som bare finnes i Lua, som `menu`, `music`, `text.*` og `window`, rapporteres som feil.

Editorens **Sett inn**-meny tilbyr en fargevelger og en søkbar X11-fargepalett (begge bare på macOS), i tillegg til språkstrukturer og API-utdrag for tegning/tekst. Utdragene følger dokumentets språk og skriptspråk, erstatter utvalget og kan angres i ett steg.

## Håndboken

På macOS åpner **Hjelp > Crayon-håndboken** en rullbar Markdown-veiledning i sitt eget vindu. Den introduserer programmering, forklarer `.crayon`-språket med tabeller og eksempler og bygger en animert scene med hus og familie. Håndbokvinduet kan lukkes med Cmd+W; dokumentvinduene blir åpne.

## API-versjonering og lokalisering


Versjon 1 bruker de nåværende navnene (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) og de navngitte frontknappene på spillkontrolleren (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); de gamle understrekstavemåtene og ettbokstav-knappenavnene er ikke aliaser. De dokumenterte aliasene `plot`/`rect`/`fullrect` er fortsatt en del av v1. Versjon 2 legger til kallene `language()` og `cursor()`, kommandoene `ellipse`/`fullellipse` (med de bare engelske aliasene `oval`/`fulloval`), `attack`/`release`-konvoluttargumentene til `playnote` og bilde-API-et; i versjon 1 er disse navnene ikke reservert og kan brukes som vanlige identifikatorer.

Et vertsprosjekt kan erklære ett ordforråd i tabellen `[localization.language]` i `manifest.toml`: kanonisk ord -> lokalisert ord. Disse aliasene gjelder for hvert skript i prosjektet, er reservert i variabelnavn og erstatter det engelske kanoniske ordet for begrepet. Manifestets `locale`-felt er bare metadata. De innebygde språkfilene er appens UI-oversettelser og kilden editoren bruker til å foreslå ordforråd. Farger, notenavn og markørnavn forblir kanonisk engelsk. Den flate `.crayon`-hjelpen og API-feilene følger prosjektets ordforråd.

`.lua`-skript i et prosjekt bruker manifestets API-versjon, men forblir bare engelske for kodeord. De beholder de ekte globalene, pakket inn i en versjonsbevisst proxy som rapporterer fjernede API-navn og holder tilbake versjonsstyrte kall (som `language()` eller `image` før versjon 2).

Innebygde UI-språk er `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` og `ko`. Lokaliserte `.crayon`-skript sender fortsatt ut kanonisk Lua, så API-tabellene og Lua-oppførselen endres ikke.

`.crayon`-variabelnavn kan bruke ikke-ASCII-tegn (for eksempel kyrillisk `счёт`). Transpilatoren erstatter dem med stabile interne `_cz_…`-navn og gjenoppretter den opprinnelige skrivemåten i feilmeldinger; ASCII-navn og `.lua`-skript er uendret.

Appens UI-språk følger macOS-systemets språk og kan velges i Innstillinger (**Språk**) eller overstyres for én kjøring med `--locale fr`. Nye prosjekter bruker appspråket til å generere et lokalisert startprogram og samsvarende manifestaliaser. Språkfiler er innebygde og kan utvides eller overstyres i `~/Library/Application Support/Crayon/locales/*.toml`; se [LOCALIZATION.md](LOCALIZATION.md).

## Feil

API-feil rapporteres med skriptlinjen, funksjonen, argumentet og hva som ble forventet:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Alternativer er strenge: boolske verdier krever `true` eller `false`, tall krever et tall, og ukjente alternativnavn eller -verdier rapporteres i stedet for å ignoreres stille.

## Tegning

Tegnekoordinater og radier må være endelige og innenfor ±1e9. Segmenter og fylte former klippes til lerretet, så svært store verdier ikke kan blokkere appen; de tegner bare den synlige delen.

- `line(x1, y1, x2, y2[, color])` — rett linje med gjeldende penn.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — bue. 0° er høyre, 90° er ned.
- `circle(cx, cy, r[, color])` — sirkelkontur.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — ellipsekontur, med horisontal radius `rx` og vertikal radius `ry`. `oval` er et engelsk alias (API-versjon 2).
- `rectangle(x, y, w, h[, color])` — rektangelkontur.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — lukket polygonkontur gjennom punktene; påfølgende punkter forbindes og det siste kobles tilbake til det første. Krever minst 3 `(x, y)`-par og et jevnt antall argumenter.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — fylt polygon etter like-odde-regelen. Fyller solide spenn (som `fullrectangle`) i stedet for den svake Crayon-penselen, så store former forblir dekkende og billige. Trenger minst 3 `(x, y)`-par. `color` er valgfri og godtar ethvert fargenavn eller heksverdi; den bruker den aktive pennfargen som standard.
- `fullrectangle(x, y, w, h[, color])` — solid rektangel.
- `fullcircle(cx, cy, r[, color])` — fylt sirkel. `color` er valgfri og godtar ethvert fargenavn eller heksverdi.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — fylt ellipse, med horisontal radius `rx` og vertikal radius `ry`. `fulloval` er et engelsk alias (API-versjon 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — fylt sektor. `color` er valgfri og godtar ethvert fargenavn eller heksverdi.
- `dot(x, y, color?)` — én solid prikk med standard Crayon-dekning (85 %), med gjeldende pennbredde. `color` er valgfri.
- `plot(x, y, color?)` — alias for `dot` (beholdt for kompatibilitet).
- `blot(x, y[, color])` — ett svakt penselavtrykk med gjeldende penn. Gjenta det for å bygge egne teksturerte strøk; `line`, `circle` og `arc` er bygget av sekvenser av disse. (Dette var `plot`s gamle oppførsel.)
- `floodfill(x, y[, color])` — fyll sammenhengende område.
- `clear([color])` — tøm gjeldende side, eventuelt fylt med en farge.

## Bilder (API-versjon 2, bare vertsprosjekter)

Bilder er lokale filer i et `.crapp`-prosjekt. De sammensettes i crayon-lerretet ved tegnekallet, så de blandes med linjer, fyll og tekst i kildeorden; deretter multipliseres papirteksturen over hele siden. Støttede formater er PNG, JPEG, GIF (første bilde), BMP og WebP. Stier løses mot mappen til inngangsfilen og deretter prosjektroten og må bli i prosjektets kjøringsbuffer. Manglende, ødelagte, ikke-støttede eller for store bilder tegner en ugjennomsiktig svart boks med et rødt X og rapporterer én feil uten å stoppe skriptet. Dekodingen skjer i bakgrunnen: å tegne et bilde som ennå ikke er klart er gjennomsiktig, og bildet vises neste gang skriptet tegner det. Standardstempelet er lett gjennomskinnelig med en alfablødning på én piksel, så det underliggende crayon-arbeidet forblir svakt synlig; `stamp` overstyrer det.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — den flate `.crayon`- og Lua-globalen. `w` eller `h` kan være `nil`: én `nil` bevarer sideforholdet, begge `nil` bruker den naturlige størrelsen.
- `image.load(path)` — returnerer et heltalls håndtak, deduplisert etter oppløst sti. Blokkerer aldri; en dårlig sti blir en `"error"`-oppføring.
- `image.status(id_or_path)` — returnerer `"loading"`, `"ready"` eller `"error"`.
- `image.size(id)` — naturlig bredde og høyde, eller `nil, nil` til den er klar.
- `image.draw(id, x, y, opts?)` — alternativer: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (grader, med klokken), `ox`/`oy` (normalisert pivot, standard 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multipliserer RGB) og `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — eksplisitt destinasjonsrektangel.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — kildens delrektangel; destinasjonen bruker som standard kildestørrelsen.
- `image.unload(id)` og `image.clear_cache()` — frigjør dekodede data. Piksler som allerede er stemplet på gjeldende side, blir til siden tømmes eller skriptet tegner på nytt.
- Bilde-API-et er utilgjengelig for løse skript og for prosjekter med API-versjon 1.

## Penn

- `pen(color)` eller `pen(color, radius)` — angi farge (og valgfri bredde 1..24).
- `thickness(n)` — angi penselradius.
- Farger: overalt der en farge godtas — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — bruk et X11-fargenavn, f.eks. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, eller heksnotasjon `#f00` / `#FF0000` (3 eller 6 sifre, uten hensyn til store/små bokstaver). Oppslaget skiller ikke mellom store og små bokstaver og ignorerer mellomrom, bindestreker og understreker. Den komplette tabellen ligger i `assets/x11-colors.txt` (eneste kilde); sett `CRAYON_COLORS=/path/to/file` for å bruke en alternativ tabell med samme `R G B name`-form. I `.crayon`-filer må flerordsnavn stå i anførselstegn: `pen "light goldenrod yellow"`. Ukjente navn og ugyldig heks gir en Lua-feil med skriptplasseringen og et kort hint.

## Tekst

Tekst bruker den innebygde variable fonten **Noto Sans Mono**. Koordinater er øverste venstre hjørne av linjeboksen (som `rectangle`), og terminalmarkøren starter på `(16, 16)`. Ett tekstkall godtar maks 10 000 tegn; lengre strenger gir en feil i stedet for å blokkere hendelsesløkken.

- `drawtext(text, attributes?, color?)` — terminalutskrift: tegner ved markøren og går til neste linje (som `println`). Bruker den aktive pennfargen som standard. Med to argumenter behandles en tabell eller et gjenkjent stilnøkkelord som attributter; alt annet behandles som en farge.
- `text.print(text, opts?)` — tegner ved markøren og går videre horisontalt. Innebygde linjeskift går til neste linje.
- `text.println(text?, opts?)` — skriv ut (standard `""`), og gå deretter til neste linje ved gjeldende venstremarg.
- `text.draw(text, x, y, opts?)` — tegn ved eksplisitte koordinater uten å flytte markøren. Linjeskift går nedover.
- `text.at(x, y)` — flytt markøren og angi venstremargen for følgende linjer.
- `text.newline(n?)` — flytt ned `n` linjer (standard `1`) og tilbake til margen.
- `text.pos()` — returnerer markørens `x, y`.
- `text.attributes(opts)` — slå sammen varige standardverdier, inkludert `color`.
- `text.reset()` — gjenopprett standardattributter/farge og nullstill markøren.
- `text.measure(text, opts?)` — returnerer `width, height` i piksler.

Alternativtabell:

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

Stilnøkkelstrenger: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (vekt 900), `condensed`, `expanded`, `underline`. Flere kan kombineres i én streng, f.eks. `"bold italic"`. Siden `black` er et stilnøkkelord, skriv `#000000` når du mener fargen i en ellers tvetydig `drawtext` med to argumenter. De lokaliserte aliasene for svart vekt (norsk `svart`, svensk `svart`, fransk `noir`, spansk `negra`, italiensk `nerissimo`, tysk `schwarz`, russisk `чёрный`) følger samme regel.

Fargeprioritet: en `color` i alternativtabellen, deretter en eksplisitt posisjonsfarge, deretter en varig `text.attributes{ color = ... }`, deretter den aktive pennfargen.

`clear()` nullstiller markøren til margen, men beholder tekstattributtene; `canvas.reset()` og `text.reset()` gjenoppretter standardverdiene.

## Sider (flipbok)

- `flipon(fps)` — aktiver dobbeltbufret flipbokmodus.
- `flip()` — bytt buffere og vent til neste bilde.
- `flipoff()` — deaktiver flipbokmodus.

## Tid og tidtakere (API-versjon 2)

- `time()` — sekunder aktiv kjøretid siden denne kjøringen startet. Klokken stopper mens vinduet er pauset eller uten fokus (med mindre bakgrunnsvinduer er slått på), så den hopper aldri etter en pause.
- `wait(seconds)` — setter det kjørende skriptet på pause i så mange sekunder aktiv tid. `wait(0)` fortsetter ved neste runde. Bare det kjørende skriptet kan vente; meny- og tidtaker-callbacks kan ikke.
- `timers.after(delay, fn)` — kjører `fn` én gang etter `delay` aktive sekunder. Returnerer en tidtaker-id.
- `timers.every(interval, fn[, options])` — kjører `fn` hvert `interval` aktive sekund. Returnerer en id. `options.immediate` fyrer med en gang; `options.count` stopper etter så mange kjøringer.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — styrer en tidtaker; hver returnerer `true` hvis id-en fortsatt levde.
- `timers.remaining(id)` — aktive sekunder til neste kjøring, eller `nil`.
- `timers.clear()` — avbryter alle tidtakere.

Tidtaker-callbacks kjører mellom bilder i hovedtilstanden til Lua, som meny-callbacks: de kan tegne og endre tidtakere, men ikke kalle `wait()`. Et pauset prosjekt fyrer ikke sene callbacks i en byge. `timers.*` finnes bare i Lua, fordi `.crayon` ikke har objektsyntaks.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Lerret

- `canvas.speed(n)` — tempo 0..10 (0 umiddelbart, standard 6).
- `canvas.reset(w, h)` — endre størrelse/tøm alle sider. Hver dimensjon må være `1..4096`; større verdier gir en feil i stedet for å tildele et ubegrenset lerret.
- `canvas.w()`, `canvas.h()` — gjeldende størrelse.

## Inndata

- `key(name)` — sann mens den holdes nede.
- `keydown(name)` — sann i trinnet der den trykkes ned.
- `keyup(name)` — sann i trinnet der den slippes.
- `mouse()` — returnerer `x, y` i lerretkoordinater.
- `mouse.window()` — returnerer `x, y` i vinduspiksler.
- `mousedown(btn)` — sann mens den holdes nede (`left`, `right`, `middle`).
- `mouseclick(btn)` — sann i trinnet det klikkes.
- `cursor(name)` — velger musepekeren (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` gjenoppretter `default`; `none` skjuler den. **Krever API version 2.**

Tastenavn: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC er reservert for sidesnuingen og sendes ikke til skript.

## Vindu og skjerm

- `window.width()`, `window.height()` — klientområde i **fysiske piksler**.
- `window.scale()` — DPI-skaleringsfaktor (for eksempel `2.0` på en Retina-skjerm).
- `window.focused()` — sann mens tegnevinduet har tastaturfokus.
- `screen.width()`, `screen.height()` — primærskjermens størrelse i **logiske punkter**.
- `canvas.w()`, `canvas.h()` — lerretsoppløsning i piksler; denne kan avvike fra vindusstørrelsen fordi lerretet skaleres for å passe.

## Innstillinger

Hvert skript får en varig TOML-fil på `~/Library/Application Support/Crayon/settings/<hash>.toml`, der hashen er utledet fra den normaliserte skriptbanen. Det uten navn/editor-skriptet bruker konteksten `<console>`. Hvis du flytter eller gir nytt navn til et skript, starter en ny innstillingsfil.

- `setting()` — returnerer en sortert matrise med nøkler på øverste nivå.
- `setting(key)` — returnerer verdien, eller `nil` når nøkkelen mangler.
- `setting(key, value)` — lagrer verdien; å sende `nil` fjerner nøkkelen.

Verdier kan være boolske, endelige tall, strenger og nestede tabeller (maps eller 1..n-matriser). Funksjoner, userdata, tråder, sykliske tabeller og NaN/Infinity avvises med en feil.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` er en flat global funksjon, så den fungerer også i `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Innstillingsfilen er brukerredigerbar TOML. En ugyldig fil rapporteres ved oppstart, og skriptet begynner med tomme innstillinger; når en innstilling deretter skrives, skrives filen på nytt i normalisert TOML-form (kommentarer bevares ikke).

### App-innstillinger (macOS)

**Crayon > Innstillinger…** (Cmd+,) åpner ett nativt panel som lagres ved hver endring, uten OK/Avbryt-knapper. Innstillingene gjelder for hele appen (ikke per skript) og ligger i `~/Library/Application Support/Crayon/preferences.toml`:

- **Papir** velger standardteksturen. Internt og på kommandolinjen forblir den lyse standarden `subtle`; **Pergament** er `parchment` og **Hvitt** er `none`. Et eksplisitt `--paper`-flagg overstyrer den lagrede verdien bare for den kjøringen.
- **Spillkontroller** velger **Enhver spillkontroller** (den første tilkoblede kontrolleren) eller en bestemt modell. Hvis den er utilgjengelig, bruker Crayon den første tilkoblede kontrolleren.
- **Lydutgang** velger systemstandarden eller en navngitt enhet. En manglende enhet faller tilbake til standarden med en melding; musikk som spilles, starter på nytt på den nye enheten.
- **Tekststørrelse i editoren** skalerer alle editorer (Liten, Middels, Stor).
- **Fortsett å kjøre uten fokus** lar alle vinduer kjøre så lenge Crayon er den aktive appen. Når den er av, kjører bare det fokuserte vinduet, og lyd i vinduer uten fokus stopper.
- **Musikk** og **Lydeffekter** er hovedvolumer (0–100 %) som multipliseres med hvert skripts egne `music.volume`/`sound`-volumer.

Endringer gjelder umiddelbart for alle åpne vinduer, og nye vinduer arver dem.

## Språk

- `language()` — returnerer språkkoden for grensesnittet (`"en"`, `"fr"`, `"de"`, …) fra innstillingene eller `--locale`, ikke operativsystemets språk eller prosjektets manifestordforråd. **Krever API version 2.**

## Meny (bare Lua)

`menu` bygger native menyer. Skriptmenyer lever på **runner**-siden av arket: editormenyen viser Fil og Hjelp, og når du snur til tegningen, erstattes de av skriptets menyer (Crayon-appmenyen er fortsatt tilgjengelig). Når du snur tilbake til editoren, gjenopprettes Fil og Hjelp.

Den er med vilje **ikke** en del av `.crayon`: det språket har ingen objekter eller medlemstilgang. Menyer tilhører det kjørende skriptet; på macOS beholdes standard appmeny (Om/Skjul/Avslutt, inkludert Cmd+Q) sammen med skriptmenyene. Menylinjen opprettes først ved den første `menu.add`, så skript som aldri bruker API-en, beholder plattformstandarden.

Konstruktører returnerer heltalls-**håndtak**. Send håndtakene tilbake for å endre eller fjerne oppføringer.

- `menu.add(title)` — legg til en toppnivåmeny; returnerer et håndtak.
- `menu.add(title, items)` — samme, og legg deretter til hver oppføring i `items`-matrisen.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — legg til en nestet meny under et menyhåndtak.
- `menu.item(parent, label, opts?)` — legg til et element i et menyhåndtak.
- `menu.separator(parent)` — legg til en skillelinje.
- `menu.remove(handle)` — fjern én oppføring. Hvis du fjerner en meny, fjernes også underliggende elementer og Lua-tilbakekallene deres.
- `menu.clear()` — fjern alle skriptopprettede menyer og elementer.
- `menu.set_enabled(handle, enabled)` — aktiver eller deaktiver en meny/element.
- `menu.set_checked(handle, checked)` — angi tilstanden til et avkrysningselement.
- `menu.set_label(handle, text)` — endre etikett for en meny eller et element.

`opts`-tabellen for `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

En `items`-matrise kan inneholde:

- en streng: en elementetikett (`"-"` eller `"---"` legger til en skillelinje),
- en tabell med `label` (eller `text`, eller `[1]`) pluss eventuelle `opts`-felt,
- en tabell med `separator = true`.

Avkrysningselementer veksler nativt når de klikkes; tilbakekallet kan kalle `menu.set_checked(handle, value)` for å lagre tilstanden eksplisitt:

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

Akseleratorer bruker `muda`-syntaks: modifikatorer først, deretter én tast, for eksempel `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` er Command på macOS og Control andre steder). Ugyldig syntaks gir en Lua-feil. Aktivering av akseleratorer er nativ på macOS; på Windows avhenger det av at applikasjonens meldingsløkke oversetter akseleratorene, noe winit ikke gjør nå, så behandle strengen der som et vist hurtigtast-hint.

Tilbakekall kjøres fra hovedløkken, utenfor rendering og utenfor nativ menysporing, så de kan tegne, endre lerretet eller legge til/fjerne menyer (også sin egen oppføring). `canvas.reset(w, h)` kaller også `menu.clear()`, siden det starter en fersk scene.

På Linux/BSD bygger Crayon `muda` uten GTK; menykall godtas, men har ingen synlig effekt.

## Filbaner

Fem kall tar en filbane: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` og banen i `playsound(id or path)`. En absolutt bane brukes uendret. En relativ bane løses mot mappen til skriptet som kjører — mappen som inneholder skriptfilen — og ikke mot Crayons gjeldende arbeidsmappe. Sammenføyningen er rent leksikalsk: Crayon utvider ikke `~`, normaliserer ikke `..`, sjekker ikke om filen finnes og begrenser ikke tilgangen til en sandkasse.

En skriptmappe finnes når skriptet har en fil: en som er gitt på kommandolinjen, åpnet fra Finder eller med `open`, eller åpnet eller lagret i editoren. Crayon kanoniserer skriptbanen når den kan (ellers beholdes banen som skrevet), så et symbolsk lenket skript løses fra mappen til den virkelige filen. Et dokument uten navn og standard inn (stdin) har ingen skriptfil, så relative baner forblir som skrevet og operativsystemet løser dem mot prosessens arbeidsmappe, som avhenger av hvordan Crayon ble startet (en start fra Finder eller Dock bruker vanligvis `/`). Lagre som gir en navnløs buffer en bane, så senere kjøringer løses ved siden av den lagrede filen. Innstillingsfilen per skript i `~/Library/Application Support/Crayon/settings/<hash>.toml` har ingenting med baneløsing å gjøre og endres ikke.

`.crayon`-skript har ikke `io`, `os`, `package`, `load`, `loadfile`, `dofile` eller `require`; `savepng`, `playmusic` og `playsound` er deres eneste tilgang til filsystemet, og de følger reglene over. `.lua`-skript får de ekte globalene. `dofile` og `loadfile` er pakket inn for å løse relative navn som de fem kallene over. `package.path` får prefikset `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, så `require` ser ved siden av skriptet før den faller tilbake på den arbeidsmapperelative `./?.lua` og systembanene; `package.cpath` er urørt. De andre kjernefunksjonene — `io.open`, `io.lines`, `os.remove`, `os.rename` og resten av `io` og `os` — justeres ikke og forblir relative til prosessens arbeidsmappe.

For eksempel åpner `music.load("sounds/theme.mid")` i `/Users/me/art/game.lua` filen `/Users/me/art/sounds/theme.mid`; det samme kallet fra en navnløs buffer eller standard inn åpner `sounds/theme.mid` relativt til prosessens arbeidsmappe. Bruk en absolutt bane når resultatet ikke skal avhenge av hvordan skriptet ble startet.

## Musikk (MIDI via SoundFont)

- `music.load(path)` — last en `.mid`-sang. Relative baner løses ved siden av skriptet; se avsnittet Filbaner.
- `music.play()` — start avspilling.
- `music.pause()` — sett avspillingen på pause.
- `music.stop()` — stopp avspillingen.
- `music.loop(enabled)` — slå looping av/på.
- `music.tempo(n)` — angi tempomultiplikator.
- `music.volume(v)` — angi volum fra `0` til `2` (standard `0.7`); verdier utenfor området begrenses. Hovedvolumet for musikk i Innstillinger skalerer resultatet.
- `music.playing()` — sann mens den spiller.

Musikk settes automatisk på pause når vinduet mister fokus (med «Fortsett å kjøre uten fokus» av) eller når Crayon deaktiveres, og fortsetter fra samme posisjon når fokus kommer tilbake. En eksplisitt `music.pause()` forblir pauset. Med den innstillingen av stopper et fokusbytte mellom to dokumentvinduer fortsatt lyden i det forrige vinduet i stedet for å fortsette den, og lydeffekter stopper når musikken settes på pause på denne måten. Hvis ingen lydutgangsenhet kan åpnes, lykkes `music.load` og `music.play` fortsatt i stillhet; `music.playing()` forblir da usann.

## Lyd (sampler og stemmer)

- `sound.load(path)` — last en lyd; returnerer en id. Relative baner løses ved siden av skriptet; se avsnittet Filbaner.
- `sound.play(id, opts?)` — spill én gang. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — start en stemme; returnerer stemme-id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — juster tonehøyden til en kjørende stemme.
- `sound.volume(voice_id, vol)` — juster volumet til en kjørende stemme.
- `sound.stop(voice_id?)` — stopp én stemme, eller alle stemmer hvis den utelates.

## Bekvemmelighet (barnevennlig)

- `playmusic(path)` — last og spill en musikkfil. Relative baner løses ved siden av skriptet; se avsnittet Filbaner.
- `playsound(id or path)` — spill en lyd-id eller last+spill en fil. Når en bane angis, løses den ved siden av skriptet; se avsnittet Filbaner.
- `playnote(note, duration?, volume?, attack?, release?)` — spill en note (tall i Hz eller navn som "C4"); standard varighet 0,3 s, standardvolum 1,0 (0–1). API-versjon 2 legger til de valgfrie konvoluttidene `attack` og `release` i sekunder: noten faser inn over `attack` og ut over de siste `release` sekundene, med fullt volum imellom. `attack` er 0,01 s som standard, og `release` er resten av noten. Å oppgi en av dem i versjon 1 er en feil.

## Spillkontroller

- `gp(name)` — sann mens den holdes nede. Knapper: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — sann i trinnet der den trykkes ned.
- `gpup(name)` — sann i trinnet der den slippes.
- `gpaxis(name)` — akseverdi i -1..1. Akser: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — sann når en spillkontroller er tilkoblet.

Utløsere kan komme som knapper (`lt`/`rt`) eller som akser avhengig av kontroller og plattform; å sjekke begge er det portable valget.

## Utdata

- `savepng(path)` — lagre gjeldende side som PNG. Tar bilde av bufferen som aktivt tegnes; kall etter at en side er ferdig og før `flip()`. Relative baner løses ved siden av skriptet; se avsnittet Filbaner.
- `fps(n)` — angi bildefrekvens for flipboken.
- `help(topic)` — vis hjelp. Skriver bare flate `.crayon`-temaer; kommandolinjekjøringer skriver til terminalen, mens vinduet ikke viser vanlig utdata. Temaer som bare finnes i Lua (`menu`, `music`, `sound`, `window`, `text`, `reset`) rapporteres som feil.
