# Le manuel Crayon

**Crayon** est un programme de dessin pour les personnes qui veulent créer des images *et* les faire bouger. Tu dessines en écrivant un **programme** : une liste d'instructions que Crayon suit du haut vers le bas.

Ce manuel commence par les bases et se termine par une petite scène animée : une maison, le soleil et une famille qui te fait signe.

Appuie sur **ÉCHAP** pour retourner la page et voir ton dessin. Appuie de nouveau sur **ÉCHAP** pour revenir à l'éditeur.

---

## 1. Un programme est une liste d'instructions

Un programme, c'est comme une recette. Chaque ligne dit à Crayon de faire une chose. L'ordre compte : si tu dessines le soleil après le ciel, le soleil apparaît par-dessus.

Essaie ceci dans l'éditeur, puis appuie sur ÉCHAP :

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`effacer` remplit la page. `crayon` choisit une couleur. `cercleplein` dessine un cercle plein.

## 2. Les formes

Crayon a des commandes de dessin simples. La plupart prennent des coordonnées en pixels. La toile mesure **1600 pixels de large** et **1200 pixels de haut**. Le coin supérieur gauche est `0 0` ; x augmente vers la droite et y augmente vers le bas.

| Commande | Ce qu'elle dessine |
|---|---|
| `ligne x1 y1 x2 y2` | Une ligne droite |
| `cercle cx cy r` | Le contour d'un cercle |
| `cercleplein cx cy r` | Un cercle plein |
| `ellipse cx cy rx ry` | Le contour d'une ellipse (nécessite un projet en version 2 de l'API) |
| `ellipsepleine cx cy rx ry` | Une ellipse pleine (nécessite un projet en version 2 de l'API) |
| `rectangle x y w h` | Le contour d'un rectangle |
| `rectangleplein x y w h` | Un rectangle plein |
| `polygone x1 y1 x2 y2 ...` | Un contour fermé |
| `polygoneplein x1 y1 x2 y2 ...` | Une forme pleine |
| `point x y` | Un point solide |
| `tache x y` | Un point pâle |

Voici une maison toute simple :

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

## 3. Les couleurs

Utilise des noms de couleurs X11 comme `red`, `skyblue`, `lightyellow` ou `light goldenrod yellow`. Les noms en plusieurs mots doivent être entre guillemets. Tu peux aussi utiliser des couleurs hexadécimales : `#f00` est rouge et `#FF0000` est le même rouge.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Les variables et les calculs

Une **variable** garde une valeur pour que tu puisses l'utiliser plus tard. Ça rend les images plus faciles à modifier. Les noms de variables peuvent aussi être en français, comme `centre_x` ou `rayon` ; Crayon les affiche tels quels dans les erreurs.

```crayon

centre_x = 800
centre_y = 600
rayon = 120
pen orange
fullcircle centre_x centre_y rayon
```

Tu peux faire des calculs avec `+`, `-`, `*` et `/` :

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Prendre des décisions

`si` exécute certaines lignes seulement quand quelque chose est vrai. `sinon` exécute d'autres lignes autrement. `fin` ferme le `si`.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "Bravo !"
else
  pen red
  drawtext "Essaie encore"
end
```

## 6. Répéter des choses

Une `boucle` répète les lignes à l'intérieur jusqu'à ce que quelque chose l'arrête. `arrêter` quitte la boucle. `fin` ferme la boucle.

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

## 7. L'animation avec le retournement

Crayon peut montrer des images comme un folioscope. `animation` démarre le folioscope. Chaque fois que tu appelles `tourner`, Crayon montre le dessin actuel et attend l'image suivante. `arrêtanimation` arrête.

```crayon

flipon 30
image = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + image * 8 300 80
  image = image + 1
  if image > 100 then
    break
  end
  flip
end
flipoff
```

Le nombre après `animation` est la fréquence d'images : 30 images par seconde.

## 8. Une scène complète : la maison, le soleil et la famille

Maintenant, mettons tout ensemble. Ce programme dessine une maison, un soleil et trois personnes. Le soleil traverse le ciel et les personnes font signe.

```crayon

flipon 30
image = 0
soleilx = 250

loop
  clear skyblue

  -- soleil et rayons
  pen yellow
  fullcircle soleilx 240 90
  line soleilx - 140 240 soleilx - 100 240
  line soleilx + 100 240 soleilx + 140 240
  line soleilx 100 soleilx 140
  line soleilx 340 soleilx 380
  line soleilx - 100 140 soleilx - 70 170
  line soleilx + 100 140 soleilx + 70 170
  line soleilx - 100 340 soleilx - 70 310
  line soleilx + 100 340 soleilx + 70 310

  -- sol
  pen green
  fullrectangle 0 900 1600 300

  -- maison
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- personnes
  salut = image % 20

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

  -- bras qui font signe
  if salut < 10 then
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

  image = image + 1
  soleilx = 250 + (image * 6) % 1100
  flip
end
```

Le soleil bouge parce que `soleilx` change à chaque image. Les bras changent parce que `salut` alterne entre deux poses. La `boucle` continue de dessiner de nouvelles images, et `tourner` les montre.

## 9. Le texte

`dessinertexte` écrit du texte au curseur et passe à la ligne suivante :

```crayon

pen black
drawtext "Bonjour !"
drawtext "Crayon peut aussi écrire."
```

Les styles de texte sont des mots comme `gras`, `italique`, `souligné`, `mince`, `trèsgras`, `condensé` et `étendu`.

```crayon

drawtext "Grande nouvelle" bold
drawtext "Une note discrète" italic
```

Les projets peuvent aussi afficher des images. `drawimage "assets/picture.png" 100 100 320 240` imprime une image locale dans le dessin, dans l'ordre des traits de crayon. L'image repose sur le papier comme le dessin, et un fichier manquant ou abîmé affiche un carré noir avec un X rouge au lieu d'arrêter le programme. Les images fonctionnent dans les projets en version 2 de l'API ; les scripts isolés restent en version 1.

## 10. Quand quelque chose ne va pas

Crayon t'indique le fichier et la ligne quand un programme contient une erreur, et retourne à l'éditeur avec la ligne surlignée.

Erreurs courantes :

| Erreur | Quoi faire |
|---|---|
| `crayon blurple` | Utilise un vrai nom de couleur X11 ou une couleur hexadécimale |
| `ligne 10 20` | `ligne` a besoin de quatre nombres |
| `cercle` | `cercle` a besoin de trois nombres |
| Un `fin` manquant | Ferme chaque `boucle` et chaque `si` |

La commande `aide` montre la liste des commandes. Dans l'éditeur, `aide("cercle")` montre les détails d'une commande.

## 11. Où aller ensuite

Essaie de changer les couleurs, la taille de la maison ou la vitesse du soleil. Ajoute d'autres personnes, des étoiles ou des nuages. Quand tu seras à l'aise, tu peux aussi écrire des scripts `.lua`, qui ont tout le langage Lua à leur disposition.

La plupart des scripts sont des **scripts isolés** : un seul fichier `.crayon` ou `.lua` qui s'exécute tout seul. Les scripts isolés utilisent toujours la version 1 de l'API et des noms de commandes et de mots-clés en anglais. Un **projet** est un fichier `.crapp` qui regroupe des scripts, des images et un manifeste. Le champ `api_version` du manifeste choisit la version de l'API du projet, 1 ou 2, et peut donner des noms traduits aux commandes et aux mots-clés via `[localization.language]`. L'onglet **Détails** affiche la version de l'API et la langue ; les nouveaux projets créés lorsque l'application est dans une autre langue contiennent le vocabulaire traduit correspondant.


**Amuse-toi à dessiner !**
