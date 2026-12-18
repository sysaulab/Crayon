# Le manuel Crayon

**Crayon** est un programme de dessin pour les personnes qui veulent créer des images *et* les faire bouger. Tu dessines en écrivant un **programme** : une liste d'instructions que Crayon suit du haut vers le bas.

Ce manuel commence par les bases et se termine par une petite scène animée : une maison, le soleil et une famille qui te fait signe.

Appuie sur **ÉCHAP** pour retourner la page et voir ton dessin. Appuie de nouveau sur **ÉCHAP** pour revenir à l'éditeur.

---

## 1. Un programme est une liste d'instructions

Un programme, c'est comme une recette. Chaque ligne dit à Crayon de faire une chose. L'ordre compte : si tu dessines le soleil après le ciel, le soleil apparaît par-dessus.

Essaie ceci dans l'éditeur, puis appuie sur ÉCHAP :

```crayon
-- version 1
-- translate clear effacer
-- translate fullcircle cercleplein
-- translate pen crayon

effacer skyblue
crayon yellow
cercleplein 800 300 100
```

`effacer` remplit la page. `crayon` choisit une couleur. `cercleplein` dessine un cercle plein.

## 2. Les formes

Crayon a des commandes de dessin simples. La plupart prennent des coordonnées en pixels. La toile mesure **1600 pixels de large** et **1200 pixels de haut**. Le coin supérieur gauche est `0 0` ; x augmente vers la droite et y augmente vers le bas.

| Commande | Ce qu'elle dessine |
|---|---|
| `ligne x1 y1 x2 y2` | Une ligne droite |
| `cercle cx cy r` | Le contour d'un cercle |
| `cercleplein cx cy r` | Un cercle plein |
| `ellipse cx cy rx ry` | Le contour d'une ellipse (version 2) |
| `ellipsepleine cx cy rx ry` | Une ellipse pleine (version 2) |
| `rectangle x y w h` | Le contour d'un rectangle |
| `rectangleplein x y w h` | Un rectangle plein |
| `polygone x1 y1 x2 y2 ...` | Un contour fermé |
| `polygoneplein x1 y1 x2 y2 ...` | Une forme pleine |
| `point x y` | Un point solide |
| `tache x y` | Un point pâle |

Voici une maison toute simple :

```crayon
-- version 1
-- translate fullpolygon polygoneplein
-- translate fullrectangle rectangleplein
-- translate pen crayon

crayon brown
rectangleplein 550 600 400 300
crayon red
polygoneplein 520 600 750 420 980 600
crayon black
rectangleplein 700 760 100 140
crayon lightyellow
rectangleplein 590 670 80 80
rectangleplein 830 670 80 80
```

## 3. Les couleurs

Utilise des noms de couleurs X11 comme `red`, `skyblue`, `lightyellow` ou `light goldenrod yellow`. Les noms en plusieurs mots doivent être entre guillemets. Tu peux aussi utiliser des couleurs hexadécimales : `#f00` est rouge et `#FF0000` est le même rouge.

```crayon
-- version 1
-- translate fullcircle cercleplein
-- translate line ligne
-- translate pen crayon

crayon "light goldenrod yellow"
ligne 100 100 500 500
crayon #2a9d8f
cercleplein 800 600 120
```

## 4. Les variables et les calculs

Une **variable** garde une valeur pour que tu puisses l'utiliser plus tard. Ça rend les images plus faciles à modifier. Les noms de variables peuvent aussi être en français, comme `centre_x` ou `rayon` ; Crayon les affiche tels quels dans les erreurs.

```crayon
-- version 1
-- translate fullcircle cercleplein
-- translate pen crayon

centre_x = 800
centre_y = 600
rayon = 120
crayon orange
cercleplein centre_x centre_y rayon
```

Tu peux faire des calculs avec `+`, `-`, `*` et `/` :

```crayon
-- version 1
-- translate left gauche
-- translate line ligne
-- translate pen crayon
-- translate right droite

gauche = 300
droite = gauche + 500
crayon blue
ligne gauche 900 droite 900
```

## 5. Prendre des décisions

`si` exécute certaines lignes seulement quand quelque chose est vrai. `sinon` exécute d'autres lignes autrement. `fin` ferme le `si`.

```crayon
-- version 1
-- translate drawtext dessinertexte
-- translate else sinon
-- translate end fin
-- translate if si
-- translate pen crayon
-- translate then alors

score = 7
si score > 5 alors
  crayon green
  dessinertexte "Bravo !"
sinon
  crayon red
  dessinertexte "Essaie encore"
fin
```

## 6. Répéter des choses

Une `boucle` répète les lignes à l'intérieur jusqu'à ce que quelque chose l'arrête. `arrêter` quitte la boucle. `fin` ferme la boucle.

```crayon
-- version 1
-- translate break arrêter
-- translate end fin
-- translate fullcircle cercleplein
-- translate if si
-- translate loop boucle
-- translate pen crayon
-- translate then alors

crayon blue
x = 100
boucle
  cercleplein x 300 20
  x = x + 60
  si x > 1000 alors
    arrêter
  fin
fin
```

## 7. L'animation avec le retournement

Crayon peut montrer des images comme un folioscope. `animation` démarre le folioscope. Chaque fois que tu appelles `tourner`, Crayon montre le dessin actuel et attend l'image suivante. `arrêtanimation` arrête.

```crayon
-- version 1
-- translate break arrêter
-- translate clear effacer
-- translate end fin
-- translate flip tourner
-- translate flipoff arrêtanimation
-- translate flipon animation
-- translate fullcircle cercleplein
-- translate if si
-- translate loop boucle
-- translate pen crayon
-- translate then alors

animation 30
image = 0
boucle
  effacer skyblue
  crayon yellow
  cercleplein 200 + image * 8 300 80
  image = image + 1
  si image > 100 alors
    arrêter
  fin
  tourner
fin
arrêtanimation
```

Le nombre après `animation` est la fréquence d'images : 30 images par seconde.

## 8. Une scène complète : la maison, le soleil et la famille

Maintenant, mettons tout ensemble. Ce programme dessine une maison, un soleil et trois personnes. Le soleil traverse le ciel et les personnes font signe.

```crayon
-- version 1
-- translate clear effacer
-- translate else sinon
-- translate end fin
-- translate flip tourner
-- translate flipon animation
-- translate fullcircle cercleplein
-- translate fullpolygon polygoneplein
-- translate fullrectangle rectangleplein
-- translate if si
-- translate line ligne
-- translate loop boucle
-- translate pen crayon
-- translate then alors

animation 30
image = 0
soleilx = 250

boucle
  effacer skyblue

  -- soleil et rayons
  crayon yellow
  cercleplein soleilx 240 90
  ligne soleilx - 140 240 soleilx - 100 240
  ligne soleilx + 100 240 soleilx + 140 240
  ligne soleilx 100 soleilx 140
  ligne soleilx 340 soleilx 380
  ligne soleilx - 100 140 soleilx - 70 170
  ligne soleilx + 100 140 soleilx + 70 170
  ligne soleilx - 100 340 soleilx - 70 310
  ligne soleilx + 100 340 soleilx + 70 310

  -- sol
  crayon green
  rectangleplein 0 900 1600 300

  -- maison
  crayon brown
  rectangleplein 550 600 400 300
  crayon red
  polygoneplein 520 600 750 420 980 600
  crayon black
  rectangleplein 700 760 100 140
  crayon lightyellow
  rectangleplein 590 670 80 80
  rectangleplein 830 670 80 80

  -- personnes
  salut = image % 20

  crayon black
  cercleplein 1120 760 35
  ligne 1120 795 1120 910
  ligne 1120 910 1090 990
  ligne 1120 910 1150 990

  cercleplein 1320 740 35
  ligne 1320 775 1320 900
  ligne 1320 900 1290 980
  ligne 1320 900 1350 980

  cercleplein 1220 850 25
  ligne 1220 875 1220 960
  ligne 1220 960 1200 1010
  ligne 1220 960 1240 1010

  -- bras qui font signe
  si salut < 10 alors
    ligne 1120 830 1070 780
    ligne 1120 830 1170 830
    ligne 1320 810 1270 760
    ligne 1320 810 1370 810
    ligne 1220 900 1190 860
    ligne 1220 900 1250 870
  sinon
    ligne 1120 830 1070 830
    ligne 1120 830 1170 780
    ligne 1320 810 1270 810
    ligne 1320 810 1370 760
    ligne 1220 900 1190 870
    ligne 1220 900 1250 860
  fin

  image = image + 1
  soleilx = 250 + (image * 6) % 1100
  tourner
fin
```

Le soleil bouge parce que `soleilx` change à chaque image. Les bras changent parce que `salut` alterne entre deux poses. La `boucle` continue de dessiner de nouvelles images, et `tourner` les montre.

## 9. Le texte

`dessinertexte` écrit du texte au curseur et passe à la ligne suivante :

```crayon
-- version 1
-- translate drawtext dessinertexte
-- translate pen crayon

crayon black
dessinertexte "Bonjour !"
dessinertexte "Crayon peut aussi écrire."
```

Les styles de texte sont des mots comme `gras`, `italique`, `souligné`, `mince`, `trèsgras`, `condensé` et `étendu`.

```crayon
-- version 1
-- translate bold gras
-- translate drawtext dessinertexte
-- translate italic italique

dessinertexte "Grande nouvelle" gras
dessinertexte "Une note discrète" italique
```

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

**Amuse-toi à dessiner !**
