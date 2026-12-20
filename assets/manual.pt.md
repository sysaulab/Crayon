# O Manual do Crayon

**Crayon** é um programa de desenho para quem quer criar imagens *e* colocá-las em movimento. Você desenha escrevendo um **programa**: uma lista de instruções que o Crayon segue de cima para baixo.

Este manual começa com o básico e termina com uma pequena cena animada: uma casa, o sol e uma família acenando para você.

Pressione **ESC** para virar a página e ver seu desenho. Pressione **ESC** de novo para voltar ao editor.

---

## 1. Um programa é uma lista de instruções

Um programa é como uma receita. Cada linha diz ao Crayon para fazer uma coisa. A ordem importa: se você desenhar o sol depois do céu, o sol aparece por cima.

Tente isto no editor e pressione ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`limpar` preenche a página. `caneta` escolhe uma cor. `círculopreenchido` desenha um círculo preenchido.

## 2. Formas

O Crayon tem comandos de desenho simples. A maioria usa coordenadas em pixels. A área de desenho tem **1600 pixels de largura** e **1200 pixels de altura**. O canto superior esquerdo é `0 0`; x cresce para a direita e y cresce para baixo.

| Comando | O que ele desenha |
|---|---|
| `linha x1 y1 x2 y2` | Uma linha reta |
| `círculo cx cy r` | O contorno de um círculo |
| `círculopreenchido cx cy r` | Um círculo preenchido |
| `elipse cx cy rx ry` | O contorno de uma elipse (requer um projeto com a versão 2 da API) |
| `elipsepreenchida cx cy rx ry` | Uma elipse preenchida (requer um projeto com a versão 2 da API) |
| `retângulo x y w h` | O contorno de um retângulo |
| `retângulopreenchido x y w h` | Um retângulo preenchido |
| `polígono x1 y1 x2 y2 ...` | Um contorno fechado |
| `polígonopreenchido x1 y1 x2 y2 ...` | Uma forma preenchida |
| `ponto x y` | Um ponto sólido |
| `mancha x y` | Um ponto claro |

Aqui está uma casa simples:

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

## 3. Cores

Use nomes de cores X11 como `red`, `skyblue`, `lightyellow` ou `light goldenrod yellow`. Nomes com várias palavras precisam de aspas. Você também pode usar cores hexadecimais: `#f00` é vermelho e `#FF0000` é o mesmo vermelho.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variáveis e matemática

Uma **variável** guarda um valor para você usar depois. Isso facilita mudar as imagens.

```crayon

cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

Você pode fazer cálculos com `+`, `-`, `*` e `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Tomando decisões

`se` executa algumas linhas apenas quando algo é verdadeiro. `senão` executa linhas diferentes caso contrário. `fim` fecha o `se`.

```crayon

pontos = 7
if pontos > 5 then
  pen green
  drawtext "Muito bem!"
else
  pen red
  drawtext "Tente de novo"
end
```

## 6. Repetindo coisas

Um `ciclo` repete as linhas dentro dele até algo pará-lo. `parar` sai do ciclo. `fim` fecha o ciclo.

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

## 7. Animação com girar

O Crayon pode mostrar quadros como um flipbook. `animação` inicia o flipbook. Cada vez que você chama `girar`, o Crayon mostra o desenho atual e espera o próximo quadro. `pararanimação` para.

```crayon

flipon 30
quadro = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + quadro * 8 300 80
  quadro = quadro + 1
  if quadro > 100 then
    break
  end
  flip
end
flipoff
```

O número depois de `animação` é a taxa de quadros: 30 quadros por segundo.

## 8. Uma cena completa: casa, sol e família

Agora vamos juntar tudo. Este programa desenha uma casa, um sol e três pessoas. O sol atravessa o céu e as pessoas acenam.

```crayon

flipon 30
quadro = 0
solx = 250

loop
  clear skyblue

  -- sol e raios
  pen yellow
  fullcircle solx 240 90
  line solx - 140 240 solx - 100 240
  line solx + 100 240 solx + 140 240
  line solx 100 solx 140
  line solx 340 solx 380
  line solx - 100 140 solx - 70 170
  line solx + 100 140 solx + 70 170
  line solx - 100 340 solx - 70 310
  line solx + 100 340 solx + 70 310

  -- chão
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

  -- pessoas
  aceno = quadro % 20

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

  -- braços acenando
  if aceno < 10 then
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

  quadro = quadro + 1
  solx = 250 + (quadro * 6) % 1100
  flip
end
```

O sol se move porque `solx` muda a cada quadro. Os braços mudam porque `aceno` alterna entre duas poses. O `ciclo` continua desenhando novos quadros, e `girar` os mostra.

## 9. Texto

`desenhartexto` escreve texto no cursor e passa para a linha seguinte:

```crayon

pen black
drawtext "Olá!"
drawtext "O Crayon também sabe escrever."
```

Os estilos de texto são palavras como `negrito`, `itálico`, `sublinhado`, `fino`, `pesado`, `condensado` e `expandido`.

```crayon

drawtext "Grande notícia" bold
drawtext "Uma nota discreta" italic
```

Os projetos também podem mostrar imagens. `drawimage "assets/picture.png" 100 100 320 240` carimba uma imagem local no desenho, na ordem dos traços de lápis de cera. A imagem fica no papel como o desenho, e um arquivo ausente ou danificado mostra um quadro preto com um X vermelho em vez de parar o programa. As imagens funcionam em projetos com a versão 2 da API; os scripts soltos continuam na versão 1.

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

A maioria dos scripts são **scripts soltos**: um único arquivo `.crayon` ou `.lua` que roda sozinho. Scripts soltos sempre usam a versão 1 da API e nomes de comandos e palavras-chave em inglês. Um **projeto** é um arquivo `.crapp` que reúne scripts, imagens e um manifesto. O campo `api_version` do manifesto escolhe a versão da API do projeto, 1 ou 2, e pode dar nomes traduzidos a comandos e palavras-chave por meio de `[localization.language]`. A aba **Detalhes** mostra a versão da API e o idioma; projetos novos criados enquanto o aplicativo está em outro idioma incluem o vocabulário traduzido correspondente.


**Divirta-se desenhando!**
