# Referência da API do Crayon

Globais Lua disponíveis para scripts executados pelo Crayon. Os scripts podem ser arquivos `.lua` ou `.crayon` (veja `CRAYONLANG.md`). No macOS, esta referência também está disponível em **Ajuda > Referência da API Lua**.

## O editor e a virada de página

Cada documento fica em sua própria janela, e cada janela é uma folha de papel. A frente é o desenho; o verso é um editor para o script daquela janela. ESC gira a página em torno do centro vertical com um pouco de perspectiva. Sair do editor pressionando ESC executa o buffer em uma página nova, para você ver o resultado na frente.

- Um script passado na linha de comando é executado imediatamente e começa com o lado do desenho para cima. O editor contém seu código-fonte.
- Sem script, o Crayon abre uma janela no verso do editor com um pequeno programa inicial.
- Novo Crayon, Novo Lua, Abrir… e documentos abertos pelo Finder/`open` abrem cada um uma nova janela; abrir um arquivo que já está aberto foca a janela dele.
- Apenas a janela em foco executa Lua, anima, reproduz áudio e pisca o cursor. Janelas sem foco congelam no último quadro e seu áudio para; elas retomam quando recebem foco. Os menus criados por scripts seguem a janela em foco. A opção **Continuar em execução sem foco** das Configurações, em vez disso, deixa cada janela rodar enquanto o Crayon é o aplicativo ativo (entrada e menus continuam ligados ao foco).
- **Crayon > Configurações…** (Cmd+,) abre um painel nativo com salvamento automático: textura do papel, gamepad, saída de áudio, tamanho do texto do editor, comportamento das janelas em segundo plano e volumes principais de música e efeitos sonoros. As alterações se aplicam imediatamente a todas as janelas abertas e persistem em `~/Library/Application Support/Crayon/preferences.toml`. O papel padrão é chamado **Papel** nas Configurações, mas é armazenado como `subtle`; `--paper` substitui a escolha salva para uma execução.
- Cada janela tem seu próprio editor (números de linha, cores de sintaxe, seleção, desfazer/refazer, cursor) e suas próprias configurações. O editor trabalha em um arquivo por vez; não há abas.
- Salvar/Salvar como têm como alvo a janela em foco. Fechar janela oferece salvar as edições daquela janela e então a fecha. No macOS, o aplicativo continua em execução sem janelas (Dock/Novo/Abrir reabre uma); outras plataformas saem com a última janela. Sair pede confirmação para cada janela modificada e cancela ao escolher Cancelar.
- Quando uma execução falha, aquela janela volta ao seu editor e a linha de código culpada é tingida; a explicação aparece em um painel de tamanho total logo abaixo dessa linha. Erros sem linha de origem aparecem em um painel na parte inferior. Erros de compilação mantêm você no editor em vez de virar para um desenho em branco.
- ESC é reservado para a virada e não é entregue ao `key("escape")` dos scripts.

`print` e a saída válida de `help` não são mostradas no editor; elas são impressas no terminal apenas para execuções pela linha de comando. Erros com uma linha de origem aparecem abaixo dessa linha, e todos os outros erros aparecem em um painel na parte inferior. `help` escreve a referência plana `.crayon`; tópicos exclusivos de Lua, como `menu`, `music`, `text.*` e `window`, são reportados como erros.

O menu **Inserir** do editor oferece um seletor de cor e uma paleta X11 pesquisável (ambos somente no macOS), além de construções da linguagem e trechos da API de desenho/texto. Os trechos seguem a linguagem e o idioma do script do documento, substituem a seleção e são desfeitos em uma única etapa.

## Manual

No macOS, **Ajuda > Manual do Crayon** abre um guia Markdown rolável em sua própria janela. Ele apresenta a programação, explica a linguagem `.crayon` com tabelas e exemplos, e constrói uma cena animada com uma casa e uma família. A janela do manual pode ser fechada com Cmd+W; as janelas de documento permanecem abertas.

## Localização

Scripts `.crayon` escolhem um idioma com um comentário de cabeçalho na primeira linha não vazia:

```crayon
-- version 2
```

O idioma escolhido é estrito: apenas as palavras-chave e os nomes de comandos planos daquele idioma são aceitos. Nomes canônicos em inglês (`pen`, `line`, `if`, `end`, ...) produzem um erro de compilação que nomeia a palavra localizada. Arquivos sem diretiva se comportam exatamente como antes (inglês). Scripts `.lua` continuam somente em inglês: não há globais Lua localizados, e a ajuda e os erros de Lua permanecem em inglês.

Os idiomas embutidos são `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da` e `fi`. Scripts localizados ainda emitem Lua canônica, então as tabelas da API e o comportamento do Lua não mudam. Nomes de teclas, botões/eixos de gamepad, botões do mouse e estilos de texto são aceitos no idioma do script (`tecla espaço`, `desenhartexto "..." negrito`); cores e nomes de notas permanecem em inglês canônico. A ajuda plana `.crayon` e os erros da API seguem o idioma do documento.

Nomes de variáveis `.crayon` podem usar caracteres não ASCII (por exemplo, cirílico `счёт`). O transpilador os substitui por nomes internos estáveis `_cz_…` e restaura a grafia original nas mensagens de erro; nomes ASCII e scripts `.lua` não mudam.

O idioma da interface do aplicativo segue o idioma do sistema macOS e pode ser selecionado em Configurações (**Idioma**) ou substituído para uma execução com `--locale fr`. Novos documentos Crayon usam o idioma do aplicativo para sua diretiva e seu programa inicial. Os arquivos de idioma são embutidos e podem ser estendidos ou substituídos em `~/Library/Application Support/Crayon/locales/*.toml`; veja [LOCALIZATION.md](LOCALIZATION.md).

## Erros

Erros de API são reportados com a linha do script, a função, o argumento e o que era esperado:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Opções são estritas: booleanos exigem `true` ou `false`, números exigem um número, e nomes ou valores de opção desconhecidos são reportados em vez de ignorados silenciosamente.

## Desenho

Coordenadas e raios de desenho devem ser finitos e dentro de ±1e9. Segmentos e formas preenchidas são recortados na área de desenho, então valores muito grandes não podem bloquear o aplicativo; eles simplesmente desenham sua parte visível.

- `line(x1, y1, x2, y2[, color])` — linha reta com a caneta atual.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — arco. 0° fica à direita, 90° para baixo.
- `circle(cx, cy, r[, color])` — contorno de círculo.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — contorno de elipse, com raio horizontal `rx` e raio vertical `ry`. `oval` é um alias em inglês (API versão 2).
- `rectangle(x, y, w, h[, color])` — contorno de retângulo.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — contorno de polígono fechado passando pelos pontos; pontos consecutivos são unidos e o último se liga de volta ao primeiro. Exige pelo menos 3 pares `(x, y)` e um número par de argumentos.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — polígono preenchido usando a regra par-ímpar. Preenche faixas sólidas (como `fullrectangle`) em vez do pincel de giz de cera claro, então formas grandes permanecem opacas e baratas. Precisa de pelo menos 3 pares `(x, y)`. `color` é opcional e aceita qualquer nome de cor ou valor hexadecimal; o padrão é a cor da caneta ativa.
- `fullrectangle(x, y, w, h[, color])` — retângulo sólido.
- `fullcircle(cx, cy, r[, color])` — círculo preenchido. `color` é opcional e aceita qualquer nome de cor ou valor hexadecimal.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — elipse preenchida, com raio horizontal `rx` e raio vertical `ry`. `fulloval` é um alias em inglês (API versão 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — setor preenchido. `color` é opcional e aceita qualquer nome de cor ou valor hexadecimal.
- `dot(x, y, color?)` — um ponto sólido na opacidade padrão do giz de cera (85%), usando a largura atual da caneta. `color` é opcional.
- `plot(x, y, color?)` — alias de `dot` (mantido por compatibilidade).
- `blot(x, y[, color])` — um carimbo de pincel claro com a caneta atual. Repita-o para construir seus próprios traços texturizados; `line`, `circle` e `arc` são feitos de sequências desses carimbos. (Este era o comportamento antigo de `plot`.)
- `floodfill(x, y[, color])` — preenche a região contígua.
- `clear([color])` — limpa a página atual, opcionalmente preenchendo-a com uma cor.

## Caneta

- `pen(color)` ou `pen(color, radius)` — define a cor (e a largura opcional 1..24).
- `thickness(n)` — define o raio do pincel.
- Cores: onde quer que uma cor seja aceita — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — use qualquer nome de cor X11, por exemplo `red`, `skyblue`, `light goldenrod yellow`, `gray42`, ou notação hexadecimal `#f00` / `#FF0000` (3 ou 6 dígitos, sem diferenciar maiúsculas de minúsculas). A busca não diferencia maiúsculas de minúsculas e ignora espaços, hifens e sublinhados. A tabela completa fica em `assets/x11-colors.txt` (a única fonte de verdade); defina `CRAYON_COLORS=/path/to/file` para usar uma tabela alternativa na mesma forma `R G B name`. Em arquivos `.crayon`, coloque nomes com várias palavras entre aspas: `pen "light goldenrod yellow"`. Nomes desconhecidos e hexadecimal malformado geram um erro de Lua com a localização do script e uma dica curta.

## Texto

O texto usa a fonte variável embutida **Noto Sans Mono**. As coordenadas são o canto superior esquerdo da caixa da linha (como em `rectangle`), e o cursor do terminal começa em `(16, 16)`. Uma única chamada de texto aceita no máximo 10.000 caracteres; strings mais longas geram um erro em vez de bloquear o laço de eventos.

- `drawtext(text, attributes?, color?)` — impressão no estilo terminal: desenha no cursor e passa para a linha seguinte (como `println`). Usa por padrão a cor da caneta ativa. Com dois argumentos, uma tabela ou uma palavra-chave de estilo reconhecida é tratada como atributos; qualquer outra coisa é tratada como cor.
- `text.print(text, opts?)` — desenha no cursor e avança horizontalmente. Quebras de linha embutidas avançam para a linha seguinte.
- `text.println(text?, opts?)` — imprime (padrão `""`) e então passa para a linha seguinte na margem esquerda atual.
- `text.draw(text, x, y, opts?)` — desenha em coordenadas explícitas sem mover o cursor. Quebras de linha avançam para baixo.
- `text.at(x, y)` — move o cursor e define a margem esquerda para as linhas seguintes.
- `text.newline(n?)` — desce `n` linhas (padrão `1`) e volta para a margem.
- `text.pos()` — retorna o cursor `x, y`.
- `text.attributes(opts)` — mescla padrões persistentes, incluindo `color`.
- `text.reset()` — restaura atributos/cor padrão e zera o cursor.
- `text.measure(text, opts?)` — retorna `width, height` em pixels.

Tabela de opções:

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

Palavras-chave de estilo: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (peso 900), `condensed`, `expanded`, `underline`. Várias podem ser combinadas em uma string, por exemplo `"bold italic"`. Como `black` é uma palavra-chave de estilo, escreva `#000000` quando quiser a cor em um `drawtext` de dois argumentos ambíguo. Os aliases localizados para o peso preto (francês `noir`, espanhol `negra`, italiano `nerissimo`, alemão `schwarz`, russo `чёрный`) seguem a mesma regra.

Prioridade de cor: um `color` na tabela de opções, depois uma cor posicional explícita, depois um `text.attributes{ color = ... }` persistente, depois a cor da caneta ativa.

`clear()` redefine o cursor para a margem mas preserva os atributos de texto; `canvas.reset()` e `text.reset()` restauram os padrões.

## Páginas (flipbook)

- `flipon(fps)` — ativa o modo flipbook com buffer duplo.
- `flip()` — troca os buffers e cede até o próximo quadro.
- `flipoff()` — desativa o modo flipbook.

## Área de desenho (canvas)

- `canvas.speed(n)` — ritmo 0..10 (0 instantâneo, padrão 6).
- `canvas.reset(w, h)` — redimensiona/limpa todas as páginas. Cada dimensão deve ser `1..4096`; valores maiores geram um erro em vez de alocar uma área de desenho sem limite.
- `canvas.w()`, `canvas.h()` — tamanho atual.

## Entrada

- `key(name)` — verdadeiro enquanto mantida pressionada.
- `keydown(name)` — verdadeiro no passo em que foi pressionada.
- `keyup(name)` — verdadeiro no passo em que foi solta.
- `mouse()` — retorna `x, y` em coordenadas da área de desenho.
- `mouse.window()` — retorna `x, y` em pixels da janela.
- `mousedown(btn)` — verdadeiro enquanto mantido pressionado (`left`, `right`, `middle`).
- `mouseclick(btn)` — verdadeiro no passo em que foi clicado.
- `cursor(name)` — escolhe o ponteiro do rato (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` restaura `default`; `none` oculta-o. **Requer `-- version 2`.**

Nomes de teclas: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC é reservado para virar a página e não é entregue aos scripts.

## Janela e tela

- `window.width()`, `window.height()` — área cliente em **pixels físicos**.
- `window.scale()` — fator de escala DPI (por exemplo `2.0` em uma tela Retina).
- `window.focused()` — verdadeiro enquanto a janela de desenho tem foco do teclado.
- `screen.width()`, `screen.height()` — tamanho do monitor principal em **pontos lógicos**.
- `canvas.w()`, `canvas.h()` — resolução da área de desenho em pixels; ela pode diferir do tamanho da janela porque a área de desenho é escalada para caber.

## Configurações

Cada script recebe um arquivo TOML persistente em `~/Library/Application Support/Crayon/settings/<hash>.toml`, onde o hash é derivado do caminho normalizado do script. O script sem título/do editor usa o contexto `<console>`. Mover ou renomear um script inicia um novo arquivo de configurações.

- `setting()` — retorna um array ordenado das chaves de nível superior.
- `setting(key)` — retorna o valor, ou `nil` quando a chave está ausente.
- `setting(key, value)` — armazena o valor; passar `nil` remove a chave.

Os valores podem ser booleanos, números finitos, strings e tabelas aninhadas (mapas ou arrays 1..n). Funções, userdata, threads, tabelas cíclicas e NaN/Infinito são rejeitados com um erro.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` é uma função global plana, então também funciona em `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

O arquivo de configurações é TOML editável pelo usuário. Um arquivo malformado é reportado na inicialização e o script começa com configurações vazias; gravar uma configuração reescreve o arquivo em forma TOML normalizada (os comentários não são preservados).

### Preferências do aplicativo (macOS)

**Crayon > Configurações…** (Cmd+,) abre um painel nativo que salva a cada alteração, sem botões OK/Cancelar. As preferências são do aplicativo inteiro (não por script) e ficam em `~/Library/Application Support/Crayon/preferences.toml`:

- **Papel** escolhe a textura padrão. Internamente e na linha de comando, o padrão claro continua `subtle`; **Pergaminho** é `parchment` e **Branco liso** é `none`. Uma opção `--paper` explícita substitui o valor salvo apenas para aquela execução.
- **Gamepad** escolhe **Qualquer gamepad** (o primeiro controle conectado) ou um modelo específico. Se ele não estiver disponível, o Crayon usa o primeiro controle conectado.
- **Saída de áudio** escolhe o padrão do sistema ou um dispositivo nomeado. Um dispositivo ausente volta ao padrão com uma mensagem; a música em reprodução reinicia no novo dispositivo.
- **Tamanho do texto** escala cada editor (Pequeno, Médio, Grande).
- **Continuar em execução sem foco** mantém todas as janelas rodando enquanto o Crayon é o aplicativo ativo. Com a opção desligada, apenas a janela em foco roda e o áudio das janelas sem foco para.
- **Música** e **Efeitos sonoros** são volumes principais (0–100%) multiplicados pelos volumes `music.volume`/`sound` de cada script.

As alterações se aplicam imediatamente a todas as janelas abertas, e as novas janelas as herdam.

## Idioma

- `language()` — devolve o código do idioma da interface (`"en"`, `"fr"`, `"de"`, …) escolhido nas Configurações ou com `--locale`, não o vocabulário `-- translate` do documento. **Requer `-- version 2`.**

## Menu (somente Lua)

`menu` constrói menus nativos. Os menus de script ficam no lado de **execução** da página: a barra de menus do editor mostra Arquivo e Ajuda, e virar para o desenho os substitui pelos menus do script (o menu do aplicativo Crayon continua disponível). Virar de volta para o editor restaura Arquivo e Ajuda.

Ele intencionalmente **não** faz parte de `.crayon`: essa linguagem não tem objetos nem acesso a membros. Os menus pertencem ao script em execução; no macOS, o menu padrão do aplicativo (Sobre/Ocultar/Sair, incluindo Cmd+Q) é mantido ao lado dos menus do script. A barra de menus é criada sob demanda no primeiro `menu.add`, então scripts que nunca usam a API mantêm o padrão da plataforma.

Os construtores retornam **handles** inteiros. Passe esses handles de volta para alterar ou remover entradas.

- `menu.add(title)` — acrescenta um menu de nível superior; retorna um handle.
- `menu.add(title, items)` — o mesmo, e então acrescenta cada entrada do array `items`.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — acrescenta um menu aninhado sob um handle de menu.
- `menu.item(parent, label, opts?)` — acrescenta um item a um handle de menu.
- `menu.separator(parent)` — acrescenta um separador.
- `menu.remove(handle)` — remove uma entrada. Remover um menu também remove seus descendentes e libera suas callbacks Lua.
- `menu.clear()` — remove todos os menus e itens criados por scripts.
- `menu.set_enabled(handle, enabled)` — ativa ou desativa um menu/item.
- `menu.set_checked(handle, checked)` — define o estado de um item de marcação.
- `menu.set_label(handle, text)` — altera o rótulo de um menu ou item.

A tabela `opts` de `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Um array `items` pode conter:

- uma string: um rótulo de item (`"-"` ou `"---"` acrescenta um separador),
- uma tabela com `label` (ou `text`, ou `[1]`) mais quaisquer campos `opts`,
- uma tabela com `separator = true`.

Itens de marcação alternam nativamente quando clicados; a callback pode chamar `menu.set_checked(handle, value)` para armazenar o estado explicitamente:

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

Aceleradores usam a sintaxe do `muda`: modificadores primeiro, depois uma tecla, por exemplo `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` é Command no macOS e Control nas outras plataformas). Sintaxe inválida gera um erro de Lua. A ativação de aceleradores é nativa no macOS; no Windows, depende do laço de mensagens do aplicativo traduzindo aceleradores, o que o winit atualmente não faz, então trate a string ali como uma dica de atalho exibida.

As callbacks rodam a partir do laço principal, fora da renderização e do rastreamento nativo de menus, então podem desenhar, alterar a área de desenho ou adicionar/remover menus (incluindo sua própria entrada). `canvas.reset(w, h)` também chama `menu.clear()`, pois inicia uma cena nova.

No Linux/BSD, o Crayon compila o `muda` sem GTK; chamadas de menu são aceitas mas não têm efeito visível.

## Caminhos de arquivos

Cinco chamadas recebem um caminho de arquivo: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` e a forma de caminho de `playsound(id or path)`. Um caminho absoluto é usado exatamente como escrito. Um caminho relativo é resolvido em relação ao diretório do script em execução — a pasta que contém o arquivo do script — e não em relação ao diretório de trabalho atual do Crayon. A junção é puramente lexical: o Crayon não expande `~`, não normaliza `..`, não verifica se o arquivo existe e não restringe o acesso a uma sandbox.

Existe um diretório de script sempre que o script tem um arquivo: um passado na linha de comando, aberto pelo Finder ou com `open`, ou aberto ou salvo no editor. O Crayon canonicaliza o caminho do script quando pode (caso contrário, mantém o caminho como escrito), então um script com link simbólico é resolvido a partir da pasta do arquivo real. Um documento sem título e a entrada padrão (stdin) não têm arquivo de script, então os caminhos relativos ficam como estão escritos e o sistema operacional os resolve em relação ao diretório de trabalho do processo, que depende de como o Crayon foi iniciado (uma inicialização pelo Finder ou pelo Dock normalmente usa `/`). Salvar como dá um caminho ao buffer sem título, então as execuções seguintes são resolvidas ao lado do arquivo salvo. O arquivo de configurações por script em `~/Library/Application Support/Crayon/settings/<hash>.toml` não tem relação com a resolução de caminhos e não muda.

Scripts `.crayon` não têm `io`, `os`, `package`, `load`, `loadfile`, `dofile` nem `require`; `savepng`, `playmusic` e `playsound` são seu único acesso ao sistema de arquivos, e seguem as regras acima. Scripts `.lua` recebem as variáveis globais reais. `dofile` e `loadfile` são envolvidos para resolver nomes relativos como as cinco chamadas acima. `package.path` recebe o prefixo `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, então `require` procura ao lado do script antes de recorrer ao `./?.lua` relativo ao diretório atual e aos caminhos do sistema; `package.cpath` não é alterado. As demais funções centrais — `io.open`, `io.lines`, `os.remove`, `os.rename` e o resto de `io` e `os` — não são ajustadas e permanecem relativas ao diretório de trabalho do processo.

Por exemplo, `music.load("sounds/theme.mid")` em `/Users/me/art/game.lua` abre `/Users/me/art/sounds/theme.mid`; a mesma chamada a partir de um buffer sem título ou da entrada padrão abre `sounds/theme.mid` em relação ao diretório de trabalho do processo. Use um caminho absoluto quando o resultado não puder depender de como o script foi iniciado.

## Música (MIDI via SoundFont)

- `music.load(path)` — carrega uma música `.mid`. Caminhos relativos são resolvidos ao lado do script; veja a seção Caminhos de arquivos.
- `music.play()` — inicia a reprodução.
- `music.pause()` — pausa a reprodução.
- `music.stop()` — para a reprodução.
- `music.loop(enabled)` — ativa ou desativa a repetição.
- `music.tempo(n)` — define o multiplicador de tempo.
- `music.volume(v)` — define o volume de `0` a `2` (padrão `0.7`); valores fora desse intervalo são limitados. O volume mestre de música nas Configurações escala o resultado.
- `music.playing()` — verdadeiro durante a reprodução.

A música pausa automaticamente quando a janela perde o foco (com «Continuar em execução sem foco» desativado) ou quando o Crayon é desativado, e retoma da mesma posição quando o foco volta. Um `music.pause()` explícito permanece pausado. Com essa preferência desativada, mover o foco entre duas janelas de documento ainda para o áudio da janela anterior em vez de retomá-lo, e os efeitos sonoros param sempre que a música é pausada dessa forma. Se nenhum dispositivo de saída de áudio puder ser aberto, `music.load` e `music.play` ainda têm sucesso em silêncio; `music.playing()` então permanece falso.

## Som (amostras e vozes)

- `sound.load(path)` — carrega um som; retorna um id. Caminhos relativos são resolvidos ao lado do script; veja a seção Caminhos de arquivos.
- `sound.play(id, opts?)` — reproduz uma vez. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — inicia uma voz; retorna o id da voz. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — ajusta a proporção de tom de uma voz em execução.
- `sound.volume(voice_id, vol)` — ajusta o volume de uma voz em execução.
- `sound.stop(voice_id?)` — para uma voz, ou todas as vozes se omitido.

## Conveniências (para crianças)

- `playmusic(path)` — carrega e reproduz um arquivo de música. Caminhos relativos são resolvidos ao lado do script; veja a seção Caminhos de arquivos.
- `playsound(id or path)` — reproduz um id de som ou carrega e reproduz um arquivo. Quando um caminho é fornecido, ele é resolvido ao lado do script; veja a seção Caminhos de arquivos.
- `playnote(note, duration?, volume?, attack?, release?)` — reproduz uma nota (número em Hz ou nome como "C4"); duração padrão de 0,3 s, volume padrão de 1,0 (0–1). A API versão 2 adiciona os tempos de envelope opcionais `attack` e `release` em segundos: a nota surge durante `attack` e desaparece nos últimos `release` segundos, mantendo o volume total entre eles. `attack` tem como padrão 0,01 s e `release` o resto da nota. Passar qualquer um deles na versão 1 é um erro.

## Gamepad

- `gp(name)` — verdadeiro enquanto mantido pressionado. Botões: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — verdadeiro no passo em que foi pressionado.
- `gpup(name)` — verdadeiro no passo em que foi solto.
- `gpaxis(name)` — valor do eixo em -1..1. Eixos: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — verdadeiro quando um gamepad está conectado.

Gatilhos podem chegar como botões (`lt`/`rt`) ou como eixos, dependendo do controle e da plataforma; verificar ambos é a opção portátil.

## Saída

- `savepng(path)` — salva a página atual como PNG. Captura o buffer que está sendo desenhado ativamente; chame depois de compor uma página e antes de `flip()`. Caminhos relativos são resolvidos ao lado do script; veja a seção Caminhos de arquivos.
- `fps(n)` — define a taxa de quadros do flipbook.
- `help(topic)` — mostra ajuda. Imprime apenas tópicos planos `.crayon`; execuções pela linha de comando imprimem no terminal, enquanto a janela não exibe saída normal. Tópicos exclusivos de Lua (`menu`, `music`, `sound`, `window`, `text`, `reset`) são reportados como erros.
