# Il manuale di Crayon

**Crayon** è un programma di disegno per chi vuole creare immagini *e* farle muovere. Disegni scrivendo un **programma**: una lista di istruzioni che Crayon segue dall'alto verso il basso.

Questo manuale inizia dalle basi e termina con una piccola scena animata: una casa, il sole e una famiglia che ti saluta.

Premi **ESC** per girare la pagina e vedere il tuo disegno. Premi di nuovo **ESC** per tornare all'editor.

---

## 1. Un programma è una lista di istruzioni

Un programma è come una ricetta. Ogni riga dice a Crayon di fare una cosa. L'ordine conta: se disegni il sole dopo il cielo, il sole appare sopra.

Prova questo nell'editor, poi premi ESC:

```crayon
-- locale it
pulisci skyblue
penna yellow
cerchio_pieno 800 300 100
```

`pulisci` riempie la pagina. `penna` sceglie un colore. `cerchio_pieno` disegna un cerchio pieno.

## 2. Le forme

Crayon ha comandi di disegno semplici. Molti usano coordinate in pixel. La tela è **larga 1600 pixel** e **alta 1200 pixel**. L'angolo in alto a sinistra è `0 0`; x cresce verso destra, y cresce verso il basso.

| Comando | Cosa disegna |
|---|---|
| `linea x1 y1 x2 y2` | Una linea retta |
| `cerchio cx cy r` | Il contorno di un cerchio |
| `cerchio_pieno cx cy r` | Un cerchio pieno |
| `rettangolo x y w h` | Il contorno di un rettangolo |
| `rettangolo_pieno x y w h` | Un rettangolo pieno |
| `poligono x1 y1 x2 y2 ...` | Un contorno chiuso |
| `poligono_pieno x1 y1 x2 y2 ...` | Una forma piena |
| `punto x y` | Un punto solido |
| `macchia x y` | Un punto tenue |

Ecco una casa semplice:

```crayon
-- locale it
penna brown
rettangolo_pieno 550 600 400 300
penna red
poligono_pieno 520 600 750 420 980 600
penna black
rettangolo_pieno 700 760 100 140
penna lightyellow
rettangolo_pieno 590 670 80 80
rettangolo_pieno 830 670 80 80
```

## 3. I colori

Usa nomi di colore X11 come `red`, `skyblue`, `lightyellow` o `light goldenrod yellow`. I nomi composti da più parole vanno tra virgolette. Puoi usare anche i colori esadecimali: `#f00` è rosso e `#FF0000` è lo stesso rosso.

```crayon
-- locale it
penna "light goldenrod yellow"
linea 100 100 500 500
penna #2a9d8f
cerchio_pieno 800 600 120
```

## 4. Variabili e matematica

Una **variabile** memorizza un valore così puoi usarlo più tardi. Questo rende i disegni più facili da modificare. Anche i nomi delle variabili possono essere in italiano, come `centro_x` o `raggio`; Crayon li mostra così come sono negli errori.

```crayon
-- locale it
centro_x = 800
centro_y = 600
raggio = 120
penna orange
cerchio_pieno centro_x centro_y raggio
```

Puoi fare i calcoli con `+`, `-`, `*` e `/`:

```crayon
-- locale it
left = 300
right = left + 500
penna blue
linea left 900 right 900
```

## 5. Prendere decisioni

`se` esegue alcune righe solo quando qualcosa è vero. `altrimenti` esegue righe diverse in caso contrario. `fine` chiude il blocco `se`.

```crayon
-- locale it
score = 7
se score > 5 allora
  penna green
  disegna_testo "Ben fatto!"
altrimenti
  penna red
  disegna_testo "Riprova"
fine
```

## 6. Ripetere le cose

Un `ciclo` ripete le righe al suo interno finché qualcosa non lo ferma. `interrompi` esce dal ciclo. `fine` chiude il ciclo.

```crayon
-- locale it
penna blue
x = 100
ciclo
  cerchio_pieno x 300 20
  x = x + 60
  se x > 1000 allora
    interrompi
  fine
fine
```

## 7. L'animazione con gira

Crayon può mostrare i fotogrammi come un flipbook. `animazione` avvia il flipbook. Ogni volta che chiami `gira`, Crayon mostra il disegno corrente e aspetta il fotogramma successivo. `ferma_animazione` ferma tutto.

```crayon
-- locale it
animazione 30
frame = 0
ciclo
  pulisci skyblue
  penna yellow
  cerchio_pieno 200 + frame * 8 300 80
  frame = frame + 1
  se frame > 100 allora
    interrompi
  fine
  gira
fine
ferma_animazione
```

Il numero dopo `animazione` è la frequenza dei fotogrammi: 30 fotogrammi al secondo.

## 8. Una scena intera: casa, sole e famiglia

Ora mettiamo tutto insieme. Questo programma disegna una casa, un sole e tre persone. Il sole attraversa il cielo e le persone salutano.

```crayon
-- locale it
animazione 30
frame = 0
sunx = 250

ciclo
  pulisci skyblue

  -- sole e raggi
  penna yellow
  cerchio_pieno sunx 240 90
  linea sunx - 140 240 sunx - 100 240
  linea sunx + 100 240 sunx + 140 240
  linea sunx 100 sunx 140
  linea sunx 340 sunx 380
  linea sunx - 100 140 sunx - 70 170
  linea sunx + 100 140 sunx + 70 170
  linea sunx - 100 340 sunx - 70 310
  linea sunx + 100 340 sunx + 70 310

  -- terreno
  penna green
  rettangolo_pieno 0 900 1600 300

  -- casa
  penna brown
  rettangolo_pieno 550 600 400 300
  penna red
  poligono_pieno 520 600 750 420 980 600
  penna black
  rettangolo_pieno 700 760 100 140
  penna lightyellow
  rettangolo_pieno 590 670 80 80
  rettangolo_pieno 830 670 80 80

  -- persone
  wave = frame % 20

  penna black
  cerchio_pieno 1120 760 35
  linea 1120 795 1120 910
  linea 1120 910 1090 990
  linea 1120 910 1150 990

  cerchio_pieno 1320 740 35
  linea 1320 775 1320 900
  linea 1320 900 1290 980
  linea 1320 900 1350 980

  cerchio_pieno 1220 850 25
  linea 1220 875 1220 960
  linea 1220 960 1200 1010
  linea 1220 960 1240 1010

  -- braccia che salutano
  se wave < 10 allora
    linea 1120 830 1070 780
    linea 1120 830 1170 830
    linea 1320 810 1270 760
    linea 1320 810 1370 810
    linea 1220 900 1190 860
    linea 1220 900 1250 870
  altrimenti
    linea 1120 830 1070 830
    linea 1120 830 1170 780
    linea 1320 810 1270 810
    linea 1320 810 1370 760
    linea 1220 900 1190 870
    linea 1220 900 1250 860
  fine

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  gira
fine
```

Il sole si muove perché `sunx` cambia a ogni fotogramma. Le braccia cambiano perché `wave` alterna due pose. Il `ciclo` continua a disegnare nuovi fotogrammi e `gira` li mostra.

## 9. Il testo

`disegna_testo` scrive il testo nella posizione del cursore e passa alla riga successiva:

```crayon
-- locale it
penna black
disegna_testo "Ciao!"
disegna_testo "Anche Crayon sa scrivere."
```

Gli stili di testo sono parole come `grassetto`, `corsivo`, `sottolineato`, `sottile`, `regolare`, `extra_grassetto`, `nerissimo`, `condensato` ed `espanso`.

```crayon
-- locale it
disegna_testo "Grandi notizie" grassetto
disegna_testo "Una nota silenziosa" corsivo
```

## 10. Quando qualcosa va storto

Crayon ti dice il file e la riga quando un programma contiene un errore, e torna all'editor con la riga evidenziata.

Errori comuni:

| Errore | Cosa fare |
|---|---|
| `penna blurple` | Usa un vero nome di colore X11 o un colore esadecimale |
| `linea 10 20` | `linea` richiede quattro numeri |
| `cerchio` | `cerchio` richiede tre numeri |
| Un `fine` mancante | Chiudi ogni `ciclo` e ogni `se` |

Il comando `aiuto` mostra l'elenco dei comandi. Nell'editor, `aiuto("cerchio")` mostra i dettagli di un comando.

## 11. Dove andare adesso

Prova a cambiare i colori, la dimensione della casa o la velocità del sole. Aggiungi altre persone, stelle o nuvole. Quando ti senti sicuro, puoi anche scrivere script `.lua`, che hanno a disposizione tutto il linguaggio Lua.

**Divertiti a disegnare!**
