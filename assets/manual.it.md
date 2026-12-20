# Il manuale di Crayon

**Crayon** è un programma di disegno per chi vuole creare immagini *e* farle muovere. Disegni scrivendo un **programma**: una lista di istruzioni che Crayon segue dall'alto verso il basso.

Questo manuale inizia dalle basi e termina con una piccola scena animata: una casa, il sole e una famiglia che ti saluta.

Premi **ESC** per girare la pagina e vedere il tuo disegno. Premi di nuovo **ESC** per tornare all'editor.

---

## 1. Un programma è una lista di istruzioni

Un programma è come una ricetta. Ogni riga dice a Crayon di fare una cosa. L'ordine conta: se disegni il sole dopo il cielo, il sole appare sopra.

Prova questo nell'editor, poi premi ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`pulisci` riempie la pagina. `penna` sceglie un colore. `cerchiopieno` disegna un cerchio pieno.

## 2. Le forme

Crayon ha comandi di disegno semplici. Molti usano coordinate in pixel. La tela è **larga 1600 pixel** e **alta 1200 pixel**. L'angolo in alto a sinistra è `0 0`; x cresce verso destra, y cresce verso il basso.

| Comando | Cosa disegna |
|---|---|
| `linea x1 y1 x2 y2` | Una linea retta |
| `cerchio cx cy r` | Il contorno di un cerchio |
| `cerchiopieno cx cy r` | Un cerchio pieno |
| `ellisse cx cy rx ry` | Il contorno di un'ellisse (richiede un progetto con la versione 2 dell'API) |
| `ellissepiena cx cy rx ry` | Un'ellisse piena (richiede un progetto con la versione 2 dell'API) |
| `rettangolo x y w h` | Il contorno di un rettangolo |
| `rettangolopieno x y w h` | Un rettangolo pieno |
| `poligono x1 y1 x2 y2 ...` | Un contorno chiuso |
| `poligonopieno x1 y1 x2 y2 ...` | Una forma piena |
| `punto x y` | Un punto solido |
| `macchia x y` | Un punto tenue |

Ecco una casa semplice:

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

## 3. I colori

Usa nomi di colore X11 come `red`, `skyblue`, `lightyellow` o `light goldenrod yellow`. I nomi composti da più parole vanno tra virgolette. Puoi usare anche i colori esadecimali: `#f00` è rosso e `#FF0000` è lo stesso rosso.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variabili e matematica

Una **variabile** memorizza un valore così puoi usarlo più tardi. Questo rende i disegni più facili da modificare. Anche i nomi delle variabili possono essere in italiano, come `centro_x` o `raggio`; Crayon li mostra così come sono negli errori.

```crayon

centro_x = 800
centro_y = 600
raggio = 120
pen orange
fullcircle centro_x centro_y raggio
```

Puoi fare i calcoli con `+`, `-`, `*` e `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Prendere decisioni

`se` esegue alcune righe solo quando qualcosa è vero. `altrimenti` esegue righe diverse in caso contrario. `fine` chiude il blocco `se`.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "Ben fatto!"
else
  pen red
  drawtext "Riprova"
end
```

## 6. Ripetere le cose

Un `ciclo` ripete le righe al suo interno finché qualcosa non lo ferma. `interrompi` esce dal ciclo. `fine` chiude il ciclo.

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

## 7. L'animazione con gira

Crayon può mostrare i fotogrammi come un flipbook. `animazione` avvia il flipbook. Ogni volta che chiami `gira`, Crayon mostra il disegno corrente e aspetta il fotogramma successivo. `fermaanimazione` ferma tutto.

```crayon

flipon 30
frame = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + frame * 8 300 80
  frame = frame + 1
  if frame > 100 then
    break
  end
  flip
end
flipoff
```

Il numero dopo `animazione` è la frequenza dei fotogrammi: 30 fotogrammi al secondo.

## 8. Una scena intera: casa, sole e famiglia

Ora mettiamo tutto insieme. Questo programma disegna una casa, un sole e tre persone. Il sole attraversa il cielo e le persone salutano.

```crayon

flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- sole e raggi
  pen yellow
  fullcircle sunx 240 90
  line sunx - 140 240 sunx - 100 240
  line sunx + 100 240 sunx + 140 240
  line sunx 100 sunx 140
  line sunx 340 sunx 380
  line sunx - 100 140 sunx - 70 170
  line sunx + 100 140 sunx + 70 170
  line sunx - 100 340 sunx - 70 310
  line sunx + 100 340 sunx + 70 310

  -- terreno
  pen green
  fullrectangle 0 900 1600 300

  -- casa
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- persone
  wave = frame % 20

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

  -- braccia che salutano
  if wave < 10 then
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

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  flip
end
```

Il sole si muove perché `sunx` cambia a ogni fotogramma. Le braccia cambiano perché `wave` alterna due pose. Il `ciclo` continua a disegnare nuovi fotogrammi e `gira` li mostra.

## 9. Il testo

`disegnatesto` scrive il testo nella posizione del cursore e passa alla riga successiva:

```crayon

pen black
drawtext "Ciao!"
drawtext "Anche Crayon sa scrivere."
```

Gli stili di testo sono parole come `grassetto`, `corsivo`, `sottolineato`, `sottile`, `regolare`, `extragrassetto`, `nerissimo`, `condensato` ed `espanso`.

```crayon

drawtext "Grandi notizie" bold
drawtext "Una nota silenziosa" italic
```

I progetti possono anche mostrare immagini. `drawimage "assets/picture.png" 100 100 320 240` imprime un'immagine locale nel disegno, nell'ordine dei tratti di pastello. L'immagine sta sulla carta come il disegno, e un file mancante o danneggiato mostra un riquadro nero con una X rossa invece di fermare il programma. Le immagini funzionano nei progetti con la versione 2 dell'API; gli script isolati restano alla versione 1.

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

La maggior parte degli script sono **script isolati**: un singolo file `.crayon` o `.lua` che viene eseguito da solo. Gli script isolati usano sempre la versione 1 dell'API e nomi di comandi e parole chiave in inglese. Un **progetto** è un file `.crapp` che raccoglie script, immagini e un manifest. Il campo `api_version` del manifest sceglie la versione dell'API del progetto, 1 o 2, e può dare nomi tradotti a comandi e parole chiave tramite `[localization.language]`. La scheda **Dettagli** mostra la versione dell'API e la lingua; i nuovi progetti creati mentre l'app è in un'altra lingua includono il vocabolario tradotto corrispondente.


**Divertiti a disegnare!**
