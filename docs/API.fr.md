# Référence de l'API Crayon

Globales Lua mises à la disposition des scripts exécutés par Crayon. Les scripts peuvent être des fichiers `.lua` ou des fichiers `.crayon` (voir `CRAYONLANG.md`). Sur macOS, cette référence est aussi disponible sous **Aide > Référence de l'API Lua**.

## L'éditeur et le retournement de page

Chaque document vit dans sa propre fenêtre, et chaque fenêtre est une feuille de papier. Le recto est le dessin ; le verso est un éditeur pour le script de cette fenêtre. ÉCHAP retourne la page autour de son centre vertical avec un peu de perspective. Quitter l'éditeur en appuyant sur ÉCHAP exécute le tampon sur une page fraîche, ce qui te montre le résultat au recto.

- Un script passé sur la ligne de commande s'exécute immédiatement et s'ouvre côté dessin. L'éditeur contient sa source.
- Sans script, Crayon ouvre une fenêtre sur le verso de l'éditeur avec un petit programme de départ.
- Nouveau Crayon, Nouveau Lua, Ouvrir… et les documents ouverts par Finder/`open` ouvrent chacun une nouvelle fenêtre ; ouvrir un fichier déjà ouvert met plutôt sa fenêtre au premier plan.
- Seule la fenêtre qui a le focus exécute du Lua, anime, joue de l'audio et fait clignoter son curseur. Les fenêtres sans focus se figent sur leur dernière image et leur audio s'arrête ; elles reprennent quand elles reçoivent le focus. Les menus créés par un script suivent la fenêtre active. L'option **Continuer à fonctionner sans focus** des Réglages permet plutôt à chaque fenêtre de continuer à fonctionner tant que Crayon est l'application active (les entrées et les menus restent liés à la fenêtre active).
- **Crayon > Réglages…** (Cmd+,) ouvre un panneau natif à enregistrement automatique : texture du papier, manette, sortie audio, taille du texte de l'éditeur, comportement des fenêtres en arrière-plan et volumes maîtres de la musique et des effets sonores. Les changements s'appliquent immédiatement à toutes les fenêtres ouvertes et persistent dans `~/Library/Application Support/Crayon/preferences.toml`. Le papier par défaut est nommé **Papier** dans les Réglages, mais il est enregistré comme `subtle` ; `--paper` remplace le choix enregistré pour un lancement.
- Chaque fenêtre a son propre éditeur (numéros de ligne, couleurs syntaxiques, sélection, annuler/rétablir, curseur) et ses propres réglages. L'éditeur ne modifie qu'un fichier à la fois ; il n'y a pas d'onglets.
- Enregistrer/Enregistrer sous visent la fenêtre active. Fermer la fenêtre propose d'enregistrer les modifications de cette fenêtre, puis la ferme. Sur macOS, l'application reste en marche sans fenêtre (Dock/Nouveau/Ouvrir en rouvre une) ; les autres plateformes quittent avec la dernière fenêtre. Quitter demande confirmation pour chaque fenêtre modifiée et annule l'opération sur Annuler.
- Quand une exécution échoue, cette fenêtre revient à son éditeur, la ligne fautive est teintée et l'explication apparaît dans un panneau pleine taille juste sous cette ligne. Les erreurs sans ligne source apparaissent dans un panneau en bas. Les erreurs de compilation te gardent dans l'éditeur au lieu de retourner vers un dessin vide.
- ÉCHAP est réservé au retournement et n'est pas transmis au `key("escape")` des scripts.

`print` et la sortie valide de `help` ne sont pas affichées dans l'éditeur ; elles sont imprimées dans le terminal seulement pour les lancements en ligne de commande. Les erreurs avec une ligne source apparaissent sous cette ligne, et toutes les autres dans un panneau en bas. `help` écrit la référence plate `.crayon` ; les sujets réservés à Lua comme `menu`, `music`, `text.*` et `window` sont signalés comme des erreurs.

Le menu **Insertion** de l'éditeur propose un sélecteur de couleur et une palette X11 avec recherche (macOS seulement), ainsi que des extraits de langage et d'API de dessin/texte. Les extraits suivent la langue et la locale du script, remplacent la sélection et s'annulent en une seule étape.

## Manuel

Sur macOS, **Aide > Manuel Crayon** ouvre un guide Markdown défilant dans sa propre fenêtre. Il présente la programmation, explique le langage `.crayon` avec des tableaux et des exemples, et construit une scène animée avec une maison et une famille. La fenêtre du manuel se ferme avec Cmd+W ; les fenêtres de document restent ouvertes.

## Versionnement de l'API et localisation


La version 1 utilise les noms actuels (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) et les boutons de manette nommés (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`) ; les anciennes graphies avec trait de soulignement et les noms de boutons à une lettre ne sont pas des alias. Les alias documentés `plot`/`rect`/`fullrect` font toujours partie de la v1. La version 2 ajoute les appels `language()` et `cursor()`, les commandes `ellipse`/`fullellipse` (avec les alias anglais seulement `oval`/`fulloval`), les arguments d'enveloppe `attack`/`release` de `playnote` et l'API d'images ; en version 1, ces noms ne sont pas réservés et peuvent servir d'identifiants ordinaires.

Un projet hébergé peut déclarer un vocabulaire dans la table `[localization.language]` de `manifest.toml` : mot canonique -> mot localisé. Ces alias s'appliquent à tous les scripts du projet, sont réservés dans les noms de variables et remplacent le nom canonique anglais pour ce concept. Le champ `locale` du manifeste n'est que des métadonnées. Les fichiers de langue intégrés sont les traductions de l'interface de l'application et la source que l'éditeur utilise pour suggérer le vocabulaire. Les couleurs, les noms de notes et les noms de curseur restent en anglais canonique. L'aide plate `.crayon` et les erreurs de l'API suivent le vocabulaire du projet.

Les scripts `.lua` d'un projet utilisent la version d'API du manifeste mais restent uniquement en anglais pour les mots de code. Ils conservent les vraies globales, enveloppées dans un proxy sensible à la version qui signale les noms d'API supprimés et retient les appels réservés à une version (comme `language()` ou `image` avant la version 2).

Les locales d'interface intégrées sont `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` et `ko`. Les scripts `.crayon` localisés produisent toujours du Lua canonique, donc les tables de l'API et le comportement de Lua ne changent pas.

Les noms de variables `.crayon` peuvent utiliser des caractères non ASCII (par exemple le cyrillique `счёт`). Le transpileur les remplace par des noms internes stables `_cz_…` et restaure l'orthographe d'origine dans les messages d'erreur ; les noms ASCII et les scripts `.lua` restent inchangés.

La langue de l'interface de l'application suit la langue du système macOS et peut être choisie dans les Réglages (**Langue**) ou remplacée pour un lancement avec `--locale fr`. Les nouveaux projets utilisent la langue de l'application pour générer un programme de départ localisé et les alias de manifeste correspondants. Les fichiers de langue sont intégrés et peuvent être étendus ou remplacés dans `~/Library/Application Support/Crayon/locales/*.toml` ; voir [LOCALIZATION.md](LOCALIZATION.md).

## Erreurs

Les erreurs d'API sont signalées avec la ligne du script, la fonction, l'argument et ce qui était attendu :

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Les options sont strictes : les booléens exigent `true` ou `false`, les nombres exigent un nombre, et les noms ou valeurs d'options inconnus sont signalés plutôt qu'ignorés silencieusement.

## Dessin

Les coordonnées et les rayons de dessin doivent être finis et dans ±1e9. Les segments et les formes pleines sont découpés à la toile, donc des valeurs très grandes ne peuvent pas bloquer l'application ; elles dessinent simplement leur portion visible.

- `line(x1, y1, x2, y2[, color])` — ligne droite avec le crayon courant.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — arc. 0° est à droite, 90° vers le bas.
- `circle(cx, cy, r[, color])` — contour de cercle.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — contour d'ellipse, avec le rayon horizontal `rx` et le rayon vertical `ry`. `oval` est un alias anglais (API version 2).
- `rectangle(x, y, w, h[, color])` — contour de rectangle.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — contour de polygone fermé passant par les points ; les points consécutifs sont reliés et le dernier se raccorde au premier. Exige au moins 3 paires `(x, y)` et un nombre pair d'arguments.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — polygone plein selon la règle pair-impair. Remplit des étendues solides (comme `fullrectangle`) plutôt que le crayon pâle, donc les grandes formes restent opaques et peu coûteuses. Nécessite au moins 3 paires `(x, y)`. `color` est optionnel et accepte tout nom de couleur ou valeur hexadécimale ; sa valeur par défaut est la couleur du crayon actif.
- `fullrectangle(x, y, w, h[, color])` — rectangle solide.
- `fullcircle(cx, cy, r[, color])` — cercle plein. `color` est optionnel et accepte tout nom de couleur ou valeur hexadécimale.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — ellipse pleine, avec le rayon horizontal `rx` et le rayon vertical `ry`. `fulloval` est un alias anglais (API version 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — secteur plein. `color` est optionnel et accepte tout nom de couleur ou valeur hexadécimale.
- `dot(x, y, color?)` — un point solide à l'opacité standard du crayon (85 %), en utilisant la largeur du crayon courant. `color` est optionnel.
- `plot(x, y, color?)` — alias de `dot` (conservé pour compatibilité).
- `blot(x, y[, color])` — une marque de pinceau pâle avec le crayon courant. Répète-la pour construire tes propres traits texturés ; `line`, `circle` et `arc` sont faits de séquences de ces marques. (C'était l'ancien comportement de `plot`.)
- `floodfill(x, y[, color])` — remplit la région contiguë.
- `clear([color])` — efface la page courante, en la remplissant optionnellement d'une couleur.

## Images (API version 2, projets hébergés seulement)

Les images sont des fichiers locaux à l'intérieur d'un projet `.crapp`. Elles sont composées dans la toile du crayon au moment de l'appel de dessin, donc elles s'intercalent avec les lignes, les remplissages et le texte dans l'ordre du source ; la texture du papier est ensuite multipliée sur toute la page. Les formats pris en charge sont PNG, JPEG, GIF (première image), BMP et WebP. Les chemins sont résolus par rapport au dossier du fichier d'entrée, puis à la racine du projet, et doivent rester dans le cache d'exécution du projet. Une image manquante, corrompue, non prise en charge ou trop volumineuse dessine une boîte noire opaque avec une croix rouge et signale une erreur sans arrêter le script. Le décodage se fait en arrière-plan : dessiner une image pas encore prête est transparent, et l'image apparaît la prochaine fois que le script la dessine. Le tampon par défaut est légèrement translucide avec un débord alpha d'un pixel, donc le travail au crayon en dessous reste faiblement visible ; `stamp` le remplace.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — la globale plate `.crayon` et Lua. `w` ou `h` peut valoir `nil` : un `nil` préserve le rapport d'aspect, les deux `nil` utilisent la taille naturelle.
- `image.load(path)` — renvoie un identifiant entier, dédoublonné par chemin résolu. Ne bloque jamais ; un mauvais chemin devient une entrée `"error"`.
- `image.status(id_or_path)` — renvoie `"loading"`, `"ready"` ou `"error"`.
- `image.size(id)` — largeur et hauteur naturelles, ou `nil, nil` jusqu'à ce que l'image soit prête.
- `image.draw(id, x, y, opts?)` — options : `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (degrés, sens horaire), `ox`/`oy` (pivot normalisé, par défaut 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multiplie RVB) et `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — rectangle de destination explicite.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — sous-rectangle source ; la destination prend par défaut la taille de la source.
- `image.unload(id)` et `image.clear_cache()` — libèrent les données décodées. Les pixels déjà estampés sur la page courante restent jusqu'à ce que la page soit effacée ou que le script redessine.
- L'API d'images n'est pas disponible pour les scripts autonomes ni pour les projets en version 1 de l'API.

## Crayon

- `pen(color)` ou `pen(color, radius)` — règle la couleur (et la largeur optionnelle 1..24).
- `thickness(n)` — règle le rayon du pinceau.
- Couleurs : partout où une couleur est acceptée — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — utilise n'importe quel nom de couleur X11, par ex. `red`, `skyblue`, `light goldenrod yellow`, `gray42`, ou la notation hexadécimale `#f00` / `#FF0000` (3 ou 6 chiffres, insensible à la casse). La recherche est insensible à la casse et ignore les espaces, les traits d'union et les traits de soulignement. La table complète se trouve dans `assets/x11-colors.txt` (la source de vérité unique) ; règle `CRAYON_COLORS=/path/to/file` pour utiliser une autre table de la même forme `R G B name`. Dans les fichiers `.crayon`, mets les noms en plusieurs mots entre guillemets : `pen "light goldenrod yellow"`. Les noms inconnus et l'hexadécimal malformé lèvent une erreur Lua avec l'emplacement du script et un court indice.

## Texte

Le texte utilise la police variable intégrée **Noto Sans Mono**. Les coordonnées sont le coin supérieur gauche de la boîte de ligne (comme `rectangle`), et le curseur du terminal commence à `(16, 16)`. Un seul appel de texte accepte au plus 10 000 caractères ; les chaînes plus longues lèvent une erreur plutôt que de bloquer la boucle d'événements.

- `drawtext(text, attributes?, color?)` — impression de style terminal : dessine au curseur et passe à la ligne suivante (comme `println`). Utilise par défaut la couleur du crayon actif. Avec deux arguments, une table ou un mot-clé de style reconnu est traité comme des attributs ; tout le reste est traité comme une couleur.
- `text.print(text, opts?)` — dessine au curseur et avance horizontalement. Les sauts de ligne intégrés passent à la ligne suivante.
- `text.println(text?, opts?)` — imprime (par défaut `""`), puis passe à la ligne suivante à la marge gauche courante.
- `text.draw(text, x, y, opts?)` — dessine à des coordonnées explicites sans déplacer le curseur. Les sauts de ligne avancent vers le bas.
- `text.at(x, y)` — déplace le curseur et règle la marge gauche pour les lignes suivantes.
- `text.newline(n?)` — descend de `n` lignes (par défaut `1`) et revient à la marge.
- `text.pos()` — retourne `x, y` du curseur.
- `text.attributes(opts)` — fusionne des valeurs par défaut persistantes, y compris `color`.
- `text.reset()` — restaure les attributs et la couleur par défaut et remet le curseur à zéro.
- `text.measure(text, opts?)` — retourne `width, height` en pixels.

Table d'options :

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

Chaînes de mots-clés de style : `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (graisse 900), `condensed`, `expanded`, `underline`. Plusieurs peuvent être combinés dans une seule chaîne, par ex. `"bold italic"`. Comme `black` est un mot-clé de style, écris `#000000` quand tu veux la couleur dans un `drawtext` à deux arguments autrement ambigu. L'alias localisé de cette graisse, `noir`, suit la même règle.

Priorité des couleurs : une `color` de table d'options, puis une couleur positionnelle explicite, puis un `text.attributes{ color = ... }` persistant, puis la couleur du crayon actif.

`clear()` remet le curseur à la marge mais préserve les attributs de texte ; `canvas.reset()` et `text.reset()` restaurent les valeurs par défaut.

## Pages (folioscope)

- `flipon(fps)` — active le mode folioscope à double tampon.
- `flip()` — échange les tampons et cède jusqu'à l'image suivante.
- `flipoff()` — désactive le mode folioscope.

## Temps et minuteries (API version 2)

- `time()` — secondes de temps actif depuis le début de cette exécution. L'horloge s'arrête quand la fenêtre est en pause ou sans focus (sauf si les fenêtres en arrière-plan sont activées), donc elle ne saute jamais après une pause.
- `wait(seconds)` — suspend le script en cours pendant ce nombre de secondes de temps actif. `wait(0)` reprend à la prochaine boucle. Seul le script en cours peut attendre ; les rappels de menu et de minuterie ne le peuvent pas.
- `timers.after(delay, fn)` — exécute `fn` une fois après `delay` secondes actives. Retourne un identifiant de minuterie.
- `timers.every(interval, fn[, options])` — exécute `fn` toutes les `interval` secondes actives. Retourne un identifiant. `options.immediate` déclenche tout de suite ; `options.count` arrête après ce nombre d'exécutions.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — contrôlent une minuterie ; chacun retourne `true` si l'identifiant était encore actif.
- `timers.remaining(id)` — secondes actives avant le prochain déclenchement, ou `nil`.
- `timers.clear()` — annule toutes les minuteries.

Les rappels de minuterie s'exécutent entre les images sur l'état Lua principal, comme les rappels de menu : ils peuvent dessiner et modifier les minuteries mais ne peuvent pas appeler `wait()`. Un projet en pause ne déclenche pas de rappels en retard en rafale. `timers.*` existe seulement en Lua, car `.crayon` n'a pas de syntaxe d'objet.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Toile

- `canvas.speed(n)` — cadence 0..10 (0 instantané, 6 par défaut).
- `canvas.reset(w, h)` — redimensionne/efface toutes les pages. Chaque dimension doit être `1..4096` ; les valeurs plus grandes lèvent une erreur au lieu d'allouer une toile non bornée.
- `canvas.w()`, `canvas.h()` — taille courante.

## Entrées

- `key(name)` — vrai pendant que la touche est enfoncée.
- `keydown(name)` — vrai à l'étape où la touche est enfoncée.
- `keyup(name)` — vrai à l'étape où la touche est relâchée.
- `mouse()` — retourne `x, y` en coordonnées de la toile.
- `mouse.window()` — retourne `x, y` en pixels de fenêtre.
- `mousedown(btn)` — vrai pendant que le bouton est enfoncé (`left`, `right`, `middle`).
- `mouseclick(btn)` — vrai à l'étape où le bouton est cliqué.
- `cursor(name)` — choisit le pointeur de la souris (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` restaure `default` ; `none` le cache. **Nécessite API version 2.**

Noms de touches : `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ÉCHAP est réservé au retournement de la page et n'est pas transmis aux scripts.

## Fenêtre et écran

- `window.width()`, `window.height()` — zone cliente en **pixels physiques**.
- `window.scale()` — facteur d'échelle DPI (par exemple `2.0` sur un écran Retina).
- `window.focused()` — vrai pendant que la fenêtre de dessin a le focus clavier.
- `screen.width()`, `screen.height()` — taille de l'écran principal en **points logiques**.
- `canvas.w()`, `canvas.h()` — résolution de la toile en pixels ; elle peut différer de la taille de la fenêtre parce que la toile est mise à l'échelle pour s'ajuster.

## Réglages

Chaque script obtient un fichier TOML persistant à `~/Library/Application Support/Crayon/settings/<hash>.toml`, où le hachage est dérivé du chemin normalisé du script. Le script sans titre/de l'éditeur utilise le contexte `<console>`. Déplacer ou renommer un script commence un nouveau fichier de réglages.

- `setting()` — retourne un tableau trié des clés de premier niveau.
- `setting(key)` — retourne la valeur, ou `nil` quand la clé est absente.
- `setting(key, value)` — enregistre la valeur ; passer `nil` retire la clé.

Les valeurs peuvent être des booléens, des nombres finis, des chaînes et des tables imbriquées (tables associatives ou tableaux 1..n). Les fonctions, userdata, threads, tables cycliques et NaN/Infini sont rejetés avec une erreur.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` est une fonction globale plate, donc elle fonctionne aussi dans `.crayon` :

```crayon
setting volume 0.7
volume = setting("volume")
```

Le fichier de réglages est du TOML modifiable par l'utilisateur. Un fichier malformé est signalé au démarrage et le script commence avec des réglages vides ; écrire un réglage réécrit ensuite le fichier sous forme TOML normalisée (les commentaires ne sont pas conservés).

### Préférences de l'application (macOS)

**Crayon > Réglages…** (Cmd+,) ouvre un seul panneau natif qui enregistre à chaque changement, sans boutons OK/Annuler. Les préférences sont communes à l'application (pas par script) et vivent dans `~/Library/Application Support/Crayon/preferences.toml` :

- **Papier** choisit la texture par défaut. En interne et sur la ligne de commande, le défaut clair reste `subtle` ; **Parchemin** est `parchment` et **Blanc uni** est `none`. Un drapeau `--paper` explicite remplace la valeur enregistrée pour ce lancement seulement.
- **Manette** choisit **N'importe quelle manette** (la première manette connectée) ou un modèle précis. Si elle n'est pas disponible, Crayon utilise la première manette connectée.
- **Sortie audio** choisit le réglage du système ou un périphérique nommé. Un périphérique absent revient au défaut avec un message ; la musique en cours redémarre sur le nouveau périphérique.
- **Taille du texte** met à l'échelle chaque éditeur (Petite, Moyenne, Grande).
- **Continuer à fonctionner sans focus** garde toutes les fenêtres en marche tant que Crayon est l'application active. Quand l'option est désactivée, seule la fenêtre active fonctionne et l'audio des fenêtres sans focus s'arrête.
- **Musique** et **Effets sonores** sont des volumes maîtres (0–100 %) multipliés par les volumes `music.volume`/`sound` propres à chaque script.

Les changements s'appliquent immédiatement à toutes les fenêtres ouvertes, et les nouvelles fenêtres les héritent.

## Langue

- `language()` — renvoie le code de langue de l'interface (`"en"`, `"fr"`, `"de"`, …) choisi dans les Réglages ou avec `--locale`, et non la langue du système ou le vocabulaire du manifeste du projet. **Nécessite API version 2.**

## Menu (Lua seulement)

Les menus de script vivent du côté **exécution** de la page : la barre de l'éditeur affiche Fichier et Aide, et le passage au dessin les remplace par les menus du script (le menu d'application Crayon reste disponible). Revenir à l'éditeur restaure Fichier et Aide.

`menu` construit des menus natifs. Il ne fait intentionnellement **pas** partie de `.crayon` : ce langage n'a pas d'objets ni d'accès aux membres. Les menus appartiennent au script en cours ; sur macOS, le menu d'application standard (À propos/Masquer/Quitter, y compris Cmd+Q) est conservé à côté des menus du script. La barre de menus est créée paresseusement au premier `menu.add`, donc les scripts qui n'utilisent jamais l'API gardent le menu par défaut de la plateforme.

Les constructeurs retournent des **handles** entiers. Repasse ces handles pour modifier ou retirer des entrées.

- `menu.add(title)` — ajoute un menu de premier niveau ; retourne un handle.
- `menu.add(title, items)` — fait de même, puis ajoute chaque entrée du tableau `items`.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — ajoute un menu imbriqué sous un handle de menu.
- `menu.item(parent, label, opts?)` — ajoute un élément à un handle de menu.
- `menu.separator(parent)` — ajoute un séparateur.
- `menu.remove(handle)` — retire une entrée. Retirer un menu retire aussi ses descendants et supprime leurs callbacks Lua.
- `menu.clear()` — retire tous les menus et éléments créés par un script.
- `menu.set_enabled(handle, enabled)` — active ou désactive un menu ou un élément.
- `menu.set_checked(handle, checked)` — règle l'état d'un élément à cocher.
- `menu.set_label(handle, text)` — change l'étiquette d'un menu ou d'un élément.

La table `opts` pour `menu.item` :

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Un tableau `items` peut contenir :

- une chaîne : une étiquette d'élément (`"-"` ou `"---"` ajoute un séparateur),
- une table avec `label` (ou `text`, ou `[1]`) plus des champs `opts`,
- une table avec `separator = true`.

Les éléments à cocher basculent nativement quand on clique ; le callback peut appeler `menu.set_checked(handle, value)` pour enregistrer l'état explicitement :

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

Les accélérateurs utilisent la syntaxe de `muda` : modificateurs d'abord, puis une touche, par exemple `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` est Commande sur macOS et Contrôle ailleurs). Une syntaxe invalide lève une erreur Lua. L'activation des accélérateurs est native sur macOS ; sur Windows, elle dépend de la boucle de messages de l'application qui traduit les accélérateurs, ce que winit ne fait pas actuellement, donc traite la chaîne là-bas comme un indice de raccourci affiché.

Les callbacks s'exécutent depuis la boucle principale, hors du rendu et hors du suivi natif des menus, donc ils peuvent dessiner, modifier la toile ou ajouter/retirer des menus (y compris leur propre entrée). `canvas.reset(w, h)` appelle aussi `menu.clear()`, puisqu'il démarre une scène fraîche.

Sur Linux/BSD, Crayon compile `muda` sans GTK ; les appels de menu sont acceptés mais n'ont aucun effet visible.

## Chemins de fichiers

Cinq appels prennent un chemin de fichier : `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` et la forme avec chemin de `playsound(id or path)`. Un chemin absolu est utilisé tel quel. Un chemin relatif est résolu par rapport au répertoire du script en cours — le dossier qui contient le fichier du script — et non par rapport au répertoire de travail courant de Crayon. La jointure est purement lexicale : Crayon ne développe pas `~`, ne normalise pas `..`, ne vérifie pas que le fichier existe et ne limite pas l'accès à un bac à sable.

Un répertoire de script existe dès que le script a un fichier : passé sur la ligne de commande, ouvert depuis le Finder ou `open`, ou ouvert ou enregistré dans l'éditeur. Crayon canonicalise le chemin du script quand il le peut (sinon il garde le chemin tel qu'écrit), donc un script symboliquement lié est résolu depuis le dossier du vrai fichier. Un document sans titre et l'entrée standard (stdin) n'ont pas de fichier de script : les chemins relatifs restent tels quels et le système d'exploitation les résout par rapport au répertoire de travail du processus, qui dépend du mode de lancement de Crayon (un lancement depuis le Finder ou le Dock utilise généralement `/`). Enregistrer sous donne un chemin au tampon sans titre, donc les exécutions suivantes sont résolues à côté du fichier enregistré. Le fichier de réglages par script à `~/Library/Application Support/Crayon/settings/<hash>.toml` n'a aucun rapport avec la résolution des chemins et ne change pas.

Les scripts `.crayon` n'ont ni `io`, ni `os`, ni `package`, ni `load`, ni `loadfile`, ni `dofile`, ni `require` ; `savepng`, `playmusic` et `playsound` sont leur seul accès au système de fichiers, et ils suivent les règles ci-dessus. Les scripts `.lua` disposent des véritables variables globales. `dofile` et `loadfile` sont enveloppés pour résoudre les noms relatifs comme les cinq appels ci-dessus. `package.path` est préfixé par `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, donc `require` cherche à côté du script avant de revenir au `./?.lua` relatif au répertoire courant et aux chemins système ; `package.cpath` n'est pas modifié. Les autres fonctions de base — `io.open`, `io.lines`, `os.remove`, `os.rename` et le reste de `io` et `os` — ne sont pas ajustées et restent relatives au répertoire de travail du processus.

Par exemple, `music.load("sounds/theme.mid")` dans `/Users/me/art/game.lua` ouvre `/Users/me/art/sounds/theme.mid` ; le même appel depuis un tampon sans titre ou l'entrée standard ouvre `sounds/theme.mid` par rapport au répertoire de travail du processus. Utilisez un chemin absolu quand le résultat ne doit pas dépendre du mode de lancement du script.

## Musique (MIDI via SoundFont)

- `music.load(path)` — charge une chanson `.mid`. Les chemins relatifs sont résolus à côté du script ; voir la section Chemins de fichiers.
- `music.play()` — démarre la lecture.
- `music.pause()` — met la lecture en pause.
- `music.stop()` — arrête la lecture.
- `music.loop(enabled)` — active ou désactive la boucle.
- `music.tempo(n)` — règle le multiplicateur de tempo.
- `music.volume(v)` — règle le volume de `0` à `2` (par défaut `0.7`) ; les valeurs hors de cette plage sont ramenées dans les bornes. Le volume musical principal des réglages multiplie le résultat.
- `music.playing()` — vrai pendant la lecture.

La musique se met automatiquement en pause lorsque la fenêtre perd le focus (si « Continuer à fonctionner sans focus » est désactivé) ou lorsque Crayon est désactivé, et reprend à la même position au retour du focus. Un `music.pause()` explicite reste en pause. Avec cette préférence désactivée, passer le focus d'une fenêtre de document à l'autre arrête toujours l'audio de la fenêtre précédente au lieu de le reprendre, et les effets sonores s'arrêtent chaque fois que la musique est mise en pause de cette façon. Si aucun périphérique de sortie audio ne peut être ouvert, `music.load` et `music.play` réussissent quand même silencieusement ; `music.playing()` reste alors faux.

## Son (échantillons et voix)

- `sound.load(path)` — charge un son ; retourne un id. Les chemins relatifs sont résolus à côté du script ; voir la section Chemins de fichiers.
- `sound.play(id, opts?)` — joue une fois. `opts` : `{ volume, pitch }`.
- `sound.start(id, opts?)` — démarre une voix ; retourne l'id de la voix. `opts` : `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — ajuste le ratio de hauteur d'une voix en cours.
- `sound.volume(voice_id, vol)` — ajuste le volume d'une voix en cours.
- `sound.stop(voice_id?)` — arrête une voix, ou toutes les voix si omis.

## Commodités (pour les enfants)

- `playmusic(path)` — charge et joue un fichier de musique. Les chemins relatifs sont résolus à côté du script ; voir la section Chemins de fichiers.
- `playsound(id or path)` — joue un id de son ou charge et joue un fichier. Lorsqu'un chemin est fourni, il est résolu à côté du script ; voir la section Chemins de fichiers.
- `playnote(note, duration?, volume?, attack?, release?)` — joue une note (nombre en Hz ou nom comme "C4"); durée par défaut 0,3 s, volume par défaut 1,0 (0–1). La version 2 de l'API ajoute les temps d'enveloppe facultatifs `attack` et `release`, en secondes : la note apparaît pendant `attack` et disparaît pendant les `release` dernières secondes, en gardant le volume maximal entre les deux. `attack` vaut 0,01 s par défaut et `release` le reste de la note. Fournir l'un ou l'autre en version 1 est une erreur.

## Manette

- `gp(name)` — vrai pendant que le bouton est enfoncé. Boutons : `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — vrai à l'étape où le bouton est enfoncé.
- `gpup(name)` — vrai à l'étape où le bouton est relâché.
- `gpaxis(name)` — valeur d'axe dans -1..1. Axes : `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — vrai quand une manette est connectée.

Les gâchettes peuvent arriver comme boutons (`lt`/`rt`) ou comme axes selon la manette et la plateforme ; vérifier les deux est l'option portable.

## Sortie

- `savepng(path)` — enregistre la page courante en PNG. Capture le tampon en cours de dessin ; appelle après avoir composé une page et avant `flip()`. Les chemins relatifs sont résolus à côté du script ; voir la section Chemins de fichiers.
- `fps(n)` — règle la fréquence d'images du folioscope.
- `help(topic)` — affiche l'aide. N'imprime que les sujets plats `.crayon` ; les lancements en ligne de commande écrivent dans le terminal, tandis que la fenêtre n'affiche pas la sortie normale. Les sujets réservés à Lua (`menu`, `music`, `sound`, `window`, `text`, `reset`) sont signalés comme des erreurs.
