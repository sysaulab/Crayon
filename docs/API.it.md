# Riferimento API di Crayon

Globali Lua disponibili agli script eseguiti da Crayon. Gli script possono essere
file `.lua` o file `.crayon` (vedi `CRAYONLANG.md`). Su macOS questo riferimento è
disponibile anche in **Aiuto > Riferimento all'API Lua**.

## L'editor e il giro pagina

Ogni documento vive nella propria finestra, e ogni finestra è un foglio di carta.
Il davanti è il disegno; il retro è un editor per lo script di quella finestra.
ESC gira la pagina attorno al suo centro verticale con un po' di prospettiva.
Uscendo dall'editor premendo ESC, il contenuto del buffer viene eseguito su una
pagina nuova, così vedi il risultato sul davanti.

- Uno script passato sulla riga di comando viene eseguito subito e parte con il
  lato del disegno rivolto verso l'alto. L'editor conserva il suo sorgente.
- Senza uno script, Crayon apre una finestra sul retro dell'editor con un
  piccolo programma di partenza.
- Nuovo Crayon, Nuovo Lua, Apri… e i documenti aperti da Finder/`open` aprono
  ciascuno una nuova finestra; aprire un file già aperto mette invece a fuoco la
  sua finestra.
- Solo la finestra a fuoco esegue Lua, anima, riproduce audio e fa lampeggiare il
  cursore. Le finestre non a fuoco si bloccano sull'ultimo fotogramma e il loro
  audio si ferma; riprendono quando tornano a fuoco. I menu creati dagli script
  seguono la finestra a fuoco. L'opzione **Continua senza focus** nelle
  Impostazioni, invece, lascia funzionare ogni finestra mentre Crayon è l'app
  attiva (input e menu restano legati alla finestra a fuoco).
- **Crayon > Impostazioni…** (Cmd+,) apre un pannello nativo con salvataggio
  automatico: texture della carta, controller, uscita audio, dimensione del testo
  dell'editor, comportamento delle finestre in background e volumi generali di
  musica/effetti sonori. Le modifiche si applicano subito a tutte le finestre
  aperte e restano salvate in `~/Library/Application Support/Crayon/preferences.toml`. La carta predefinita
  è etichettata **Carta** nelle Impostazioni ma è memorizzata come `subtle`;
  `--paper` sovrascrive la scelta salvata per un solo avvio.
- Ogni finestra ha il proprio editor (numeri di riga, colori della sintassi,
  selezione, annulla/ripeti, cursore) e le proprie impostazioni. L'editor
  modifica un file alla volta; non ci sono schede.
- Salva/Salva come agiscono sulla finestra a fuoco. Chiudi finestra propone di
  salvare le modifiche di quella finestra, poi la chiude. Su macOS l'app resta in
  esecuzione senza finestre (Dock/Nuovo/Apri ne riaprono una); sulle altre
  piattaforme si esce con l'ultima finestra. Esci chiede conferma per ogni
  finestra modificata e annulla l'operazione se scegli Annulla.
- Quando un'esecuzione fallisce, quella finestra torna al suo editor, la riga di
  codice colpevole viene colorata e la spiegazione appare in un pannello a
  grandezza piena subito sotto quella riga. Gli errori senza riga sorgente
  appaiono in un pannello in fondo. Gli errori di compilazione ti lasciano
  nell'editor invece di girare verso un disegno vuoto.
- ESC è riservato al giro pagina e non viene consegnato a `key("escape")` degli
  script.

`print` e l'output valido di `help` non vengono mostrati nell'editor della
finestra; vengono stampati nel terminale solo per gli avvii da riga di comando.
Gli errori con una riga sorgente appaiono sotto quella riga, tutti gli altri in
un pannello in fondo. `help` scrive il riferimento piatto di `.crayon`; gli
argomenti a tabella riservati a Lua come `menu`, `music`, `text.*` e `window`
vengono segnalati come errori.

Il menu **Inserisci** dell'editor offre un selettore colore e una palette X11
con ricerca (solo macOS), oltre a frammenti di linguaggio e API di
disegno/testo. I frammenti seguono la lingua e la locale dello script,
sostituiscono la selezione e si annullano in un solo passo.

## Manuale

Su macOS, **Aiuto > Manuale Crayon** apre una guida Markdown scorrevole in una
finestra separata. Introduce alla programmazione, spiega il linguaggio `.crayon`
con tabelle ed esempi e costruisce una scena animata con una casa e una famiglia.
La finestra del manuale si chiude con Cmd+W; le finestre dei documenti restano
aperte.

## Versionamento dell'API e localizzazione


La versione 1 usa i nomi attuali (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) e i pulsanti frontali denominati del controller (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); le vecchie grafie con trattino basso e i nomi dei pulsanti a una lettera non sono alias. Gli alias documentati `plot`/`rect`/`fullrect` restano parte della v1. La versione 2 aggiunge le chiamate `language()` e `cursor()`, i comandi `ellipse`/`fullellipse` (con gli alias solo inglesi `oval`/`fulloval`), gli argomenti dell'inviluppo `attack`/`release` di `playnote` e l'API delle immagini; nella versione 1 quei nomi non sono riservati e possono essere usati come identificatori ordinari.

Un progetto ospitato può dichiarare un vocabolario nella tabella `[localization.language]` di `manifest.toml`: parola canonica -> parola localizzata. Questi alias valgono per ogni script del progetto, sono riservati nei nomi delle variabili e sostituiscono il nome canonico inglese per quel concetto. Il campo `locale` del manifest è solo metadati. I file di lingua incorporati sono le traduzioni dell'interfaccia dell'app e la fonte che l'editor usa per suggerire il vocabolario. I colori, i nomi delle note e i nomi dei cursori restano in inglese canonico. L'aiuto piatto di `.crayon` e gli errori dell'API seguono il vocabolario del progetto.

Gli script `.lua` di un progetto usano la versione dell'API del manifest ma restano solo in inglese per le parole di codice. Mantengono le vere globali, avvolte in un proxy consapevole della versione che segnala i nomi API rimossi e trattiene le chiamate soggette a versione (come `language()` o `image` prima della versione 2).

Le lingue dell'interfaccia incorporate sono `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` e `ko`. Gli script `.crayon` localizzati producono comunque Lua canonico, quindi le tabelle API e il comportamento di Lua non cambiano.

I nomi delle variabili `.crayon` possono usare caratteri non ASCII (per esempio il cirillico `счёт`). Il transpiler li sostituisce con nomi interni stabili `_cz_…` e ripristina la grafia originale nei messaggi di errore; i nomi ASCII e gli script `.lua` restano invariati.

La lingua dell'interfaccia dell'app segue la lingua di sistema di macOS e può essere selezionata nelle Impostazioni (**Lingua**) o sovrascritta per un avvio con `--locale fr`. I nuovi progetti usano la lingua dell'app per generare un programma iniziale localizzato e gli alias di manifest corrispondenti. I file di lingua sono incorporati e possono essere estesi o sovrascritti in `~/Library/Application Support/Crayon/locales/*.toml`; vedi [LOCALIZATION.md](LOCALIZATION.md).

## Errori

Gli errori API vengono segnalati con la riga dello script, la funzione,
l'argomento e ciò che era atteso:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Le opzioni sono rigorose: i booleani richiedono `true` o `false`, i numeri
richiedono un numero, e i nomi o i valori di opzione sconosciuti vengono
segnalati invece di essere ignorati in silenzio.

## Disegno

Le coordinate e i raggi di disegno devono essere finiti e compresi tra ±1e9. I
segmenti e le forme piene vengono ritagliati sulla tela, quindi valori molto
grandi non possono bloccare l'app; disegnano semplicemente la loro porzione
visibile.

- `line(x1, y1, x2, y2[, color])` — linea retta con la penna corrente.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — arco. 0° è a destra, 90° in basso.
- `circle(cx, cy, r[, color])` — contorno del cerchio.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — contorno dell'ellisse, con il raggio orizzontale `rx` e il raggio verticale `ry`. `oval` è un alias inglese (API versione 2).
- `rectangle(x, y, w, h[, color])` — contorno del rettangolo.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — contorno di un poligono chiuso
  passante per i punti; i punti consecutivi sono uniti e l'ultimo si ricollega al
  primo. Richiede almeno 3 coppie `(x, y)` e un numero pari di argomenti.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — poligono pieno con la
  regola pari-dispari. Riempie tratti pieni (come `fullrectangle`) invece del
  tenue pennello a cera, quindi le forme grandi restano opache e poco costose.
  Servono almeno 3 coppie `(x, y)`. `color` è facoltativo e accetta qualsiasi
  nome di colore o valore esadecimale; per impostazione predefinita usa il colore
  della penna attiva.
- `fullrectangle(x, y, w, h[, color])` — rettangolo pieno.
- `fullcircle(cx, cy, r[, color])` — cerchio pieno. `color` è facoltativo e
  accetta qualsiasi nome di colore o valore esadecimale.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — ellisse piena, con il raggio orizzontale `rx` e il raggio verticale `ry`. `fulloval` è un alias inglese (API versione 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — settore pieno. `color` è
  facoltativo e accetta qualsiasi nome di colore o valore esadecimale.
- `dot(x, y, color?)` — un punto pieno all'opacità standard della cera (85%),
  usando la larghezza della penna corrente. `color` è facoltativo.
- `plot(x, y, color?)` — alias di `dot` (mantenuto per compatibilità).
- `blot(x, y[, color])` — un tenue timbro del pennello con la penna corrente. Ripetilo per
  costruire i tuoi tratti texturizzati; `line`, `circle` e `arc` sono costruiti da
  sequenze di questi. (Questo era il vecchio comportamento di `plot`.)
- `floodfill(x, y[, color])` — riempie una regione contigua.
- `clear([color])` — cancella la pagina corrente, eventualmente riempiendola con
  un colore.

## Immagini (API versione 2, solo progetti ospitati)

Le immagini sono file locali all'interno di un progetto `.crapp`. Vengono composte nella tela del pastello al momento della chiamata di disegno, quindi si intercalano a linee, riempimenti e testo nell'ordine del sorgente; la texture della carta viene poi moltiplicata su tutta la pagina. I formati supportati sono PNG, JPEG, GIF (primo fotogramma), BMP e WebP. I percorsi vengono risolti rispetto alla cartella del file di ingresso, poi alla radice del progetto, e devono restare nella cache di esecuzione del progetto. Le immagini mancanti, corrotte, non supportate o troppo grandi disegnano una casella nera opaca con una X rossa e segnalano un errore senza fermare lo script. La decodifica avviene in background: disegnare un'immagine non ancora pronta è trasparente, e l'immagine compare la volta successiva in cui lo script la disegna. Il timbro predefinito è leggermente traslucido con un leggero sbordo alfa di un pixel, così il lavoro a pastello sottostante resta debolmente visibile; `stamp` lo sostituisce.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — la globale piatta `.crayon` e Lua. `w` o `h` possono essere `nil`: un `nil` conserva le proporzioni, entrambi `nil` usano la dimensione naturale.
- `image.load(path)` — restituisce un handle intero, deduplicato per percorso risolto. Non blocca mai; un percorso errato diventa una voce `"error"`.
- `image.status(id_or_path)` — restituisce `"loading"`, `"ready"` o `"error"`.
- `image.size(id)` — larghezza e altezza naturali, oppure `nil, nil` finché non è pronta.
- `image.draw(id, x, y, opts?)` — opzioni: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (gradi, senso orario), `ox`/`oy` (pivot normalizzato, predefinito 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (moltiplica RGB) e `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — rettangolo di destinazione esplicito.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — sotto-rettangolo sorgente; la destinazione usa per impostazione predefinita la dimensione della sorgente.
- `image.unload(id)` e `image.clear_cache()` — liberano i dati decodificati. I pixel già impressi nella pagina corrente restano finché la pagina non viene cancellata o lo script non ridisegna.
- L'API delle immagini non è disponibile per gli script sciolti né per i progetti in versione 1 dell'API.

## Penna

- `pen(color)` o `pen(color, radius)` — imposta il colore (e la larghezza
  facoltativa 1..24).
- `thickness(n)` — imposta il raggio del pennello.
- Colori: ovunque sia accettato un colore — `pen`, `dot`, `fullcircle`,
  `fullarc`, `fullpolygon` — usa un nome di colore X11 qualsiasi, per esempio
  `red`, `skyblue`, `light goldenrod yellow`, `gray42`, oppure la notazione
  esadecimale `#f00` / `#FF0000` (3 o 6 cifre, senza distinzione tra maiuscole e
  minuscole). La ricerca non distingue maiuscole/minuscole e ignora spazi,
  trattini e sottolineature. La tabella completa si trova in
  `assets/x11-colors.txt` (l'unica fonte di verità); imposta
  `CRAYON_COLORS=/path/to/file` per usare una tabella alternativa con la stessa
  forma `R G B name`. Nei file `.crayon`, metti tra virgolette i nomi composti da
  più parole: `pen "light goldenrod yellow"`. I nomi sconosciuti e i valori
  esadecimali malformati generano un errore Lua con la posizione nello script e
  un breve suggerimento.

## Testo

Il testo usa il font variabile incorporato **Noto Sans Mono**. Le coordinate sono
l'angolo in alto a sinistra del riquadro di riga (come `rectangle`) e il cursore del
terminale parte da `(16, 16)`. Una singola chiamata di testo accetta al massimo
10.000 caratteri; le stringhe più lunghe generano un errore invece di bloccare il
ciclo di eventi.

- `drawtext(text, attributes?, color?)` — stampa in stile terminale: disegna
  nella posizione del cursore e passa alla riga successiva (come `println`). Usa
  per impostazione predefinita il colore della penna attiva. Con due argomenti,
  una tabella o una parola chiave di stile riconosciuta viene trattata come
  attributi; qualsiasi altra cosa viene trattata come colore.
- `text.print(text, opts?)` — disegna nella posizione del cursore e avanza in
  orizzontale. Le interruzioni di riga incorporate passano alla riga successiva.
- `text.println(text?, opts?)` — stampa (predefinito `""`), poi passa alla riga
  successiva al margine sinistro corrente.
- `text.draw(text, x, y, opts?)` — disegna a coordinate esplicite senza spostare
  il cursore. Le interruzioni di riga avanzano verso il basso.
- `text.at(x, y)` — sposta il cursore e imposta il margine sinistro per le righe
  successive.
- `text.newline(n?)` — scende di `n` righe (predefinito `1`) e torna al margine.
- `text.pos()` — restituisce il cursore `x, y`.
- `text.attributes(opts)` — unisce valori predefiniti persistenti, incluso
  `color`.
- `text.reset()` — ripristina attributi/colore predefiniti e azzera il cursore.
- `text.measure(text, opts?)` — restituisce `width, height` in pixel.

Tabella delle opzioni:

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

Parole chiave di stile: `bold`, `italic`, `thin`, `light`, `regular`/`normal`,
`medium`, `semibold`, `heavy`, `black` (peso 900), `condensed`, `expanded`,
`underline`. Più parole possono essere combinate in un'unica stringa, per
esempio `"bold italic"`. Poiché `black` è una parola chiave di stile, scrivi
`#000000` quando intendi il colore in un `drawtext` a due argomenti altrimenti
ambiguo. L'alias localizzato di quel peso, `nerissimo`, segue la stessa regola.

Priorità del colore: prima il `color` della tabella di opzioni, poi un colore
posizionale esplicito, poi un `text.attributes{ color = ... }` persistente, infine
il colore della penna attiva.

`clear()` azzera il cursore al margine ma conserva gli attributi del testo;
`canvas.reset()` e `text.reset()` ripristinano i valori predefiniti.

## Pagine (flipbook)

- `flipon(fps)` — abilita la modalità flipbook a doppio buffer.
- `flip()` — scambia i buffer e cede il controllo fino al fotogramma successivo.
- `flipoff()` — disabilita la modalità flipbook.

## Tempo e timer (API versione 2)

- `time()` — secondi di tempo attivo dall'inizio di questa esecuzione. L'orologio si ferma mentre la finestra è in pausa o senza fuoco (salvo che le finestre in secondo piano siano attive), quindi non salta mai dopo una pausa.
- `wait(seconds)` — sospende lo script in esecuzione per quel numero di secondi di tempo attivo. `wait(0)` riprende al passaggio successivo. Solo lo script in esecuzione può attendere; le funzioni di menu e dei timer no.
- `timers.after(delay, fn)` — esegue `fn` una volta dopo `delay` secondi attivi. Restituisce un id del timer.
- `timers.every(interval, fn[, options])` — esegue `fn` ogni `interval` secondi attivi. Restituisce un id. `options.immediate` scatta subito; `options.count` si ferma dopo quel numero di esecuzioni.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — controllano un timer; ognuno restituisce `true` se l'id era ancora attivo.
- `timers.remaining(id)` — secondi attivi al prossimo scatto, oppure `nil`.
- `timers.clear()` — annulla tutti i timer.

Le funzioni dei timer girano tra un fotogramma e l'altro sullo stato Lua principale, come quelle dei menu: possono disegnare e modificare i timer, ma non chiamare `wait()`. Un progetto in pausa non scatena funzioni in ritardo a raffica. `timers.*` esiste solo in Lua, perché `.crayon` non ha una sintassi a oggetti.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Tela

- `canvas.speed(n)` — ritmo 0..10 (0 istantaneo, predefinito 6).
- `canvas.reset(w, h)` — ridimensiona/azzera tutte le pagine. Ogni dimensione
  deve essere `1..4096`; valori più grandi generano un errore invece di allocare
  una tela senza limiti.
- `canvas.w()`, `canvas.h()` — dimensione corrente.

## Input

- `key(name)` — vero mentre è tenuto premuto.
- `keydown(name)` — vero nel passo in cui viene premuto.
- `keyup(name)` — vero nel passo in cui viene rilasciato.
- `mouse()` — restituisce `x, y` in coordinate della tela.
- `mouse.window()` — restituisce `x, y` in pixel della finestra.
- `mousedown(btn)` — vero mentre è tenuto premuto (`left`, `right`, `middle`).
- `mouseclick(btn)` — vero nel passo in cui viene cliccato.
- `cursor(name)` — sceglie il puntatore del mouse (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` ripristina `default`; `none` lo nasconde. **Richiede API version 2.**

Nomi dei tasti: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`,
`enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC è riservato al giro
pagina e non viene consegnato agli script.

## Finestra e schermo

- `window.width()`, `window.height()` — area cliente in **pixel fisici**.
- `window.scale()` — fattore di scala DPI (per esempio `2.0` su un display
  Retina).
- `window.focused()` — vero mentre la finestra del disegno ha il focus da
  tastiera.
- `screen.width()`, `screen.height()` — dimensione del monitor principale in
  **punti logici**.
- `canvas.w()`, `canvas.h()` — risoluzione della tela in pixel; può differire
  dalla dimensione della finestra perché la tela viene scalata per adattarsi.

## Impostazioni

Ogni script ottiene un file TOML persistente in
`~/Library/Application Support/Crayon/settings/<hash>.toml`, dove l'hash è ricavato dal percorso normalizzato
dello script. Lo script senza titolo o dell'editor usa il contesto `<console>`.
Spostare o rinominare uno script avvia un nuovo file di impostazioni.

- `setting()` — restituisce un array ordinato delle chiavi di primo livello.
- `setting(key)` — restituisce il valore, oppure `nil` se la chiave manca.
- `setting(key, value)` — memorizza il valore; passare `nil` rimuove la chiave.

I valori possono essere booleani, numeri finiti, stringhe e tabelle annidate
(mappe o array 1..n). Funzioni, userdata, thread, tabelle cicliche e
NaN/Infinity vengono rifiutati con un errore.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` è una funzione globale piatta, quindi funziona anche in `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

Il file delle impostazioni è TOML modificabile dall'utente. Un file malformato
viene segnalato all'avvio e lo script parte con impostazioni vuote; scrivere
un'impostazione riscrive poi il file in forma TOML normalizzata (i commenti non
vengono conservati).

### Preferenze dell'app (macOS)

**Crayon > Impostazioni…** (Cmd+,) apre un unico pannello nativo che salva a ogni
modifica, senza pulsanti OK/Annulla. Le preferenze sono valide per tutta l'app
(non per singolo script) e risiedono in `~/Library/Application Support/Crayon/preferences.toml`:

- **Carta** seleziona la texture predefinita. Internamente e sulla riga di
  comando il valore predefinito chiaro resta `subtle`; **Pergamena** è
  `parchment` e **Bianco semplice** è `none`. Un flag `--paper` esplicito
  sovrascrive il valore salvato solo per quell'avvio.
- **Controller** sceglie **Qualsiasi controller** (il primo controller
  collegato) o un modello specifico. Se non è disponibile, Crayon usa il primo
  controller collegato.
- **Uscita audio** sceglie quella predefinita del sistema o un dispositivo con
  nome. Un dispositivo mancante ripiega su quello predefinito con un messaggio;
  la riproduzione della musica riparte sul nuovo dispositivo.
- **Dimensione del testo** dell'editor scala ogni editor (Piccola, Media,
  Grande).
- **Continua senza focus** mantiene in esecuzione tutte le finestre mentre Crayon
  è l'app attiva. Se disattivata, viene eseguita solo la finestra a fuoco e
  l'audio delle finestre non a fuoco si ferma.
- **Musica** ed **Effetti sonori** sono volumi generali (0–100%) moltiplicati per
  i volumi `music.volume`/`sound` di ciascuno script.

Le modifiche si applicano subito a ogni finestra aperta e le nuove finestre le
ereditano.

## Lingua

- `language()` — restituisce il codice della lingua dell'interfaccia (`"en"`, `"fr"`, `"de"`, …) scelto nelle Impostazioni o con `--locale`, non la lingua del sistema operativo o il vocabolario del manifest del progetto. **Richiede API version 2.**

## Menu (solo Lua)

I menu dello script vivono sul lato **esecuzione** della pagina: la barra dell'editor mostra File e Aiuto, e passando al disegno vengono sostituiti dai menu dello script (il menu dell'applicazione Crayon resta disponibile). Tornando all'editor vengono ripristinati File e Aiuto.

`menu` costruisce menu nativi. È intenzionalmente **non** parte di `.crayon`:
quel linguaggio non ha oggetti né accesso ai membri. I menu appartengono allo
script in esecuzione; su macOS il menu dell'applicazione standard
(Informazioni su/Nascondi/Esci, incluso Cmd+Q) viene mantenuto accanto ai menu
degli script. La barra dei menu viene creata pigramente al primo `menu.add`,
quindi gli script che non usano mai l'API mantengono il menu predefinito della
piattaforma.

I costruttori restituiscono **handle** interi. Passa quegli handle per modificare
o rimuovere voci.

- `menu.add(title)` — aggiunge un menu di primo livello; restituisce un handle.
- `menu.add(title, items)` — lo stesso, poi aggiunge ogni voce nell'array
  `items`.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — aggiunge
  un menu annidato sotto un handle di menu.
- `menu.item(parent, label, opts?)` — aggiunge una voce a un handle di menu.
- `menu.separator(parent)` — aggiunge un divisore.
- `menu.remove(handle)` — rimuove una voce. Rimuovere un menu rimuove anche i
  suoi discendenti e elimina i loro callback Lua.
- `menu.clear()` — rimuove ogni menu e voce creati dallo script.
- `menu.set_enabled(handle, enabled)` — abilita o disabilita un menu/voce.
- `menu.set_checked(handle, checked)` — imposta lo stato di una voce con segno di
  spunta.
- `menu.set_label(handle, text)` — cambia l'etichetta di un menu o di una voce.

La tabella `opts` per `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Un array `items` può contenere:

- una stringa: l'etichetta di una voce (`"-"` o `"---"` aggiunge un separatore),
- una tabella con `label` (o `text`, o `[1]`) più qualsiasi campo di `opts`,
- una tabella con `separator = true`.

Le voci con segno di spunta si alternano nativamente al clic; il callback può
chiamare `menu.set_checked(handle, value)` per memorizzare esplicitamente lo
stato:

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

Gli acceleratori usano la sintassi di `muda`: prima i modificatori, poi un tasto,
per esempio `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` è Command su
macOS e Control altrove). Una sintassi non valida genera un errore Lua.
L'attivazione degli acceleratori è nativa su macOS; su Windows dipende dal ciclo
dei messaggi dell'applicazione che traduce gli acceleratori, cosa che winit
attualmente non fa, quindi considera lì la stringa come un semplice suggerimento
visivo della scorciatoia.

I callback vengono eseguiti dal ciclo principale, fuori dal rendering e fuori dal
tracciamento dei menu nativi, quindi possono disegnare, cambiare la tela o
aggiungere/rimuovere menu (compresa la propria voce). `canvas.reset(w, h)` chiama
anche `menu.clear()`, perché avvia una scena nuova.

Su Linux/BSD, Crayon compila `muda` senza GTK; le chiamate ai menu vengono
accettate ma non hanno effetto visibile.

## Percorsi dei file

Cinque chiamate accettano un percorso di file: `savepng(path)`,
`music.load(path)`, `sound.load(path)`, `playmusic(path)` e la forma con
percorso di `playsound(id or path)`. Un percorso assoluto viene usato così
com'è. Un percorso relativo viene risolto rispetto alla directory dello script
in esecuzione — la cartella che contiene il file dello script — e non rispetto
alla directory di lavoro corrente di Crayon. L'unione è puramente lessicale:
Crayon non espande `~`, non normalizza `..`, non verifica che il file esista e
non limita l'accesso a una sandbox.

Una directory dello script esiste ogni volta che lo script ha un file: passato
sulla riga di comando, aperto dal Finder o con `open`, oppure aperto o salvato
nell'editor. Crayon canonicalizza il percorso dello script quando può
(altrimenti mantiene il percorso così com'è scritto), quindi uno script con
collegamento simbolico viene risolto dalla cartella del file reale. Un
documento senza titolo e l'input standard (stdin) non hanno un file di script,
quindi i percorsi relativi restano come sono scritti e il sistema operativo li
risolve rispetto alla directory di lavoro del processo, che dipende da come è
stato avviato Crayon (un avvio dal Finder o dal Dock usa in genere `/`). Salva
con nome assegna un percorso al buffer senza titolo, quindi le esecuzioni
successive vengono risolte accanto al file salvato. Il file delle impostazioni
per script in `~/Library/Application Support/Crayon/settings/<hash>.toml` non ha alcun rapporto con la
risoluzione dei percorsi e non cambia.

Gli script `.crayon` non hanno `io`, `os`, `package`, `load`, `loadfile`,
`dofile` né `require`; `savepng`, `playmusic` e `playsound` sono il loro unico
accesso al file system, e seguono le regole precedenti. Gli script `.lua` hanno
le vere variabili globali. `dofile` e `loadfile` sono incapsulati per risolvere i nomi
relativi come le cinque chiamate precedenti. `package.path` ha come prefisso
`<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, quindi `require` cerca accanto allo
script prima di ripiegare su `./?.lua` relativo alla directory corrente e sui
percorsi di sistema; `package.cpath` non viene toccato. Le altre funzioni di
base — `io.open`, `io.lines`, `os.remove`, `os.rename` e il resto di `io` e
`os` — non vengono adattate e restano relative alla directory di lavoro del
processo.

Per esempio, `music.load("sounds/theme.mid")` in `/Users/me/art/game.lua` apre
`/Users/me/art/sounds/theme.mid`; la stessa chiamata da un buffer senza titolo o
dall'input standard apre `sounds/theme.mid` rispetto alla directory di lavoro
del processo. Usa un percorso assoluto quando il risultato non deve dipendere
da come è stato avviato lo script.

## Musica (MIDI tramite SoundFont)

- `music.load(path)` — carica un brano `.mid`. I percorsi relativi vengono
  risolti accanto allo script; vedi la sezione Percorsi dei file.
- `music.play()` — avvia la riproduzione.
- `music.pause()` — mette in pausa la riproduzione.
- `music.stop()` — ferma la riproduzione.
- `music.loop(enabled)` — attiva/disattiva la ripetizione.
- `music.tempo(n)` — imposta il moltiplicatore di tempo.
- `music.volume(v)` — imposta il volume da `0` a `2` (predefinito
  `0.7`); i valori fuori da questo intervallo vengono limitati. Il volume
  musicale principale delle Impostazioni scala il risultato.
- `music.playing()` — vero durante la riproduzione.

La musica va automaticamente in pausa quando la finestra perde il focus (con
«Continua senza focus» disattivato) o quando Crayon viene disattivato, e
riprende dalla stessa posizione quando il focus torna. Un `music.pause()`
esplicito resta in pausa. Con quella preferenza disattivata, spostare il focus
tra due finestre di documento ferma ancora l'audio della finestra precedente
invece di riprenderlo, e gli effetti sonori si fermano ogni volta che la
musica viene messa in pausa in questo modo. Se non è possibile aprire alcun
dispositivo di uscita audio, `music.load` e `music.play` riescono comunque in
silenzio; `music.playing()` resta allora falso.

## Suono (campioni e voci)

- `sound.load(path)` — carica un suono; restituisce un id. I percorsi relativi
  vengono risolti accanto allo script; vedi la sezione Percorsi dei file.
- `sound.play(id, opts?)` — riproduce una volta. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — avvia una voce; restituisce l'id della voce.
  `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — regola il rapporto di intonazione di una voce
  in corso.
- `sound.volume(voice_id, vol)` — regola il volume di una voce in corso.
- `sound.stop(voice_id?)` — ferma una voce, o tutte le voci se omesso.

## Funzioni comode (a misura di bambino)

- `playmusic(path)` — carica e riproduce un file musicale. I percorsi relativi
  vengono risolti accanto allo script; vedi la sezione Percorsi dei file.
- `playsound(id or path)` — riproduce un id di suono oppure carica e riproduce un
  file. Quando viene fornito un percorso, viene risolto accanto allo script;
  vedi la sezione Percorsi dei file.
- `playnote(note, duration?, volume?, attack?, release?)` — riproduce una nota (numero in Hz o
  nome come `"C4"`); durata predefinita 0,3 s, volume predefinito 1,0 (0–1).
  L'API versione 2 aggiunge i tempi di inviluppo opzionali `attack` e `release`
  in secondi: la nota entra in `attack` ed esce negli ultimi `release` secondi,
  mantenendo il volume pieno nel mezzo. `attack` vale 0,01 s per impostazione
  predefinita e `release` il resto della nota. Passare uno dei due nella
  versione 1 è un errore.

## Gamepad

- `gp(name)` — vero mentre è tenuto premuto. Pulsanti: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`,
  `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`,
  `down`, `left`, `right`.
- `gpdown(name)` — vero nel passo in cui viene premuto.
- `gpup(name)` — vero nel passo in cui viene rilasciato.
- `gpaxis(name)` — valore dell'asse in -1..1. Assi: `leftx`, `lefty`, `rightx`,
  `righty`, `lt`, `rt`.
- `gpconnected()` — vero quando è collegato un gamepad.

I grilletti (trigger) possono arrivare come pulsanti (`lt`/`rt`) o come assi a seconda del
controller e della piattaforma; controllare entrambi è l'opzione portabile.

## Uscita

- `savepng(path)` — salva la pagina corrente come PNG. Cattura il buffer su cui
  si sta disegnando attivamente; chiama dopo aver composto una pagina e prima di
  `flip()`. I percorsi relativi vengono risolti accanto allo script; vedi la
  sezione Percorsi dei file.
- `fps(n)` — imposta la frequenza dei fotogrammi del flipbook.
- `help(topic)` — mostra l'aiuto. Stampa solo gli argomenti piatti di `.crayon`;
  gli avvii da riga di comando scrivono nel terminale, mentre la finestra non
  mostra l'output normale. Gli argomenti riservati a Lua (`menu`, `music`,
  `sound`, `window`, `text`, `reset`) vengono segnalati come errori.
