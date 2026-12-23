# Sorteio Honesto

Ajudante de combinação de jogos de loteria, pensado para quem usa o computador com calma.
Ele junta os números do pessoal, mistura com o sorteio seguro do próprio computador,
monta os jogos pedidos, guarda tudo com histórico e ajuda a passar os jogos para o site.

**É só um ajudante de combinação.** Ele não prevê resultados e não aumenta a chance de ganhar.
Na Mega-Sena, cada jogo de 6 números tem 1 chance em 50.063.860, seja qual for.

## O que ele faz

- **Números do pessoal**: cadastre cada pessoa e toque nos números que ela passou no volante.
  Números repetidos entre pessoas contam uma vez só.
- **Incluir o jogo inteiro** de alguém, como a pessoa escolheu.
- **Números fixos** que vão em todos os jogos sorteados; o programa completa o resto.
- **Misturar e gerar** N jogos (até 100), sem jogos repetidos, com o preço total na hora.
- **Espalhar os números** entre os jogos, para cada número do pessoal aparecer mais ou menos a mesma quantidade de vezes.
- **Evitar jogos que muita gente faz** (ligado por padrão): evita datas, sequências, desenhos no volante,
  só pares ou só ímpares. Isso **não muda a chance**, só diminui a chance de dividir o prêmio se ganhar.
  O botão "por quê?" explica isso na tela.
- Se os números do pessoal não bastarem, o programa avisa e completa com números do volante inteiro.
- **Mudar** cada jogo no volante ou **sortear outro** só para aquele jogo.
- **Salvar** com nome e **salvamento automático** (1 segundo depois de cada mudança).
- **Abrir jogo salvo**: cada conjunto de jogos aparece num cartão separado, com nome, loteria, data e
  quantidade de jogos. Dentro de cada cartão, **Ver versões anteriores** mostra a linha do tempo daquele jogo.
  Abrir uma versão antiga abre uma **cópia** dela: nada é apagado, e a tela diz isso com todas as letras.
- **Voltar o que fiz** (botão ou Ctrl+Z).
- **Passar os jogos**: copiar o texto, salvar um arquivo `.txt`, imprimir uma folha com caixinhas para riscar,
  e o modo **um jogo por vez**, com números bem grandes.
- **Como funciona**: a explicação honesta, sempre a um clique.
- Loterias: **Mega-Sena** (principal), e também **Lotofácil** e **Quina**, pela mesma tabela de regras.

Não há preenchimento automático do site da Caixa nesta versão.

## Como usar

Abra o `sorteio-honesto` (no Windows, `sorteio-honesto.exe`). Ele abre a tela no navegador padrão,
em `http://127.0.0.1:<porta>`. Não aparece janela preta no Windows (as mensagens vão para `log.txt`).

- **Atalho na Área de Trabalho (Windows)**: na primeira vez que abre, o programa cria o atalho
  **Sorteio Honesto** na Área de Trabalho, usando o próprio Windows (PowerShell + `WScript.Shell`),
  sem instalar nada. Se não der certo, tenta de novo na próxima vez. Para não criar, use `--sem-atalho`.
  Guarde o `.exe` numa pasta fixa antes de abrir pela primeira vez, porque o atalho aponta para ela.
- **Uma instância só**: abrir o programa de novo (pelo atalho ou pelo arquivo) só abre o navegador
  na tela que já está aberta. Vale no Windows, no macOS e no Linux.
- **Não fecha sozinho**: o programa fica aberto até alguém clicar em **Fechar o programa**, mesmo que a
  pessoa leve horas num jogo. Quem preferir pode ligar o fechamento automático (veja abaixo).
- **Se o programa fechar** (pelo botão em outra janela, travamento ou o computador reiniciou), a tela do
  navegador percebe em poucos segundos e mostra um aviso grande, que cobre tudo, explicando como abrir de novo
  pelo atalho. Quando o programa volta, a tela volta sozinha. O que estava sendo feito fica guardado também no
  navegador; se algo não chegou ao programa, ele pergunta se quer continuar de onde parou.
- Não precisa instalar nada e não usa internet. Nada sai do computador.
- **Jogos concluídos**: depois de passar os jogos, **Finalizar e voltar ao início** (em *Passar os jogos*,
  ou em *Um jogo por vez* quando todos foram marcados) marca o jogo como concluído. Ele vai para
  **Jogos concluídos**, fica só para ver e não aparece mais em *Continuar*. Dá para voltar para
  *em andamento* ou **Começar um jogo novo a partir deste** (uma cópia, em andamento).
- **Números dos jogos concluídos**: em *Montar os jogos*, a opção **Usar também os números dos jogos concluídos**
  junta, sem repetir, os números dos jogos já concluídos da mesma loteria e usa esses números na mistura.
- **Importar jogo de um arquivo .txt**: na tela inicial ou em *Jogos salvos*. Lê o arquivo que o programa salva
  (um jogo por linha), aceita vírgulas, hífens, numeração e cabeçalhos, mostra o resumo antes de guardar e
  aponta as linhas que não conseguiu ler. O jogo importado entra em *Jogos em andamento*.
- **Ordem crescente**: na tela dos jogos, a chave **I/O** mostra os números de cada jogo do menor para o maior.
  Desligada, volta a mostrar a ordem em que os números foram marcados.
- **Acessibilidade**: no alto da tela, escolhe o tamanho **normal (100%)**, que é o padrão, ou **ampliado (200%)**.
  A escolha fica guardada no navegador.
- **Jogos salvos**: cada cartão tem **Mudar o nome** e **Apagar**. Para apagar, a confirmação pode ser
  deslizando o botão até o fim da barra ou escrevendo APAGAR e tocando em OK.
- **Arquivo .txt**: o arquivo salvo leva o nome do jogo salvo. Ao importar, o nome do arquivo vira o nome do jogo.
  Quando um jogo é o jogo inteiro de uma pessoa, o nome dela vai no fim da linha, entre parênteses, por exemplo
  `07 14 23 38 49 56 (Duda)`, e volta ao importar. Listas só com números continuam funcionando.
  O botão **Copiar** continua copiando só os números, para colar no site.

Opções de linha de comando:

```
--porta N              porta local preferida (padrão 47321; se ocupada, usa outra livre)
--sem-navegador        não abre o navegador sozinho
--dados PASTA          pasta de dados
--fechar-sozinho MIN   fecha sozinho depois de MIN minutos (1 a 1440) sem nenhuma tela aberta
--sem-atalho           não cria o atalho na Área de Trabalho (Windows)
--versao               mostra a versão
--ajuda                mostra esta ajuda
```

Variáveis de ambiente: `SORTEIO_HONESTO_DADOS` (pasta de dados), `SORTEIO_HONESTO_SEM_NAVEGADOR=1` e
`SORTEIO_HONESTO_FECHAR_SOZINHO=MIN` (o mesmo que `--fechar-sozinho`; a opção da linha de comando vence).
Por padrão o fechamento automático fica **desligado**.

## Onde ficam os dados

| Sistema | Pasta |
|---|---|
| Windows | `%APPDATA%\SorteioHonesto\` |
| macOS | `~/Library/Application Support/SorteioHonesto/` |
| Linux | `$XDG_DATA_HOME/sorteio-honesto/` ou `~/.local/share/sorteio-honesto/` |

Dentro dela: `estado.json` (o que está aberto agora), `historico/` (uma versão por arquivo, em JSON legível),
`log.txt`, `token.txt` (a chave da tela local, que continua a mesma quando o programa abre de novo, para a
tela reconectar sozinha) e `instancia.json` (a porta em uso, enquanto o programa está aberto). A gravação passa por um arquivo temporário e depois renomeia, então queda de energia não deixa
arquivo pela metade. Para levar os dados para outro computador, copie essa pasta.

Os salvamentos automáticos guardam os últimos 50, o mais novo de cada dia dos últimos 30 dias e o mais novo
de cada jogo (assim nenhum jogo some da lista).
O que foi "Salvo por você" nunca é apagado pelo programa sozinho; só sai se a pessoa apagar o jogo salvo
e confirmar.

## Windows: SmartScreen e Smart App Control

O `.exe` não é assinado digitalmente.

- **SmartScreen**: se o arquivo foi baixado da internet, o Windows pode mostrar "O Windows protegeu o computador".
  Clique em **Mais informações** e depois em **Executar assim mesmo**. Outra forma: botão direito no arquivo →
  **Propriedades** → marque **Desbloquear** → OK. Passar o arquivo por pendrive normalmente não gera o aviso.
- **Smart App Control**: se estiver **ligado**, ele pode bloquear programas sem assinatura, sem exceção por programa.
  Confira em **Segurança do Windows → Controle de aplicativos e navegador → Smart App Control**.
  Se estiver ligado, a decisão de desligar é de quem usa o computador; vale conferir a versão do Windows antes.
- Não precisa do "Visual C++ Redistributable": o programa é compilado com a biblioteca C estática.

## macOS e Linux

Descompacte o arquivo e abra o programa:

- **macOS**: clique duas vezes em **Abrir Sorteio Honesto.command**. Na primeira vez, se o macOS disser que o
  arquivo veio da internet ou é de um desenvolvedor não identificado, clique com o botão direito no arquivo,
  escolha **Abrir** e confirme. Outra forma: **Ajustes do Sistema → Privacidade e Segurança → Abrir Mesmo Assim**.
- **Linux**: abra o **Abrir Sorteio Honesto.sh** (dois cliques, ou `sh "Abrir Sorteio Honesto.sh"` no terminal).
  Se não abrir, dê permissão de execução: `chmod +x sorteio-honesto "Abrir Sorteio Honesto.sh"`.

Os dois abrem a tela no navegador padrão, igual ao Windows.

## Compilar

Precisa só do Rust 1.85 ou mais novo. Não há dependências externas (nenhum crate), nem Node.js,
nem bibliotecas de tela: o HTML, o CSS e o JavaScript são escritos à mão e vão embutidos no programa.

```sh
cargo build --release
# o programa fica em target/release/sorteio-honesto (ou .exe)

cargo test
```

Windows ARM64, com a biblioteca C estática:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target aarch64-pc-windows-msvc
```

No GitHub Actions, o mesmo comando roda num runner `windows-11-arm`.

## Como é feito

- Um único programa em Rust, só com a biblioteca padrão.
- Servidor HTTP mínimo em `127.0.0.1` (nunca aberto para a rede), com conferência do cabeçalho `Host`,
  token aleatório em toda chamada da API e política de conteúdo (CSP) que impede carregar qualquer coisa de fora.
- Sorteio direto do sistema: `BCryptGenRandom` no Windows, `getentropy` no macOS, `getrandom` no Linux.
  Números sem viés por amostragem com rejeição e embaralhamento Fisher–Yates.
- A lógica de gerar os jogos fica no Rust, com testes (uniformidade, sem repetição, números fixos,
  números do pessoal, jogo inteiro, casos de borda).
- JSON lido e escrito por um módulo próprio, com testes.
- Ícones desenhados no próprio código, em SVG com traço simples, na mesma cor do texto (contraste WCAG AA).

## Licença

GPL-3.0-or-later. Veja [LICENSE](LICENSE).
