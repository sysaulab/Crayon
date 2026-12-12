# O Manual do Crayon

**Crayon** é um programa de desenho para quem quer criar imagens *e* colocá-las em movimento. Você desenha escrevendo um **programa**: uma lista de instruções que o Crayon segue de cima para baixo.

Este manual começa com o básico e termina com uma pequena cena animada: uma casa, o sol e uma família acenando para você.

Pressione **ESC** para virar a página e ver seu desenho. Pressione **ESC** de novo para voltar ao editor.

---

## 1. Um programa é uma lista de instruções

Um programa é como uma receita. Cada linha diz ao Crayon para fazer uma coisa. A ordem importa: se você desenhar o sol depois do céu, o sol aparece por cima.

Tente isto no editor e pressione ESC:

```crayon
-- locale pt
limpar skyblue
caneta yellow
círculo_preenchido 800 300 100
```

`limpar` preenche a página. `caneta` escolhe uma cor. `círculo_preenchido` desenha um círculo preenchido.

## 2. Formas

O Crayon tem comandos de desenho simples. A maioria usa coordenadas em pixels. A área de desenho tem **1600 pixels de largura** e **1200 pixels de altura**. O canto superior esquerdo é `0 0`; x cresce para a direita e y cresce para baixo.

| Comando | O que ele desenha |
|---|---|
| `linha x1 y1 x2 y2` | Uma linha reta |
| `círculo cx cy r` | O contorno de um círculo |
| `círculo_preenchido cx cy r` | Um círculo preenchido |
| `retângulo x y w h` | O contorno de um retângulo |
| `retângulo_preenchido x y w h` | Um retângulo preenchido |
| `polígono x1 y1 x2 y2 ...` | Um contorno fechado |
| `polígono_preenchido x1 y1 x2 y2 ...` | Uma forma preenchida |
| `ponto x y` | Um ponto sólido |
| `mancha x y` | Um ponto claro |

Aqui está uma casa simples:

```crayon
-- locale pt
caneta brown
retângulo_preenchido 550 600 400 300
caneta red
polígono_preenchido 520 600 750 420 980 600
caneta black
retângulo_preenchido 700 760 100 140
caneta lightyellow
retângulo_preenchido 590 670 80 80
retângulo_preenchido 830 670 80 80
```

## 3. Cores

Use nomes de cores X11 como `red`, `skyblue`, `lightyellow` ou `light goldenrod yellow`. Nomes com várias palavras precisam de aspas. Você também pode usar cores hexadecimais: `#f00` é vermelho e `#FF0000` é o mesmo vermelho.

```crayon
-- locale pt
caneta "light goldenrod yellow"
linha 100 100 500 500
caneta #2a9d8f
círculo_preenchido 800 600 120
```

## 4. Variáveis e matemática

Uma **variável** guarda um valor para você usar depois. Isso facilita mudar as imagens.

```crayon
-- locale pt
cx = 800
cy = 600
r = 120
caneta orange
círculo_preenchido cx cy r
```

Você pode fazer cálculos com `+`, `-`, `*` e `/`:

```crayon
-- locale pt
esquerda = 300
direita = esquerda + 500
caneta blue
linha esquerda 900 direita 900
```

## 5. Tomando decisões

`se` executa algumas linhas apenas quando algo é verdadeiro. `senão` executa linhas diferentes caso contrário. `fim` fecha o `se`.

```crayon
-- locale pt
pontos = 7
se pontos > 5 então
  caneta green
  desenhar_texto "Muito bem!"
senão
  caneta red
  desenhar_texto "Tente de novo"
fim
```

## 6. Repetindo coisas

Um `ciclo` repete as linhas dentro dele até algo pará-lo. `parar` sai do ciclo. `fim` fecha o ciclo.

```crayon
-- locale pt
caneta blue
x = 100
ciclo
  círculo_preenchido x 300 20
  x = x + 60
  se x > 1000 então
    parar
  fim
fim
```

## 7. Animação com girar

O Crayon pode mostrar quadros como um flipbook. `animação` inicia o flipbook. Cada vez que você chama `girar`, o Crayon mostra o desenho atual e espera o próximo quadro. `parar_animação` para.

```crayon
-- locale pt
animação 30
quadro = 0
ciclo
  limpar skyblue
  caneta yellow
  círculo_preenchido 200 + quadro * 8 300 80
  quadro = quadro + 1
  se quadro > 100 então
    parar
  fim
  girar
fim
parar_animação
```

O número depois de `animação` é a taxa de quadros: 30 quadros por segundo.

## 8. Uma cena completa: casa, sol e família

Agora vamos juntar tudo. Este programa desenha uma casa, um sol e três pessoas. O sol atravessa o céu e as pessoas acenam.

```crayon
-- locale pt
animação 30
quadro = 0
solx = 250

ciclo
  limpar skyblue

  -- sol e raios
  caneta yellow
  círculo_preenchido solx 240 90
  linha solx - 140 240 solx - 100 240
  linha solx + 100 240 solx + 140 240
  linha solx 100 solx 140
  linha solx 340 solx 380
  linha solx - 100 140 solx - 70 170
  linha solx + 100 140 solx + 70 170
  linha solx - 100 340 solx - 70 310
  linha solx + 100 340 solx + 70 310

  -- chão
  caneta green
  retângulo_preenchido 0 900 1600 300

  -- casa
  caneta brown
  retângulo_preenchido 550 600 400 300
  caneta red
  polígono_preenchido 520 600 750 420 980 600
  caneta black
  retângulo_preenchido 700 760 100 140
  caneta lightyellow
  retângulo_preenchido 590 670 80 80
  retângulo_preenchido 830 670 80 80

  -- pessoas
  aceno = quadro % 20

  caneta black
  círculo_preenchido 1120 760 35
  linha 1120 795 1120 910
  linha 1120 910 1090 990
  linha 1120 910 1150 990

  círculo_preenchido 1320 740 35
  linha 1320 775 1320 900
  linha 1320 900 1290 980
  linha 1320 900 1350 980

  círculo_preenchido 1220 850 25
  linha 1220 875 1220 960
  linha 1220 960 1200 1010
  linha 1220 960 1240 1010

  -- braços acenando
  se aceno < 10 então
    linha 1120 830 1070 780
    linha 1120 830 1170 830
    linha 1320 810 1270 760
    linha 1320 810 1370 810
    linha 1220 900 1190 860
    linha 1220 900 1250 870
  senão
    linha 1120 830 1070 830
    linha 1120 830 1170 780
    linha 1320 810 1270 810
    linha 1320 810 1370 760
    linha 1220 900 1190 870
    linha 1220 900 1250 860
  fim

  quadro = quadro + 1
  solx = 250 + (quadro * 6) % 1100
  girar
fim
```

O sol se move porque `solx` muda a cada quadro. Os braços mudam porque `aceno` alterna entre duas poses. O `ciclo` continua desenhando novos quadros, e `girar` os mostra.

## 9. Texto

`desenhar_texto` escreve texto no cursor e passa para a linha seguinte:

```crayon
-- locale pt
caneta black
desenhar_texto "Olá!"
desenhar_texto "O Crayon também sabe escrever."
```

Os estilos de texto são palavras como `negrito`, `itálico`, `sublinhado`, `fino`, `pesado`, `condensado` e `expandido`.

```crayon
-- locale pt
desenhar_texto "Grande notícia" negrito
desenhar_texto "Uma nota discreta" itálico
```

## 10. Quando algo dá errado

O Crayon informa o arquivo e a linha quando um programa tem um erro, e volta ao editor com a linha destacada.

Erros comuns:

| Erro | O que fazer |
|---|---|
| `caneta blurple` | Use um nome de cor X11 de verdade ou uma cor hexadecimal |
| `linha 10 20` | `linha` precisa de quatro números |
| `círculo` | `círculo` precisa de três números |
| Um `fim` faltando | Feche cada `ciclo` e cada `se` |

O comando `ajuda` mostra a lista de comandos. Dentro do editor, `ajuda("círculo")` mostra detalhes de um comando.

## 11. Para onde ir agora

Tente mudar as cores, o tamanho da casa ou a velocidade do sol. Adicione mais pessoas, estrelas ou nuvens. Quando estiver à vontade, você também pode escrever scripts `.lua`, que têm toda a linguagem Lua disponível.

**Divirta-se desenhando!**
