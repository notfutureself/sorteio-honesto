/* Sorteio Honesto: a tela. A lógica de sortear fica no programa (Rust). */
"use strict";

(function () {
  // ---------- token da sessão ----------
  const params = new URLSearchParams(location.search);
  let token = params.get("t") || "";
  try {
    if (token) sessionStorage.setItem("sorteio-token", token);
    else token = sessionStorage.getItem("sorteio-token") || "";
  } catch (e) { /* sem sessionStorage, segue com o token da URL */ }

  // ---------- utilidades ----------
  const $ = (sel, raiz) => (raiz || document).querySelector(sel);
  const tela = $("#tela");

  function h(tag, attrs, ...filhos) {
    const el = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined) continue;
        // aria-pressed/aria-expanded precisam de "true"/"false" explícitos
        if (v === false && !k.startsWith("aria-")) continue;
        if (k === "class") el.className = v;
        else if (k === "text") el.textContent = v;
        else if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2), v);
        else if (k === "dataset") Object.assign(el.dataset, v);
        else if (typeof v === "boolean" && !k.startsWith("aria-")) el.setAttribute(k, "");
        else el.setAttribute(k, String(v));
      }
    }
    for (const f of filhos.flat(Infinity)) {
      if (f === null || f === undefined || f === false) continue;
      el.append(f instanceof Node ? f : document.createTextNode(String(f)));
    }
    return el;
  }

  // ---------- ícones (SVG próprios, traço simples, cor do texto) ----------
  const SVG = "http://www.w3.org/2000/svg";
  const ICONES = {
    mais: ["M12 5v14", "M5 12h14"],
    menos: ["M5 12h14"],
    relogio: ["c12 12 9", "M12 7v5l3.5 2"],
    pasta: ["M3 7V6a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v2", "M3 7v12h15.5l3-9H6.5L3.5 19"],
    enviar: ["M12 15V3", "M7 8l5-5 5 5", "M5 13v7h14v-7"],
    "seta-esq": ["M19 12H5", "M11 6l-6 6 6 6"],
    "seta-dir": ["M5 12h14", "M13 6l6 6-6 6"],
    lapis: ["M4 20h4L19 9l-4-4L4 16z", "M13.5 6.5l4 4"],
    lixo: ["M4 7h16", "M10 11v6", "M14 11v6", "M6 7l1 13h10l1-13", "M9 7V4h6v3"],
    certo: ["M5 12.5l4.5 4.5L19 7"],
    dado: ["r4 4 16 16 3", "d9 9", "d15 15", "d12 12", "d15 9", "d9 15"],
    salvar: ["M5 4h11l3 3v13H5z", "M8 4v5h7V4", "M8 20v-6h8v6"],
    copiar: ["r9 9 11 11 2", "M15 9V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h3"],
    arquivo: ["M6 3h8l4 4v14H6z", "M14 3v4h4", "M9 13h6", "M9 17h6"],
    impressora: ["M7 9V3h10v6", "M7 17H4v-8h16v8h-3", "M7 14h10v7H7z"],
    "um-por-vez": ["r5 3 14 18 2", "M9 12l2 2 4-4"],
    desfazer: ["M8 5L4 9l4 4", "M4 9h10a5 5 0 0 1 0 10h-4"],
    ajuda: ["c12 12 9", "M9.5 9.5a2.5 2.5 0 1 1 3.4 2.3c-.6.3-.9.9-.9 1.5v.4", "d12 17"],
    desligar: ["M12 3v8", "M6.5 6.5a8 8 0 1 0 11 0"],
    alerta: ["M12 3L2 20h20z", "M12 10v4", "d12 17"],
    casa: ["M3 11l9-8 9 8", "M5 10v10h14V10", "M10 20v-6h4v6"],
    seta: ["M6 9l6 6 6-6"],
    lupa: ["c10.5 10.5 6.5", "M15.5 15.5L21 21", "M8 10.5h5", "M10.5 8v5"],
  };
  function icone(nome) {
    const svg = document.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("class", "ico");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    for (const d of ICONES[nome] || []) {
      let el;
      const n = d.slice(1).split(" ").map(Number);
      if (d[0] === "c") { el = document.createElementNS(SVG, "circle"); el.setAttribute("cx", n[0]); el.setAttribute("cy", n[1]); el.setAttribute("r", n[2]); }
      else if (d[0] === "r") { el = document.createElementNS(SVG, "rect"); el.setAttribute("x", n[0]); el.setAttribute("y", n[1]); el.setAttribute("width", n[2]); el.setAttribute("height", n[3]); el.setAttribute("rx", n[4]); }
      else if (d[0] === "d") { el = document.createElementNS(SVG, "circle"); el.setAttribute("cx", n[0]); el.setAttribute("cy", n[1]); el.setAttribute("r", "1.3"); el.setAttribute("class", "ico-ponto"); }
      else { el = document.createElementNS(SVG, "path"); el.setAttribute("d", d); }
      svg.append(el);
    }
    return svg;
  }
  // ícone + texto, para botões e avisos
  function ic(nome, texto) { return [icone(nome), h("span", { text: texto })]; }
  // texto + ícone depois (ex.: "Próximo →")
  function ci(texto, nome) { return [h("span", { text: texto }), icone(nome)]; }

  const dois = (n) => String(n).padStart(2, "0");

  function reais(centavos) {
    const inteiro = Math.floor(centavos / 100);
    const c = String(centavos % 100).padStart(2, "0");
    return "R$ " + inteiro.toLocaleString("pt-BR") + "," + c;
  }

  async function api(caminho, corpo) {
    const op = { headers: { "X-Token": token }, cache: "no-store" };
    if (corpo !== undefined) {
      op.method = "POST";
      op.headers["Content-Type"] = "application/json";
      op.body = JSON.stringify(corpo);
    }
    const r = await fetch(caminho, op);
    let dados = null;
    try { dados = await r.json(); } catch (e) { dados = null; }
    if (!r.ok) {
      const msg = dados && dados.erro ? dados.erro : "Não consegui falar com o programa.";
      const err = new Error(msg);
      err.status = r.status;
      throw err;
    }
    return dados;
  }

  // Avisos gerais ficam numa faixa fixa no alto da tela (não cobrem os botões) e não somem
  // sozinhos: ficam até a próxima ação ou até a pessoa fechar.
  function flutuar(msg, nomeIcone) {
    const f = $("#aviso-flutuante");
    if (!msg) { f.hidden = true; return; }
    f.replaceChildren(...(nomeIcone ? ic(nomeIcone, msg) : [h("span", { text: msg })]),
      h("button", { class: "flutuante-fechar", type: "button", "aria-label": "Fechar este aviso", onclick: () => { f.hidden = true; } }, "Fechar"));
    f.classList.toggle("flutuante-atencao", nomeIcone === "alerta");
    f.hidden = false;
  }

  function status(msg, erro) {
    const s = $("#status-salvo");
    s.replaceChildren(...(erro ? ic("alerta", msg) : ic("certo", msg)));
    s.classList.toggle("erro", !!erro);
  }

  function horaAgora() {
    const d = new Date();
    return dois(d.getHours()) + ":" + dois(d.getMinutes());
  }

  // ---------- diálogo ----------
  const dialogo = $("#dialogo");
  function abrirDialogo(titulo, corpo, acoes) {
    $("#dialogo-titulo").textContent = titulo;
    const c = $("#dialogo-corpo");
    c.replaceChildren(...[].concat(corpo));
    const a = $("#dialogo-acoes");
    a.replaceChildren(...acoes);
    if (!dialogo.open) dialogo.showModal();
  }
  function fecharDialogo() {
    if (dialogo.open) dialogo.close();
  }

  function confirmar(titulo, texto, rotuloSim, aoSim) {
    abrirDialogo(titulo, h("p", { text: texto }), [
      h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar"),
      h("button", { class: "btn btn-principal", type: "button", onclick: () => { fecharDialogo(); aoSim(); } }, rotuloSim),
    ]);
  }

  // ---------- acessibilidade: tamanho da tela (zoom) ----------
  // Padrão: 100% (tamanho comum de computador). "Ampliado": 200%, o tamanho grande das versões anteriores.
  // A escolha fica guardada neste navegador.
  const CHAVE_ZOOM = "sorteio-honesto-zoom";
  let zoomAmpliado = false;
  try { zoomAmpliado = localStorage.getItem(CHAVE_ZOOM) === "200"; } catch (e) { /* sem localStorage: fica 100% */ }

  function aplicarZoom() {
    document.documentElement.classList.toggle("zoom-ampliado", zoomAmpliado);
    const b = $("#btn-zoom-topo");
    if (b) {
      b.replaceChildren(...ic("lupa", zoomAmpliado ? "Acessibilidade: ampliado (200%)" : "Acessibilidade: tamanho normal (100%)"));
      b.setAttribute("aria-label", "Acessibilidade: tamanho da tela. Agora: " + (zoomAmpliado ? "ampliado, 200%" : "normal, 100%") + ". Toque para mudar.");
    }
  }
  function definirZoom(ampliado) {
    zoomAmpliado = !!ampliado;
    try { localStorage.setItem(CHAVE_ZOOM, zoomAmpliado ? "200" : "100"); } catch (e) { /* segue sem guardar */ }
    aplicarZoom();
  }
  function abrirAcessibilidade() {
    const grupo = h("div", { class: "opcoes-zoom", role: "radiogroup", "aria-labelledby": "zoom-pergunta" });
    const opcao = (ampliado, titulo, desc) => {
      const marcado = zoomAmpliado === ampliado;
      return h("button", {
        class: "btn opcao-zoom" + (marcado ? " escolhida" : ""), type: "button", role: "radio", "aria-checked": String(marcado),
        id: ampliado ? "zoom-200" : "zoom-100",
        dataset: { titulo },
        onclick: () => {
          definirZoom(ampliado);
          for (const b of grupo.querySelectorAll(".opcao-zoom")) {
            const este = b.id === (ampliado ? "zoom-200" : "zoom-100");
            b.setAttribute("aria-checked", String(este));
            b.classList.toggle("escolhida", este);
            const t = b.querySelector(".opcao-zoom-titulo");
            const rotulo = b.dataset.titulo;
            t.replaceChildren(...(este ? ic("certo", rotulo) : [rotulo]));
          }
          porRecado("zoom", ampliado ? "Tela ampliada (200%)." : "Tela no tamanho normal (100%).");
          const r = $("#recado-zoom-dialogo");
          if (r) { r.hidden = false; r.replaceChildren(...ic("certo", ampliado ? "Tela ampliada (200%)." : "Tela no tamanho normal (100%).")); }
        },
      }, h("span", { class: "opcao-zoom-titulo" }, (marcado ? ic("certo", titulo) : titulo)), h("span", { class: "opcao-zoom-desc", text: desc }));
    };
    abrirDialogo("Acessibilidade: tamanho da tela", [
      h("p", { id: "zoom-pergunta", text: "Escolha o tamanho das letras e dos botões. A escolha fica guardada neste navegador." }),
      grupo,
      h("p", { class: "recado", id: "recado-zoom-dialogo", role: "status", hidden: true }),
    ], [h("button", { class: "btn btn-principal", type: "button", onclick: fecharDialogo }, "Pronto")]);
    grupo.append(
      opcao(false, "Tamanho normal (100%)", "O tamanho comum. É o indicado quando o computador já está com a tela ampliada."),
      opcao(true, "Ampliado (200%)", "Letras e botões bem grandes, como nas versões anteriores."));
  }

  // ---------- estado ----------
  let modalidades = [];
  let estado = null;
  let telaAtual = "inicio";
  let voltarPara = "inicio";
  const desfazer = [];
  let temporizadorAutosave = null;
  let animarBolas = false;

  function mod(id) {
    return modalidades.find((m) => m.id === (id || estado.modalidade)) || modalidades[0];
  }

  function precoInfo(dezenas) {
    const m = mod();
    return m.precos.find((p) => p.dezenas === dezenas) || m.precos[0];
  }

  function estadoNovo(modalidade) {
    const m = modalidades.find((x) => x.id === modalidade) || modalidades[0];
    return {
      versao: 1,
      jogoId: novoJogoId(),
      modalidade: m.id,
      dezenas: m.base,
      quantidade: 10,
      pessoas: [],
      fixos: [],
      espalhar: true,
      evitarPopulares: true,
      usarAnteriores: false,
      concluido: false,
      jogos: [],
      avisos: [],
      nome: "",
      atualizado: null,
    };
  }

  function novoJogoId() {
    const b = new Uint8Array(8);
    crypto.getRandomValues(b);
    return "jogo-" + Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
  }

  function normalizarEstado(e) {
    const base = estadoNovo(e && e.modalidade);
    if (!e || typeof e !== "object") return base;
    const s = Object.assign(base, e);
    if (!Array.isArray(s.pessoas)) s.pessoas = [];
    if (!Array.isArray(s.fixos)) s.fixos = [];
    if (!Array.isArray(s.jogos)) s.jogos = [];
    if (!Array.isArray(s.avisos)) s.avisos = [];
    s.concluido = s.concluido === true; // dados antigos, sem o campo, ficam "em andamento"
    s.usarAnteriores = s.usarAnteriores === true;
    if (typeof s.jogoId !== "string" || !/^[A-Za-z0-9_-]{1,80}$/.test(s.jogoId)) s.jogoId = novoJogoId();
    s.pessoas = s.pessoas.map((p) => ({
      nome: String(p.nome || ""),
      // mantém a ordem em que os números foram marcados
      numeros: Array.isArray(p.numeros) ? p.numeros.slice() : [],
      incluirInteiro: !!p.incluirInteiro,
    }));
    s.jogos = s.jogos.map((j) => ({
      // mantém a ordem em que os números foram marcados (a chave "Ordem crescente" só muda a exibição)
      numeros: (j.numeros || []).slice(),
      origem: j.origem || null,
      marcado: j.marcado !== false,
      populares: Array.isArray(j.populares) ? j.populares : [],
    }));
    const m = mod(s.modalidade);
    if (s.dezenas < m.base || s.dezenas > m.maximo) s.dezenas = m.base;
    return s;
  }

  function copia(x) { return JSON.parse(JSON.stringify(x)); }

  function guardarParaDesfazer() {
    desfazer.push(copia(estado));
    if (desfazer.length > 40) desfazer.shift();
    atualizarBotaoDesfazer();
  }

  function atualizarBotaoDesfazer() {
    $("#btn-desfazer").hidden = desfazer.length === 0;
  }

  // ---------- rascunho no navegador ----------
  // Cada mudança vai na hora para o navegador (localStorage) e, 1 segundo depois, para o
  // programa. Se o programa cair, o rascunho do navegador é oferecido de volta.
  const CHAVE_RASCUNHO = "sorteio-honesto-rascunho";
  let pendente = false; // há mudança que o programa ainda não recebeu
  let resumoPendente = "";

  function guardarRascunho(salvo) {
    try { localStorage.setItem(CHAVE_RASCUNHO, JSON.stringify({ estado, salvo: !!salvo, quando: Date.now() })); }
    catch (e) { /* navegador sem localStorage: segue só com o programa */ }
  }
  function lerRascunho() {
    try { return JSON.parse(localStorage.getItem(CHAVE_RASCUNHO) || "null"); } catch (e) { return null; }
  }

  function mudou(resumo) {
    estado.atualizado = new Date().toISOString();
    pendente = true;
    resumoPendente = resumo || resumoPendente;
    guardarRascunho(false);
    $("#status-salvo").replaceChildren(h("span", { text: "Salvando…" }));
    clearTimeout(temporizadorAutosave);
    temporizadorAutosave = setTimeout(() => salvarAutomatico(resumoPendente), 1000);
  }

  async function salvarAutomatico(resumo, guardarVersao) {
    clearTimeout(temporizadorAutosave);
    temporizadorAutosave = null;
    const enviado = JSON.stringify(estado);
    try {
      await api("/api/estado", { estado, resumo: resumo || "", guardarVersao: !!guardarVersao });
      if (JSON.stringify(estado) === enviado) { pendente = false; resumoPendente = ""; guardarRascunho(true); }
      status("Tudo salvo automaticamente às " + horaAgora());
      return true;
    } catch (e) {
      pendente = true;
      status("Ainda não salvei no programa. O que você fez está guardado neste navegador.", true);
      return false;
    }
  }

  // ---------- recados na tela ----------
  // Mensagens calmas, escritas perto do lugar onde a coisa aconteceu, no lugar de avisos
  // que aparecem e somem. Ficam guardadas até a próxima ação naquele mesmo lugar.
  const recados = {};
  function recado(chave, texto, tipo) {
    if (texto) recados[chave] = { texto, tipo: tipo || "ok" };
    else delete recados[chave];
  }
  function mostrarRecado(chave, id) {
    const r = recados[chave];
    const el = h("p", { class: "recado" + (r && r.tipo === "atencao" ? " recado-atencao" : ""), id: id || ("recado-" + chave), role: "status", "aria-live": "polite" });
    if (r) el.append(...(r.tipo === "atencao" ? ic("alerta", r.texto) : ic("certo", r.texto)));
    else el.hidden = true;
    return el;
  }
  // Mostra o recado na hora, sem redesenhar (quando a tela não precisa mudar).
  function porRecado(chave, texto, tipo) {
    recado(chave, texto, tipo);
    const el = document.getElementById("recado-" + chave);
    if (!el) return;
    const novo = mostrarRecado(chave, el.id);
    el.replaceWith(novo);
    if (texto) { novo.classList.remove("recado-novo"); void novo.offsetWidth; novo.classList.add("recado-novo"); }
    if (texto && chave === "dezenas") requestAnimationFrame(() => mostrarInteiro(novo));
  }

  // ---------- ajuda: sempre uma caixa que abre na própria página ----------
  let contadorAjuda = 0;
  function ajudaInline(rotulo, titulo, paragrafos) {
    const id = "ajuda-" + (++contadorAjuda);
    const caixa = h("div", { class: "porque ajuda-caixa", id, hidden: true, role: "region", "aria-label": titulo });
    const botao = h("button", {
      class: "btn-link ajuda-link", type: "button", "aria-expanded": "false", "aria-controls": id,
      onclick: () => alternar(caixa.hidden),
    }, icone("ajuda"), h("span", { text: rotulo }));
    function alternar(abrir) {
      caixa.hidden = !abrir;
      botao.setAttribute("aria-expanded", String(abrir));
      if (abrir) requestAnimationFrame(() => mostrarInteiro(caixa));
      else botao.focus({ preventScroll: true });
    }
    caixa.append(
      h("p", { class: "ajuda-titulo", text: titulo }),
      ...paragrafos,
      h("div", { class: "ajuda-fechar" },
        h("button", { class: "btn btn-pequeno", type: "button", onclick: () => alternar(false) }, "Fechar esta explicação")));
    return { botao, caixa };
  }

  // Rola só o necessário para a caixa inteira aparecer (sem animação se a pessoa pediu menos movimento).
  function mostrarInteiro(el) {
    const margem = 16;
    const r = el.getBoundingClientRect();
    const suave = !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let delta = 0;
    if (r.height + 2 * margem > window.innerHeight) delta = r.top - margem;
    else if (r.bottom > window.innerHeight - margem) delta = r.bottom - (window.innerHeight - margem);
    else if (r.top < margem) delta = r.top - margem;
    if (Math.abs(delta) > 1) window.scrollBy({ top: delta, behavior: suave ? "smooth" : "auto" });
  }

  // Destaca com calma a linha que acabou de mudar.
  function destacar(el) {
    if (!el) return;
    el.classList.remove("mudou-agora");
    void el.offsetWidth;
    el.classList.add("mudou-agora");
  }

  // ---------- navegação ----------
  // Rolagem e foco de cada tela, para voltar ao mesmo lugar quando a pessoa volta.
  const memoriaTelas = {};
  let focoPendente = null; // seletor do botão que deve receber o foco depois de redesenhar

  // Caminho (posição entre irmãos) do elemento com foco, para devolvê-lo depois de redesenhar a mesma tela.
  function caminhoDoFoco() {
    let el = document.activeElement;
    if (!el || el === document.body || !tela.contains(el)) return null;
    const caminho = [];
    while (el && el !== tela) {
      caminho.unshift([...el.parentElement.children].indexOf(el));
      el = el.parentElement;
    }
    return caminho;
  }
  function elementoNoCaminho(caminho) {
    let el = tela;
    for (const i of caminho || []) {
      el = el && el.children[i];
    }
    return el && el !== tela && typeof el.focus === "function" ? el : null;
  }

  function guardarLugar() {
    memoriaTelas[telaAtual] = { y: window.scrollY };
  }

  // Volta para uma tela anterior, no lugar e no botão onde a pessoa estava.
  function voltarTela(nome) {
    ir(nome, { restaurar: true });
  }

  // Redesenha a tela atual sem mexer na rolagem (mudanças dentro da mesma tela).
  function redesenhar(foco) {
    ir(telaAtual, { manter: true, foco });
  }

  // Depois de redesenhar, confere se um recado ficou fora da tela e rola só o necessário.
  function garantirVisivel(id) {
    requestAnimationFrame(() => {
      const el = document.getElementById(id);
      if (el && !el.hidden) mostrarInteiro(el);
    });
  }

  function ir(nome, opcoes) {
    opcoes = opcoes || {};
    if (nome !== telaAtual) flutuar("");
    const mesma = nome === telaAtual && tela.childElementCount > 0;
    const manter = mesma || !!opcoes.manter;
    const yAntes = window.scrollY;
    const caminhoFoco = manter ? caminhoDoFoco() : null;
    if (!manter && !opcoes.restaurar) guardarLugar();
    if (estado && estado.concluido && (nome === "montar" || nome === "jogos")) nome = "ver";
    // a contagem dos jogos concluídos pode ter mudado (finalizar, voltar, abrir outro jogo)
    if (nome === "montar" && !opcoes.manter && !opcoes.concluidosAtualizados) {
      atualizarConcluidos().then(() => { if (telaAtual === "montar") ir("montar", { manter: true, concluidosAtualizados: true }); });
    }
    telaAtual = nome;
    const desenhar = {
      ver: telaVer,
      inicio: telaInicio,
      montar: telaMontar,
      jogos: telaJogos,
      historico: telaHistorico,
      importar: telaImportar,
      exportar: telaExportar,
      passar: telaPassar,
      como: telaComo,
    }[nome];
    tela.replaceChildren();
    const conteudo = desenhar(opcoes || {});
    conteudo.classList.add("animar-tela");
    tela.append(conteudo);
    const titulo = $("h1", tela);
    if (titulo) titulo.setAttribute("tabindex", "-1");
    if (manter) {
      window.scrollTo(0, yAntes);
    } else if (opcoes.restaurar && memoriaTelas[nome]) {
      window.scrollTo(0, memoriaTelas[nome].y);
    } else {
      window.scrollTo(0, 0);
    }
    const alvo = focoPendente ? $(focoPendente) : (opcoes.foco ? $(opcoes.foco) : null);
    focoPendente = null;
    const mesmoLugar = manter && caminhoFoco ? elementoNoCaminho(caminhoFoco) : null;
    if (alvo) alvo.focus({ preventScroll: true });
    else if (mesmoLugar && !mesmoLugar.disabled) mesmoLugar.focus({ preventScroll: true });
    else if (!manter && titulo) titulo.focus({ preventScroll: true });
  }

  // ---------- início ----------
  function temTrabalho() {
    return estado && (estado.pessoas.length > 0 || estado.jogos.length > 0 || estado.fixos.length > 0);
  }

  // Um jogo "em andamento" é o que está aberto, tem alguma coisa feita e ainda não foi concluído.
  function emAndamento() {
    return temTrabalho() && !estado.concluido;
  }

  // Números dos jogos concluídos, por loteria (vem do programa).
  let concluidosInfo = {};
  function concluidosDaLoteria(id) {
    return concluidosInfo[id || estado.modalidade] || { jogos: 0, numeros: [] };
  }
  async function atualizarConcluidos() {
    try {
      const r = await api("/api/inicio");
      concluidosInfo = r.concluidos || {};
    } catch (e) { /* fica o que já tinha */ }
  }

  function telaInicio() {
    const frag = h("div");
    frag.append(h("h1", { text: "Olá! O que vamos fazer?" }));
    const qr = quadroRascunho();
    if (qr) frag.append(qr);
    frag.append(h("button", {
      class: "btn btn-principal btn-grande-menu", type: "button",
      onclick: () => {
        if (emAndamento()) {
          confirmar(
            "Começar jogos novos?",
            "O jogo que está aberto agora continua guardado em “Jogos salvos”. Dá para abrir ele de novo quando quiser.",
            "Sim, fazer jogos novos",
            async () => {
              if (!(await salvarAutomatico("guardado antes de começar jogos novos", true))) {
                porRecado("inicio", "Não consegui guardar o jogo de agora. Tente de novo daqui a pouco.", "atencao");
                return;
              }
              for (const k of Object.keys(recados)) delete recados[k];
              guardarParaDesfazer();
              estado = estadoNovo(estado.modalidade);
              mudou("começou jogos novos");
              ir("montar");
            }
          );
        } else if (temTrabalho() && estado.concluido) {
          // o jogo aberto já foi concluído: fica guardado em "Jogos concluídos", sem precisar perguntar
          guardarParaDesfazer();
          for (const k of Object.keys(recados)) delete recados[k];
          estado = estadoNovo(estado.modalidade);
          mudou("começou jogos novos");
          recado("desfazer", "Começamos jogos novos. O jogo concluído continua guardado em “Jogos concluídos”.");
          ir("montar");
        } else {
          ir("montar");
        }
      },
    }, ic("mais", "Fazer jogos novos")));

    if (emAndamento()) {
      const quando = estado.atualizado ? descreverQuando(isoLocal(estado.atualizado)) : "";
      const nome = estado.nome ? "“" + estado.nome + "”" : mod().nome;
      frag.append(h("button", {
        class: "btn btn-grande-menu", type: "button",
        onclick: () => ir(estado.jogos.length ? "jogos" : "montar"),
      }, ic("seta-dir", "Continuar: " + nome + (quando ? " (" + quando + ")" : ""))));
    }

    const linha = h("div", { class: "linha-botoes" });
    linha.append(
      h("button", { class: "btn btn-grande-menu", type: "button", onclick: () => { voltarPara = "inicio"; secaoSalvos = "andamento"; ir("historico"); } }, ic("pasta", "Jogos em andamento")),
      h("button", { class: "btn btn-grande-menu", type: "button", onclick: () => { voltarPara = "inicio"; secaoSalvos = "concluidos"; ir("historico"); } }, ic("certo", "Jogos concluídos")),
    );
    frag.append(linha);
    const linha2 = h("div", { class: "linha-botoes" });
    linha2.append(
      h("button", {
        class: "btn btn-grande-menu", type: "button",
        onclick: () => {
          if (jogosMarcados().length) { voltarPara = "inicio"; ir("exportar"); }
          else porRecado("inicio", "Ainda não há jogos para passar. Toque em “Fazer jogos novos” ou em “Continuar” e depois em “Misturar e gerar”.", "atencao");
        },
      }, ic("enviar", "Passar pro site"))
    );
    linha2.append(h("button", { class: "btn btn-grande-menu", type: "button", onclick: () => { voltarPara = "inicio"; abrirImportar(); } }, ic("arquivo", "Importar jogo de um arquivo .txt")));
    frag.append(linha2);
    frag.append(mostrarRecado("inicio"));
    frag.append(h("p", { class: "subtitulo", class: "subtitulo mt18" },
      "Este programa só ajuda a combinar os números. Ele não aumenta a chance de ganhar. ",
      h("button", { class: "btn-link", type: "button", onclick: () => { voltarPara = "inicio"; ir("como"); } }, "Entenda como funciona")));
    return frag;
  }

  // ---------- montar ----------
  function telaMontar() {
    const m = mod();
    const frag = h("div");
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Montar os jogos" }),
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => ir("inicio") }, ic("seta-esq", "Início"))));

    frag.append(mostrarRecado("desfazer"));

    // loteria
    const escolhasLot = h("div", { class: "escolhas", role: "group", "aria-label": "Loteria" });
    for (const x of modalidades) {
      escolhasLot.append(h("button", {
        class: "escolha", type: "button", "aria-pressed": x.id === estado.modalidade,
        onclick: () => trocarModalidade(x.id),
      }, x.nome));
    }
    frag.append(h("div", { class: "cartao" }, h("h2", { class: "mt0", text: "Qual loteria?" }), escolhasLot, mostrarRecado("loteria")));

    // 1. pessoas
    const c1 = h("div", { class: "cartao" });
    c1.append(h("div", { class: "passo" }, h("span", { class: "passo-num", text: "1" }), h("h2", { class: "m0", text: "Números do pessoal" })));
    if (!estado.pessoas.length) {
      c1.append(h("p", { class: "vazio mt12", text: "Ninguém ainda. Toque em “Adicionar pessoa”. Se preferir, pode deixar vazio e sortear do volante inteiro." }));
    }
    estado.pessoas.forEach((p, i) => {
      const bolas = h("div", { class: "bolas" });
      if (!p.numeros.some((n) => n <= mod().volante)) bolas.append(h("span", { class: "vazio", text: "sem números ainda" }));
      for (const n of p.numeros.filter((n) => n <= mod().volante)) bolas.append(h("span", { class: "bola", text: dois(n) }));
      const incluir = h("label", { class: "marcar" },
        h("input", {
          type: "checkbox", checked: p.incluirInteiro,
          onchange: (ev) => { guardarParaDesfazer(); p.incluirInteiro = ev.target.checked; mudou("mudou incluir o jogo de " + p.nome); },
        }),
        "incluir o jogo inteiro");
      c1.append(h("div", { class: "pessoa" },
        h("button", { class: "pessoa-nome", type: "button", title: "Mudar nome ou números", dataset: { pessoa: i }, onclick: () => editarPessoa(i) }, p.nome || "Sem nome"),
        h("button", { class: "pessoa-nome", type: "button", "aria-label": "Mudar os números de " + (p.nome || "pessoa"), onclick: () => editarPessoa(i) }, bolas),
        h("div", null, incluir,
          h("button", { class: "btn btn-pequeno", type: "button", onclick: () => editarPessoa(i) }, ic("lapis", "Mudar")))));
    });
    c1.append(h("div", { class: "acoes" },
      h("button", { class: "btn", type: "button", id: "btn-add-pessoa", onclick: () => editarPessoa(-1) }, ic("mais", "Adicionar pessoa"))));
    c1.append(mostrarRecado("pessoas"));
    frag.append(c1);

    // 2. fixos
    const c2 = h("div", { class: "cartao" });
    c2.append(h("div", { class: "passo" }, h("span", { class: "passo-num", text: "2" }), h("h2", { class: "m0", text: "Números fixos (vão em todos os jogos)" })));
    const bf = h("div", { class: "bolas mt12" });
    if (!estado.fixos.some((n) => n <= mod().volante)) bf.append(h("span", { class: "vazio", text: "nenhum" }));
    for (const n of estado.fixos.filter((n) => n <= mod().volante)) bf.append(h("span", { class: "bola bola-fixa", text: dois(n) }));
    c2.append(bf, h("div", { class: "acoes" },
      h("button", { class: "btn btn-azul", type: "button", id: "btn-fixos", onclick: editarFixos }, estado.fixos.length ? ic("lapis", "Mudar os fixos") : ic("mais", "Escolher fixos"))));
    c2.append(mostrarRecado("fixos"));
    frag.append(c2);

    // 3. quantidade e dezenas
    const c3 = h("div", { class: "cartao" });
    c3.append(h("div", { class: "passo" }, h("span", { class: "passo-num", text: "3" }), h("h2", { class: "m0", text: "Quantos jogos?" })));
    const valor = h("span", { class: "contador-valor", text: String(estado.quantidade), "aria-live": "polite" });
    const total = h("span", { class: "total" });
    const atualizarTotal = () => {
      const p = precoInfo(estado.dezenas);
      total.textContent = "Total: " + reais(p.centavos * estado.quantidade);
    };
    const mudarQtd = (d) => {
      const novo = Math.min(100, Math.max(1, estado.quantidade + d));
      if (novo === estado.quantidade) {
        porRecado("quantidade", estado.quantidade === 1 ? "O mínimo é 1 jogo." : "O máximo é 100 jogos.", "atencao");
        return;
      }
      estado.quantidade = novo;
      valor.textContent = String(novo);
      atualizarTotal();
      mudou("mudou a quantidade de jogos");
      porRecado("quantidade", "Agora são " + plural(novo, "jogo", "jogos") + ". Total: " + reais(precoInfo(estado.dezenas).centavos * novo) + ".");
    };
    c3.append(h("div", { class: "acoes centro-v" },
      h("div", { class: "contador" },
        h("button", { class: "btn", type: "button", "aria-label": "Menos um jogo", onclick: () => mudarQtd(-1) }, icone("menos")),
        valor,
        h("button", { class: "btn", type: "button", "aria-label": "Mais um jogo", onclick: () => mudarQtd(1) }, icone("mais"))),
      total),
      mostrarRecado("quantidade"));

    if (m.maximo > m.base) {
      const sel = h("div", { class: "escolhas", role: "group", "aria-label": "Números por jogo" });
      for (const p of m.precos) {
        sel.append(h("button", {
          class: "escolha", type: "button", "aria-pressed": p.dezenas === estado.dezenas,
          dataset: { dezenas: p.dezenas },
          onclick: (ev) => trocarDezenas(p.dezenas, ev.currentTarget),
        }, p.dezenas + " números · " + p.preco));
      }
      c3.append(h("h3", { text: "Números em cada jogo" }), sel, mostrarRecado("dezenas"));
    }
    atualizarTotal();
    frag.append(c3);

    // 4. opções
    const c4 = h("div", { class: "cartao" });
    c4.append(h("div", { class: "passo" }, h("span", { class: "passo-num", text: "4" }), h("h2", { class: "m0", text: "Opções" })));
    const ajudaEspalhar = ajudaInline("o que é isso?", "Espalhar os números", [
      h("p", { text: "Com esta opção ligada, o programa tenta usar cada número do pessoal mais ou menos a mesma quantidade de vezes entre os jogos. É um jeito justo de dividir os números entre todo mundo." }),
      h("p", { text: "Não é um “fechamento” e não aumenta a chance de ganhar. Cada jogo continua com a mesma chance de qualquer outro." }),
    ]);
    const ajudaPorque = ajudaInline("por quê?", "Evitar jogos que muita gente faz", [
      h("p", null, h("strong", null, "Isso não aumenta a sua chance de ganhar.")),
      h("p", { text: "Cada jogo de " + m.base + " números tem exatamente a mesma chance: " + m.chance + " na " + m.nome + ". O que esta opção faz é evitar combinações que muita gente costuma jogar, como datas de aniversário, números seguidos, só pares ou desenhos no volante. Assim, se você ganhar, diminui a chance de ter que dividir o prêmio com muita gente." }),
      h("p", { text: "O jogo inteiro de uma pessoa, quando incluído, entra como ela escolheu, mesmo que seja um desses." }),
    ]);
    c4.append(h("div", null,
      h("label", { class: "marcar" },
        h("input", { type: "checkbox", checked: estado.espalhar, onchange: (ev) => {
          estado.espalhar = ev.target.checked; mudou("mudou espalhar");
          porRecado("opcoes", ev.target.checked ? "“Espalhar os números” está ligado. Vale a partir do próximo “Misturar e gerar”." : "“Espalhar os números” está desligado. Vale a partir do próximo “Misturar e gerar”.");
        } }),
        "Espalhar os números entre os jogos"),
      ajudaEspalhar.botao));
    c4.append(ajudaEspalhar.caixa);
    c4.append(h("div", null,
      h("label", { class: "marcar" },
        h("input", { type: "checkbox", checked: estado.evitarPopulares, onchange: (ev) => {
          estado.evitarPopulares = ev.target.checked; mudou("mudou evitar jogos comuns");
          porRecado("opcoes", ev.target.checked ? "“Evitar jogos que muita gente faz” está ligado. Vale a partir do próximo “Misturar e gerar”." : "“Evitar jogos que muita gente faz” está desligado. Vale a partir do próximo “Misturar e gerar”.");
        } }),
        "Evitar jogos que muita gente faz"),
      ajudaPorque.botao),
      ajudaPorque.caixa);

    const info = concluidosDaLoteria();
    const n = info.numeros.length;
    const ajudaAnt = ajudaInline("o que é isso?", "Usar também os números dos jogos concluídos", [
      h("p", { text: "Junta, sem repetir, todos os números que apareceram nos jogos que você já marcou como concluídos na " + m.nome + ". Esses números entram na mistura junto com os números do pessoal." }),
      h("p", { text: "As outras regras continuam valendo: números fixos, “espalhar” e “evitar jogos que muita gente faz”. Se esses números não bastarem para montar os jogos pedidos, o programa completa com números do volante inteiro e avisa." }),
      h("p", { text: "Isso não aumenta a chance de ganhar. Cada jogo continua com a mesma chance de qualquer outro." }),
    ]);
    const textoAnt = info.jogos
      ? "Encontrei " + plural(n, "número diferente", "números diferentes") + " em " + plural(info.jogos, "jogo concluído", "jogos concluídos") + " da " + m.nome + ": " + info.numeros.map(dois).join(", ") + "."
      : "Ainda não há jogos concluídos da " + m.nome + ". Quando você finalizar um jogo, os números dele aparecem aqui.";
    c4.append(h("div", { class: "mt12" },
      h("label", { class: "marcar" },
        h("input", { type: "checkbox", checked: estado.usarAnteriores && info.jogos > 0, disabled: info.jogos === 0, onchange: (ev) => {
          estado.usarAnteriores = ev.target.checked; mudou("mudou usar números dos jogos concluídos");
          porRecado("opcoes", ev.target.checked ? "Os números dos jogos concluídos vão entrar na mistura no próximo “Misturar e gerar”." : "Os números dos jogos concluídos não vão ser usados.");
        } }),
        "Usar também os números dos jogos concluídos"),
      ajudaAnt.botao),
      h("p", { class: "subtitulo mt10", id: "info-anteriores", text: textoAnt }),
      ajudaAnt.caixa,
      mostrarRecado("opcoes"));
    frag.append(c4);

    frag.append(h("div", { class: "acoes" },
      h("button", { type: "button", class: "btn btn-principal btn-gerar", onclick: (ev) => gerar(ev.currentTarget) }, ic("dado", "Misturar e gerar"))));
    frag.append(mostrarRecado("gerar"));
    if (estado.jogos.length) {
      frag.append(h("div", { class: "acoes" },
        h("button", { class: "btn", type: "button", onclick: () => ir("jogos") }, "Ver os " + estado.jogos.length + " jogos de agora")));
    }
    return frag;
  }

  // Troca quantos números cada jogo tem. A tela não é redesenhada nem rolada:
  // só os botões, o total e o recado logo abaixo mudam, explicando o que aconteceu.
  function trocarDezenas(d, botao) {
    if (d === estado.dezenas) return; // já está escolhido: nada muda
    const antes = estado.dezenas;
    guardarParaDesfazer();
    estado.dezenas = d;
    mudou("mudou os números por jogo");
    const grupo = botao.parentElement;
    for (const b of grupo.children) b.setAttribute("aria-pressed", String(Number(b.dataset.dezenas) === d));
    const p = precoInfo(d);
    const partes = ["Agora cada jogo tem " + d + " números (" + p.preco + " cada)."];
    let atencao = false;
    if (estado.jogos.length) {
      const tam = estado.jogos[0].numeros.length;
      if (tam !== d) {
        partes.push("Os " + plural(estado.jogos.length, "jogo", "jogos") + " que já foram gerados continuam com " + tam + " números. Para fazer jogos com " + d + " números, toque em “Misturar e gerar”.");
      }
    }
    const fixos = estado.fixos.filter((n) => n <= mod().volante);
    if (fixos.length >= d) {
      partes.push("Atenção: há " + plural(fixos.length, "número fixo", "números fixos") + ", e cada jogo precisa de espaço para pelo menos um número sorteado. Tire algum número fixo antes de gerar.");
      atencao = true;
    }
    const grandes = estado.pessoas.filter((x) => x.incluirInteiro && x.numeros.filter((n) => n <= mod().volante).length > d);
    if (grandes.length) {
      partes.push("Atenção: o jogo inteiro de " + grandes.map((x) => x.nome || "uma pessoa").join(", ") + " tem mais de " + d + " números. Desmarque “incluir o jogo inteiro” ou escolha mais números por jogo.");
      atencao = true;
    }
    porRecado("quantidade", "");
    porRecado("dezenas", partes.join(" "), atencao ? "atencao" : "ok");
    // o total muda junto
    const total = document.querySelector(".contador") && document.querySelector(".contador").parentElement.querySelector(".total");
    if (total) total.textContent = "Total: " + reais(p.centavos * estado.quantidade);
    // o limite de números fixos depende disso; o texto do diálogo já explica quando abrir
    void antes;
  }

  function trocarModalidade(id) {
    if (id === estado.modalidade) return;
    const anterior = mod();
    const aplicar = () => {
      guardarParaDesfazer();
      const m = modalidades.find((x) => x.id === id);
      estado.modalidade = id;
      estado.dezenas = m.base;
      // Os números guardados ficam; só os que cabem no volante novo aparecem e entram no sorteio.
      // Assim, voltar para a loteria anterior traz os números de volta.
      const partes = ["Agora a loteria é " + m.nome + ": números de 1 a " + m.volante + ", " + (m.maximo > m.base ? "jogos de " + m.base + " a " + m.maximo + " números" : "jogos de " + m.base + " números") + "."];
      if (estado.jogos.length) {
        partes.push("Os jogos que tinham sido gerados na " + anterior.nome + " foram tirados da tela; continuam guardados em “Jogos salvos”.");
        estado.jogos = [];
        estado.avisos = [];
      }
      const acima = [];
      for (const p of estado.pessoas) {
        const fora = p.numeros.filter((n) => n > m.volante);
        if (fora.length) acima.push((p.nome || "uma pessoa") + " (" + fora.map(dois).join(", ") + ")");
      }
      const fixosFora = estado.fixos.filter((n) => n > m.volante);
      if (fixosFora.length) acima.push("números fixos (" + fixosFora.map(dois).join(", ") + ")");
      if (acima.length) {
        partes.push("Estes números passam de " + m.volante + " e ficam guardados, mas não aparecem nem entram no sorteio da " + m.nome + ": " + acima.join("; ") + ". Se voltar para a " + anterior.nome + ", eles aparecem de novo.");
      }
      recado("loteria", partes.join(" "));
      recado("dezenas", "");
      mudou("trocou a loteria");
      redesenhar('.escolhas[aria-label="Loteria"] [aria-pressed="true"]');
    };
    if (estado.jogos.length) confirmar("Trocar de loteria?", "Os jogos que já foram gerados na " + anterior.nome + " serão tirados da tela. Eles continuam guardados em “Jogos salvos”.", "Trocar", aplicar);
    else aplicar();
  }


  // ---------- volante ----------
  function criarVolante(selecionados, limite, aoMudar, classeFixo) {
    const m = mod();
    const grade = h("div", { class: "volante colunas-" + m.colunas });
    const contador = h("p", { class: "total", "aria-live": "polite" });
    const msg = h("p", { class: "aviso", hidden: true, role: "status" });
    const atualizar = () => {
      contador.textContent = "Marcados: " + selecionados.size + (limite ? " de até " + limite : "");
      if (aoMudar) aoMudar(selecionados);
    };
    for (let n = 1; n <= m.volante; n++) {
      const b = h("button", {
        class: "numero" + (classeFixo ? " fixo-aqui" : ""), type: "button",
        "aria-pressed": selecionados.has(n), "aria-label": "Número " + n,
        onclick: () => {
          msg.hidden = true;
          if (selecionados.has(n)) selecionados.delete(n);
          else if (limite && selecionados.size >= limite) {
            msg.textContent = "Esse jogo já tem " + limite + " números. Tire um pra colocar outro.";
            msg.hidden = false;
            return;
          } else selecionados.add(n);
          b.setAttribute("aria-pressed", String(selecionados.has(n)));
          atualizar();
        },
      }, dois(n));
      grade.append(b);
    }
    atualizar();
    return { grade, contador, msg };
  }

  function editarPessoa(indice) {
    const nova = indice < 0;
    const p = nova ? { nome: "", numeros: [], incluirInteiro: false } : estado.pessoas[indice];
    const nome = h("input", { type: "text", id: "campo-nome", maxlength: "40", value: p.nome, placeholder: "Ex.: Ana, Carlos, Gael" });
    const selecionados = new Set(p.numeros.filter((n) => n <= mod().volante));
    const v = criarVolante(selecionados, mod().maximo, null, false);
    const corpo = [
      h("label", { class: "campo", for: "campo-nome", text: "Nome" }), nome,
      h("p", { class: "mt14", text: "Toque nos números que a pessoa passou:" }),
      v.contador, v.msg, v.grade,
    ];
    const acoes = [];
    if (!nova) {
      acoes.push(h("button", { class: "btn", type: "button", onclick: () => {
        fecharDialogo();
        confirmar("Tirar " + (p.nome || "esta pessoa") + "?", "Os números dessa pessoa saem da lista.", "Tirar", () => {
          guardarParaDesfazer();
          const nomeTirado = p.nome || "A pessoa";
          estado.pessoas.splice(indice, 1);
          mudou("tirou uma pessoa");
          recado("pessoas", nomeTirado + " saiu da lista. Se foi sem querer, use “Voltar o que fiz” lá em cima.");
          redesenhar("#btn-add-pessoa");
        });
      } }, ic("lixo", "Tirar pessoa")));
    }
    acoes.push(h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar"));
    acoes.push(h("button", { class: "btn btn-principal", type: "button", onclick: () => {
      const guardados = nova ? [] : p.numeros.filter((n) => n > mod().volante);
      const numeros = [...selecionados, ...guardados];
      const nomeTxt = nome.value.trim() || "Pessoa " + (nova ? estado.pessoas.length + 1 : indice + 1);
      guardarParaDesfazer();
      if (nova) estado.pessoas.push({ nome: nomeTxt, numeros, incluirInteiro: false });
      else { p.nome = nomeTxt; p.numeros = numeros; }
      mudou(nova ? "adicionou " + nomeTxt : "mudou os números de " + nomeTxt);
      const qtd = numeros.filter((n) => n <= mod().volante).length;
      recado("pessoas", (nova ? nomeTxt + " foi adicionado" : nomeTxt + " foi atualizado") + " com " + plural(qtd, "número", "números") + ".");
      focoPendente = nova ? "#btn-add-pessoa" : '[data-pessoa="' + (nova ? estado.pessoas.length - 1 : indice) + '"]';
      fecharDialogo();
      redesenhar();
    } }, ic("certo", "Pronto")));
    abrirDialogo(nova ? "Adicionar pessoa" : "Números de " + (p.nome || "pessoa"), corpo, acoes);
    setTimeout(() => nome.focus(), 50);
  }

  function editarFixos() {
    const selecionados = new Set(estado.fixos.filter((n) => n <= mod().volante));
    const limite = estado.dezenas - 1;
    const v = criarVolante(selecionados, limite, null, true);
    abrirDialogo("Números fixos", [
      h("p", { text: "Estes números vão aparecer em todos os jogos sorteados. Pode escolher até " + limite + "." }),
      v.contador, v.msg, v.grade,
    ], [
      h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar"),
      h("button", { class: "btn btn-principal", type: "button", onclick: () => {
        guardarParaDesfazer();
        const antesFixos = estado.fixos.filter((n) => n <= mod().volante).join(",");
        estado.fixos = [...selecionados, ...estado.fixos.filter((n) => n > mod().volante)].sort((a, b) => a - b);
        const agoraFixos = [...selecionados].sort((a, b) => a - b);
        if (agoraFixos.join(",") !== antesFixos) {
          mudou("mudou os números fixos");
          recado("fixos", agoraFixos.length
            ? "Números fixos agora: " + agoraFixos.map(dois).join(", ") + ". Eles vão aparecer em todos os jogos sorteados."
            : "Não há mais números fixos.");
        }
        focoPendente = "#btn-fixos";
        fecharDialogo();
        redesenhar();
      } }, ic("certo", "Pronto")),
    ]);
  }

  // ---------- gerar ----------
  function pedidoGerar(extra) {
    return Object.assign({
      modalidade: estado.modalidade,
      dezenas: estado.dezenas,
      quantidade: estado.quantidade,
      pessoas: estado.pessoas.map((p) => Object.assign({}, p, { numeros: p.numeros.filter((n) => n <= mod().volante) })),
      fixos: estado.fixos.filter((n) => n <= mod().volante),
      espalhar: estado.espalhar,
      evitarPopulares: estado.evitarPopulares,
      usarAnteriores: !!estado.usarAnteriores && concluidosDaLoteria().jogos > 0,
    }, extra || {});
  }

  async function gerar(botao) {
    const fazer = async () => {
      if (botao) { botao.disabled = true; botao.textContent = "Misturando…"; }
      try {
        const r = await api("/api/gerar", pedidoGerar());
        guardarParaDesfazer();
        estado.jogos = r.jogos.map((j) => ({ numeros: j.numeros, origem: j.origem, marcado: true, populares: j.populares || [] }));
        estado.avisos = r.avisos || [];
        animarBolas = true;
        mudou("gerou " + estado.jogos.length + " jogos");
        notaJogo = null;
        recado("nota-jogo", "");
        recado("jogos", "Pronto: " + plural(estado.jogos.length, "jogo gerado", "jogos gerados") + " agora, com " + estado.dezenas + " números cada.");
        ir("jogos");
      } catch (e) {
        porRecado("gerar", "Não deu para gerar: " + e.message, "atencao");
      } finally {
        if (botao) { botao.disabled = false; botao.replaceChildren(...ic("dado", "Misturar e gerar")); }
      }
    };
    if (estado.jogos.length) confirmar("Gerar jogos novos?", "Os jogos de agora serão trocados. Os de agora continuam guardados em “Jogos salvos”.", "Gerar novos", fazer);
    else fazer();
  }

  // ---------- ordem crescente (só na exibição; a ordem marcada continua guardada) ----------
  const CHAVE_ORDEM = "sorteio-honesto-ordem-crescente";
  let ordemCrescente = false;
  try { ordemCrescente = localStorage.getItem(CHAVE_ORDEM) === "sim"; } catch (e) { /* fica desligada */ }

  function numerosNaTela(j) {
    return ordemCrescente ? j.numeros.slice().sort((a, b) => a - b) : j.numeros;
  }

  function chaveOrdem() {
    const b = h("button", {
      class: "chave-io", type: "button", role: "switch", id: "chave-ordem", "aria-checked": String(ordemCrescente),
      "aria-label": "Ordem crescente: mostrar os números de cada jogo do menor para o maior",
    });
    const desenhar = () => {
      b.setAttribute("aria-checked", String(ordemCrescente));
      b.replaceChildren(
        h("span", { class: "chave-io-texto", text: "Ordem crescente" }),
        h("span", { class: "chave-io-trilho", "aria-hidden": "true" },
          h("span", { class: "chave-io-lado chave-io-i", text: "I" }),
          h("span", { class: "chave-io-lado chave-io-o", text: "O" }),
          h("span", { class: "chave-io-botao" })));
    };
    b.addEventListener("click", () => {
      ordemCrescente = !ordemCrescente;
      try { localStorage.setItem(CHAVE_ORDEM, ordemCrescente ? "sim" : "nao"); } catch (e) { /* segue */ }
      desenhar();
      // troca só as bolas, sem redesenhar a tela (não mexe na rolagem)
      for (const linha of tela.querySelectorAll(".jogo[data-jogo]")) {
        const j = estado.jogos[Number(linha.dataset.jogo)];
        const bolas = linha.querySelector(".bolas");
        if (!j || !bolas) continue;
        bolas.replaceChildren(...numerosNaTela(j).map((n) => h("span", { class: "bola", text: dois(n) })));
      }
      const tudoJaCrescente = estado.jogos.length > 0 && !estado.jogos.some((j) => j.numeros.some((n, k) => k > 0 && j.numeros[k - 1] > n));
      if (tudoJaCrescente) {
        porRecado("ordem", "Todos os jogos deste bolão já estão em ordem crescente, então nada mudou na tela."
          + (ordemCrescente ? " A ordem crescente está ligada." : " A ordem crescente está desligada."));
      } else {
        porRecado("ordem", ordemCrescente
          ? "Ordem crescente ligada: os números de cada jogo aparecem do menor para o maior."
          : "Ordem crescente desligada: os números voltaram para a ordem em que foram marcados.");
      }
    });
    desenhar();
    return b;
  }

  // ---------- jogos ----------
  function limparNotaJogo() {
    notaJogo = null;
    recado("nota-jogo", "");
    const n = document.querySelector(".nota-jogo");
    if (n) n.remove();
  }

  let jogoDestacado = null;
  let notaJogo = null; // { i, texto, tipo } mostrado logo abaixo do jogo que mudou
  function jogosMarcados() {
    return estado ? estado.jogos.filter((j) => j.marcado) : [];
  }

  function telaJogos() {
    const frag = h("div");
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Seus " + estado.jogos.length + " jogos · " + mod().nome }),
      h("div", { class: "acoes m0" },
        h("button", { class: "btn btn-pequeno", type: "button", onclick: () => ir("montar") }, ic("seta-esq", "Montar")),
        chaveOrdem(),
        h("button", { class: "btn btn-azul", type: "button", id: "btn-salvar", "aria-expanded": "false", "aria-controls": "area-salvar", onclick: salvarManual }, ic("salvar", "SALVAR")))));
    frag.append(h("div", { class: "cartao area-salvar", id: "area-salvar", hidden: true }));

    frag.append(mostrarRecado("jogos"));
    frag.append(mostrarRecado("ordem"));
    for (const a of estado.avisos) frag.append(h("div", { class: "aviso", text: a }));

    if (!estado.jogos.length) {
      frag.append(h("p", { text: "Ainda não há jogos." }),
        h("button", { class: "btn btn-principal", type: "button", onclick: () => ir("montar") }, "Montar os jogos"));
      return frag;
    }

    const resumo = h("span", { class: "total" });
    const atualizarResumo = () => {
      const marc = jogosMarcados();
      const centavos = marc.reduce((s, j) => s + precoInfo(j.numeros.length).centavos, 0);
      resumo.textContent = "Marcados: " + marc.length + (marc.length === 1 ? " jogo · " : " jogos · ") + reais(centavos);
    };

    estado.jogos.forEach((j, i) => {
      const linha = h("div", { class: "jogo" + (j.marcado ? "" : " desmarcado"), dataset: { jogo: i } });
      const chk = h("input", {
        type: "checkbox", checked: j.marcado, "aria-label": "Incluir o jogo " + (i + 1),
        onchange: (ev) => {
          guardarParaDesfazer();
          j.marcado = ev.target.checked;
          linha.classList.toggle("desmarcado", !j.marcado);
          atualizarResumo();
          mudou("marcou ou desmarcou um jogo");
          limparNotaJogo();
          porRecado("jogos", "O jogo " + (i + 1) + (j.marcado ? " vai ser passado para o site." : " ficou desmarcado e não vai ser passado para o site.") + " " + resumo.textContent + ".");
        },
      });
      const bolas = h("div", { class: "bolas" });
      numerosNaTela(j).forEach((n, k) => {
        const b = h("span", { class: "bola" + (animarBolas ? " animar-bola" : ""), text: dois(n) });
        if (animarBolas) b.classList.add("atraso-" + Math.min(12, i * 2 + Math.floor(k / 2)));
        bolas.append(b);
      });
      const meio = h("div", null, bolas);
      if (j.origem) meio.append(h("span", { class: "jogo-origem", text: j.origem }));
      if (j.populares && j.populares.length) {
        meio.append(h("span", { class: "etiqueta-popular", title: j.populares.join("; "), text: "muita gente faz esse tipo de jogo" }));
      }
      const acoes = h("div", { class: "jogo-acoes" },
        h("button", { class: "btn btn-pequeno", type: "button", onclick: () => editarJogo(i) }, ic("lapis", "Mudar")));
      if (!j.origem) {
        acoes.append(h("button", { class: "btn btn-pequeno", type: "button", onclick: (ev) => sortearOutro(i, ev.currentTarget) }, ic("dado", "Outro")));
      }
      linha.append(h("label", { class: "marcar" }, chk), h("span", { class: "jogo-num", text: (i + 1) + "." }), meio, acoes);
      frag.append(linha);
      if (notaJogo && notaJogo.i === i) {
        const nota = mostrarRecado("nota-jogo");
        nota.classList.add("nota-jogo");
        linha.after(nota);
      }
    });
    animarBolas = false;
    if (jogoDestacado !== null) {
      destacar(frag.querySelector('[data-jogo="' + jogoDestacado + '"]'));
      jogoDestacado = null;
      garantirVisivel("recado-nota-jogo");
    }

    atualizarResumo();
    frag.append(h("div", { class: "barra-jogos" }, resumo,
      h("div", { class: "acoes m0" },
        h("button", { class: "btn", type: "button", onclick: () => ir("montar") }, ic("dado", "Gerar de novo")),
        h("button", { class: "btn btn-principal", type: "button", onclick: () => { voltarPara = "jogos"; ir("exportar"); } }, ic("enviar", "Passar pro site")))));
    return frag;
  }

  function editarJogo(i) {
    const j = estado.jogos[i];
    const selecionados = new Set(j.numeros);
    const info = h("p", { class: "subtitulo" });
    const v = criarVolante(selecionados, mod().maximo, (s) => {
      const n = s.size;
      const m = mod();
      if (n < m.base) info.textContent = "Marque pelo menos " + m.base + " números.";
      else info.textContent = n + " números · " + precoInfo(n).preco;
    }, false);
    abrirDialogo("Mudar o jogo " + (i + 1), [
      h("p", { text: "Toque num número para marcar ou desmarcar." }),
      v.contador, info, v.msg, v.grade,
    ], [
      h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar"),
      h("button", { class: "btn btn-principal", type: "button", onclick: () => {
        const m = mod();
        if (selecionados.size < m.base || selecionados.size > m.maximo) {
          v.msg.textContent = "Na " + m.nome + ", cada jogo tem de " + m.base + " a " + m.maximo + " números.";
          v.msg.hidden = false;
          return;
        }
        const novo = [...selecionados]; // na ordem em que foram marcados
        const chaveJogo = (ns) => ns.slice().sort((a, b) => a - b).join(",");
        if (estado.jogos.some((o, k) => k !== i && chaveJogo(o.numeros) === chaveJogo(novo))) {
          v.msg.textContent = "Esse jogo já está na lista. Mude algum número.";
          v.msg.hidden = false;
          return;
        }
        const antes = j.numeros;
        const igual = chaveJogo(antes) === chaveJogo(novo) && antes.join(",") === novo.join(",");
        if (!igual) {
          guardarParaDesfazer();
          j.numeros = novo;
          j.origem = null;
          j.populares = [];
          mudou("mudou o jogo " + (i + 1));
        }
        const saiu = antes.filter((n) => !novo.includes(n)).map(dois);
        const entrou = novo.filter((n) => !antes.includes(n)).map(dois);
        let texto = igual
          ? "O jogo " + (i + 1) + " continua igual."
          : "O jogo " + (i + 1) + " foi mudado" + (saiu.length ? ": saiu " + saiu.join(", ") : "") + (entrou.length ? (saiu.length ? "; entrou " : ": entrou ") + entrou.join(", ") : "") + ".";
        const faltando = estado.fixos.filter((f) => f <= mod().volante && !novo.includes(f));
        if (faltando.length) texto += " Atenção: este jogo ficou sem o número fixo " + faltando.map(dois).join(", ") + ".";
        notaJogo = { i, texto, tipo: faltando.length ? "atencao" : "ok" };
        recado("nota-jogo", texto, notaJogo.tipo);
        if (!igual) recado("jogos", "");
        jogoDestacado = i;
        focoPendente = '[data-jogo="' + i + '"] .jogo-acoes button';
        fecharDialogo();
        redesenhar();
      } }, ic("certo", "Pronto")),
    ]);
  }

  async function sortearOutro(i, botao) {
    botao.disabled = true;
    try {
      const r = await api("/api/gerar", pedidoGerar({
        quantidade: 1,
        pessoas: estado.pessoas.map((p) => Object.assign({}, p, { incluirInteiro: false, numeros: p.numeros.filter((n) => n <= mod().volante) })),
        evitarJogos: estado.jogos.map((j) => j.numeros),
      }));
      if (!r.jogos.length) { porRecado("jogos", "Não achei outro jogo diferente para o jogo " + (i + 1) + ". Ele continua como estava.", "atencao"); return; }
      guardarParaDesfazer();
      estado.jogos[i] = { numeros: r.jogos[0].numeros, origem: null, marcado: estado.jogos[i].marcado, populares: r.jogos[0].populares || [] };
      animarBolas = false;
      mudou("sorteou outro para o jogo " + (i + 1));
      const t = "O jogo " + (i + 1) + " foi sorteado de novo: agora é " + r.jogos[0].numeros.map(dois).join(" ") + ". Os outros jogos continuam iguais.";
      notaJogo = { i, texto: t };
      recado("nota-jogo", t);
      recado("jogos", "");
      jogoDestacado = i;
      redesenhar('[data-jogo="' + i + '"] .jogo-acoes button:last-child');
    } catch (e) {
      porRecado("jogos", e.message, "atencao");
    } finally {
      botao.disabled = false;
    }
  }

  // Salvar abre um quadro na própria página, logo abaixo dos botões (sem janela por cima).
  function salvarManual() {
    const area = $("#area-salvar");
    if (!area) return;
    if (!area.hidden) { area.hidden = true; $("#btn-salvar").setAttribute("aria-expanded", "false"); return; }
    const campo = h("input", { type: "text", id: "campo-salvar", maxlength: "60", value: estado.nome || "", placeholder: "Ex.: Mega da turma" });
    const fechar = () => { area.hidden = true; $("#btn-salvar").setAttribute("aria-expanded", "false"); $("#btn-salvar").focus({ preventScroll: true }); };
    const gravar = async () => {
      estado.nome = campo.value.trim();
      try {
        await api("/api/salvar", { estado, nome: estado.nome, resumo: resumoEstado() });
        status("Salvo por você às " + horaAgora());
        recado("jogos", "Salvo" + (estado.nome ? " com o nome “" + estado.nome + "”" : "") + " às " + horaAgora() + ". Fica guardado para sempre em “Jogos salvos”.");
        area.hidden = true;
        $("#btn-salvar").setAttribute("aria-expanded", "false");
        redesenhar("#btn-salvar");
      } catch (e) {
        status("Não consegui salvar: " + e.message, true);
        porRecado("jogos", "Não consegui salvar: " + e.message, "atencao");
      }
    };
    campo.addEventListener("keydown", (ev) => { if (ev.key === "Enter") { ev.preventDefault(); gravar(); } if (ev.key === "Escape") fechar(); });
    area.replaceChildren(
      h("label", { class: "campo", for: "campo-salvar", text: "Dê um nome, se quiser:" }), campo,
      h("p", { class: "subtitulo mt10", text: "O que você salva fica guardado para sempre em “Jogos salvos”." }),
      h("div", { class: "acoes" },
        h("button", { class: "btn btn-principal", type: "button", onclick: gravar }, ic("salvar", "Salvar")),
        h("button", { class: "btn", type: "button", onclick: fechar }, "Cancelar")));
    area.hidden = false;
    $("#btn-salvar").setAttribute("aria-expanded", "true");
    mostrarInteiro(area);
    campo.focus({ preventScroll: true });
  }

  function resumoEstado() {
    const n = estado.jogos.length;
    return mod().nome + " · " + n + (n === 1 ? " jogo" : " jogos") + " · " + estado.pessoas.length + (estado.pessoas.length === 1 ? " pessoa" : " pessoas");
  }

  // ---------- histórico ----------
  // "atualizado" vem em UTC (toISOString); a tela mostra a hora daqui.
  function isoLocal(isoUtc) {
    const d = new Date(isoUtc);
    if (isNaN(d.getTime())) return String(isoUtc || "").slice(0, 19);
    return d.getFullYear() + "-" + dois(d.getMonth() + 1) + "-" + dois(d.getDate()) + "T" + dois(d.getHours()) + ":" + dois(d.getMinutes()) + ":" + dois(d.getSeconds());
  }

  function descreverQuando(iso) {
    if (!iso || iso.length < 16) return iso || "";
    const hoje = new Date();
    const d = iso.slice(0, 10);
    const hora = iso.slice(11, 16);
    const isoDia = (x) => x.getFullYear() + "-" + dois(x.getMonth() + 1) + "-" + dois(x.getDate());
    const ontem = new Date(hoje.getTime() - 86400000);
    if (d === isoDia(hoje)) return "Hoje " + hora;
    if (d === isoDia(ontem)) return "Ontem " + hora;
    return d.slice(8, 10) + "/" + d.slice(5, 7) + "/" + d.slice(0, 4) + " " + hora;
  }

  function nomeModalidade(id) {
    const m = modalidades.find((x) => x.id === id);
    return m ? m.nome : id;
  }
  function plural(n, um, varios) { return n + " " + (n === 1 ? um : varios); }
  function qtdJogos(n) { return n ? plural(n, "jogo", "jogos") : "ainda sem jogos"; }

  function telaVer() {
    const frag = h("div");
    const titulo = estado.nome ? "“" + estado.nome + "”" : mod().nome;
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Jogo concluído: " + titulo }),
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => { secaoSalvos = "concluidos"; voltarTela("historico"); } }, ic("seta-esq", "Jogos concluídos"))));
    frag.append(h("div", { class: "aviso-calmo" }, icone("certo"),
      h("p", { class: "m0" }, h("strong", null, "Este jogo está concluído e não pode ser mudado. "),
        "Para fazer mudanças, toque em “Começar um jogo novo a partir deste”. O jogo concluído continua guardado do jeito que está.")));
    frag.append(mostrarRecado("ver"));
    if (!estado.jogos.length) {
      frag.append(h("p", { text: "Este jogo concluído não tem jogos gerados." }));
    }
    estado.jogos.forEach((j, i) => {
      const linha = h("div", { class: "jogo" + (j.marcado ? "" : " desmarcado"), dataset: { jogo: i } });
      const bolas = h("div", { class: "bolas" });
      numerosNaTela(j).forEach((n) => bolas.append(h("span", { class: "bola", text: dois(n) })));
      const meio = h("div", null, bolas);
      if (j.origem) meio.append(h("span", { class: "jogo-origem", text: j.origem }));
      if (!j.marcado) meio.append(h("span", { class: "subtitulo m0", text: "desmarcado" }));
      linha.append(h("span", { class: "jogo-num", text: (i + 1) + "." }), meio);
      frag.append(linha);
    });
    frag.append(h("div", { class: "acoes" },
      h("button", { class: "btn btn-principal", type: "button", id: "btn-novo-a-partir", onclick: comecarAPartirDoAberto }, ic("copiar", "Começar um jogo novo a partir deste")),
      jogosMarcados().length ? h("button", { class: "btn btn-azul", type: "button", onclick: () => { voltarPara = "ver"; ir("exportar"); } }, ic("enviar", "Ver para passar")) : null,
      h("button", { class: "btn", type: "button", id: "btn-reabrir-ver", onclick: async (ev) => {
        ev.currentTarget.disabled = true;
        if (await marcarConcluido(false, "ver", "Não consegui voltar o jogo para “em andamento”. Tente de novo daqui a pouco.")) {
          recado("jogos", "Este jogo voltou para “Jogos em andamento” e pode ser mudado de novo.");
          ir(estado.jogos.length ? "jogos" : "montar");
        } else ev.currentTarget.disabled = false;
      } }, ic("desfazer", "Voltar para em andamento")),
      h("button", { class: "btn", type: "button", onclick: () => ir("inicio") }, ic("seta-esq", "Voltar ao início"))));
    frag.append(h("p", { class: "subtitulo", text: "“Voltar para em andamento” só se você finalizou sem querer. Aí o jogo pode ser mudado de novo." }));
    return frag;
  }

  // Abre uma cópia do jogo concluído que está aberto, como jogo novo em andamento.
  async function comecarAPartirDoAberto() {
    try {
      const r = await api("/api/jogos");
      const g = (r.jogos || []).find((x) => x.jogoId === estado.jogoId);
      if (!g) throw new Error("Não achei este jogo na lista.");
      await abrirVersaoDireto(g, g.versoes[0], true);
    } catch (e) {
      porRecado("ver", e.message, "atencao");
    }
  }

  let secaoSalvos = "";

  // ---------- importar de um arquivo .txt ----------
  let importacao = null; // { arquivo, texto, resposta, modalidade, guardado }

  function abrirImportar() {
    importacao = null;
    ir("importar");
  }

  async function conferirImportacao(modalidade) {
    try {
      const corpo = { texto: importacao.texto };
      if (modalidade) corpo.modalidade = modalidade;
      importacao.resposta = await api("/api/importar", corpo);
      importacao.modalidade = modalidade || importacao.resposta.modalidade || null;
      importacao.erro = "";
    } catch (e) {
      importacao.erro = "Não consegui ler o arquivo: " + e.message;
    }
    if (telaAtual === "importar") redesenhar(null);
  }

  function telaImportar() {
    const frag = h("div");
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Importar jogo de um arquivo .txt" }),
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => voltarTela(voltarPara === "importar" ? "inicio" : voltarPara) }, ic("seta-esq", "Voltar"))));
    frag.append(h("p", { text: "Serve para trazer jogos que estão num arquivo de texto, como o arquivo “sorteio-honesto-jogos.txt” que este programa salva: um jogo por linha, com os números separados por espaço." }));
    const campo = h("input", { type: "file", id: "arquivo-importar", accept: ".txt,text/plain", class: "campo-arquivo" });
    campo.addEventListener("change", async () => {
      const f = campo.files && campo.files[0];
      if (!f) return;
      if (f.size > 500000) {
        importacao = { arquivo: f.name, texto: "", resposta: null, erro: "Este arquivo é grande demais para ser uma lista de jogos. Escolha o arquivo .txt dos jogos." };
        redesenhar(null);
        return;
      }
      let texto = "";
      try { texto = await f.text(); } catch (e) { texto = ""; }
      importacao = { arquivo: f.name, texto, resposta: null, modalidade: null, erro: "" };
      await conferirImportacao(null);
    });
    frag.append(h("div", { class: "cartao" },
      h("button", { class: "btn btn-azul", type: "button", id: "btn-escolher-arquivo", onclick: () => campo.click() }, ic("arquivo", importacao ? "Escolher outro arquivo .txt" : "Escolher o arquivo .txt")), campo,
      importacao ? h("p", { class: "subtitulo mt10", text: "Arquivo escolhido: " + importacao.arquivo }) : null));

    if (!importacao) return frag;
    const res = h("div", { class: "resultado-importar", id: "resultado-importar" });
    frag.append(res);
    if (importacao.erro) {
      res.append(h("p", { class: "recado recado-atencao", role: "status" }, ic("alerta", importacao.erro)));
      return frag;
    }
    const r = importacao.resposta;
    if (!r) { res.append(h("p", { class: "carregando", text: "Lendo o arquivo…" })); return frag; }
    const jogos = r.jogos || [];
    const ruins = r.ruins || [];
    const nomeLot = (id) => nomeModalidade(id);

    if (importacao.guardado) {
      res.append(h("p", { class: "recado", role: "status" }, ic("certo", importacao.guardado)));
      return frag;
    }

    if (!importacao.modalidade && jogos.length) {
      const possiveis = (r.possiveis || []).length ? r.possiveis : modalidades.map((m) => m.id);
      res.append(h("div", { class: "aviso-calmo" }, icone("ajuda"),
        h("p", { class: "m0" }, h("strong", null, "De qual loteria são estes jogos? "),
          "Encontrei " + plural(jogos.length, "jogo", "jogos") + ", mas não dá para saber a loteria só pelos números. Toque na loteria certa.")));
      const esc = h("div", { class: "acoes" });
      for (const id of possiveis) esc.append(h("button", { class: "btn", type: "button", onclick: () => conferirImportacao(id) }, nomeLot(id)));
      res.append(esc);
    } else if (!jogos.length) {
      res.append(h("p", { class: "recado recado-atencao", role: "status" }, ic("alerta", "Não encontrei nenhum jogo neste arquivo" + (importacao.modalidade ? " da " + nomeLot(importacao.modalidade) : "") + ". Confira se é o arquivo certo.")));
    } else {
      const tam = r.tamanhos || [];
      const txtTam = tam.length === 1 ? "de " + tam[0] + " números " : "";
      res.append(h("p", { class: "recado", role: "status", id: "resumo-importar" }, ic("certo", "Encontrei " + plural(jogos.length, "jogo", "jogos") + " " + txtTam + "da " + nomeLot(importacao.modalidade) + ".")));
      if ((r.possiveis || []).length > 1 && !importacao.modalidadeEscolhida) {
        const outras = r.possiveis.filter((id) => id !== importacao.modalidade);
        const linha = h("p", { class: "subtitulo" }, "Se estes jogos forem da " + outras.map(nomeLot).join(" ou da ") + ", toque aqui: ");
        for (const id of outras) linha.append(h("button", { class: "btn btn-pequeno", type: "button", onclick: () => { importacao.modalidadeEscolhida = true; conferirImportacao(id); } }, "São da " + nomeLot(id)));
        res.append(linha);
      }
    }

    if (ruins.length) {
      const lista = h("ul", { class: "linhas-ruins" });
      for (const x of ruins) lista.append(h("li", { text: "Linha " + x.linha + ": “" + x.texto + "” — " + x.motivo + "." }));
      res.append(h("div", { class: "aviso" },
        h("p", { class: "m0" }, h("strong", null, plural(ruins.length, "linha não pôde ser lida", "linhas não puderam ser lidas") + ". ")),
        lista,
        jogos.length ? h("p", { class: "m0", text: "Se guardar, só os jogos lidos entram." }) : null));
    }

    if (jogos.length && importacao.modalidade) {
      const lista = h("ol", { class: "lista-importados" });
      jogos.forEach((j) => {
        const bolas = h("div", { class: "bolas" });
        j.numeros.forEach((n) => bolas.append(h("span", { class: "bola", text: dois(n) })));
        lista.append(h("li", null, bolas, j.origem ? h("span", { class: "jogo-origem", text: j.origem }) : null));
      });
      res.append(lista);
      const nomeCampo = h("input", { type: "text", id: "nome-importar", maxlength: "60", value: importacao.nome !== undefined ? importacao.nome : importacao.arquivo.replace(/\.txt$/i, "") });
      nomeCampo.addEventListener("input", () => { importacao.nome = nomeCampo.value; });
      res.append(h("label", { class: "campo mt12", for: "nome-importar", text: "Nome para este jogo, se quiser:" }), nomeCampo);
      res.append(h("p", { class: "subtitulo mt10", text: "O jogo importado entra em “Jogos em andamento” e pode ser mudado. O jogo que estava aberto continua guardado em “Jogos salvos”." }));
      res.append(h("div", { class: "acoes" },
        h("button", { class: "btn btn-principal", type: "button", id: "btn-guardar-importado", onclick: async (ev) => {
          ev.currentTarget.disabled = true;
          try {
            if (pendente) await salvarAutomatico("guardado antes de importar um jogo", true);
            const rr = await api("/api/importar", { texto: importacao.texto, modalidade: importacao.modalidade, guardar: true, nome: nomeCampo.value.trim() });
            guardarParaDesfazer();
            estado = normalizarEstado(rr.estado);
            pendente = false;
            guardarRascunho(true);
            for (const k of Object.keys(recados)) delete recados[k];
            recado("jogos", "Pronto: " + plural(estado.jogos.length, "jogo importado", "jogos importados") + " do arquivo “" + importacao.arquivo + "”. Ficou em “Jogos em andamento”.");
            ir("jogos");
          } catch (e) {
            importacao.erro = "Não consegui guardar: " + e.message;
            redesenhar(null);
          }
        } }, ic("certo", "Guardar como jogo em andamento")),
        h("button", { class: "btn", type: "button", onclick: () => voltarTela(voltarPara === "importar" ? "inicio" : voltarPara) }, "Cancelar")));
    }
    return frag;
  }

  function telaHistorico() {
    const frag = h("div");
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Jogos salvos" }),
      h("div", { class: "acoes m0" },
        h("button", { class: "btn btn-pequeno", type: "button", onclick: () => { voltarPara = "historico"; abrirImportar(); } }, ic("arquivo", "Importar jogo de um arquivo .txt")),
        h("button", { class: "btn btn-pequeno", type: "button", onclick: () => voltarTela(voltarPara === "historico" || voltarPara === "importar" ? "inicio" : voltarPara) }, ic("seta-esq", "Voltar")))));
    frag.append(mostrarRecado("salvos"));
    frag.append(h("div", { class: "aviso-calmo" }, icone("certo"),
      h("p", { class: "m0" }, h("strong", null, "Abrir um jogo não apaga nenhum outro. "),
        "Tudo o que foi feito continua guardado aqui, com todas as versões.")));
    const lista = h("div", null, h("p", { class: "carregando p16", text: "Carregando…" }));
    frag.append(lista);

    const cartaoDe = (g, k, atual) => {
      const aberto = g.jogoId === atual;
      const conc = g.concluido === true;
      const idTitulo = "jogo-salvo-" + k;
      const titulo = g.titulo || "Jogo sem nome";
      const cartao = h("article", { class: "jogo-salvo" + (aberto ? " jogo-aberto" : "") + (conc ? " jogo-concluido" : ""), "aria-labelledby": idTitulo });
      cartao.append(h("div", { class: "jogo-salvo-topo" },
        h("h3", { class: "jogo-salvo-titulo", id: idTitulo, text: titulo }),
        aberto ? h("span", { class: "selo" }, ic("certo", "Aberto agora")) : null,
        conc ? h("span", { class: "selo selo-concluido" }, ic("certo", "Concluído")) : null));
      cartao.append(h("dl", { class: "jogo-salvo-dados" },
        h("div", null, h("dt", { text: "Loteria" }), h("dd", { text: nomeModalidade(g.modalidade) })),
        h("div", null, h("dt", { text: "Jogos" }), h("dd", { text: qtdJogos(g.nJogos) })),
        h("div", null, h("dt", { text: "Última mudança" }), h("dd", { text: descreverQuando(g.ultimo) }))));
      const acoes = h("div", { class: "acoes mt0" });
      if (conc) {
        if (aberto) {
          acoes.append(h("button", { class: "btn", type: "button", onclick: () => ir("ver") }, ic("pasta", "Ver este jogo")));
        } else {
          acoes.append(h("button", { class: "btn", type: "button", onclick: () => abrirVersao(g, g.versoes[0], false) }, ic("pasta", "Ver este jogo")));
        }
        acoes.append(h("button", { class: "btn btn-principal", type: "button", onclick: () => abrirVersao(g, g.versoes[0], true) }, ic("copiar", "Começar um jogo novo a partir deste")));
      } else if (aberto) {
        acoes.append(h("button", { class: "btn btn-principal", type: "button", onclick: () => ir(estado.jogos.length ? "jogos" : "montar") }, ic("seta-dir", "Continuar este jogo")));
      } else {
        acoes.append(h("button", { class: "btn btn-principal", type: "button", onclick: () => abrirVersao(g, g.versoes[0], false) }, ic("pasta", "Abrir este jogo")));
      }
      acoes.append(
        h("button", { class: "btn btn-pequeno", type: "button", dataset: { renomear: g.jogoId }, "aria-expanded": String(renomeando === g.jogoId), onclick: () => {
          renomeando = renomeando === g.jogoId ? null : g.jogoId;
          redesenhar('[data-renomear="' + g.jogoId + '"]');
        } }, ic("lapis", "Mudar o nome")),
        h("button", { class: "btn btn-pequeno btn-perigo-claro", type: "button", dataset: { apagar: g.jogoId }, onclick: () => abrirApagar(g, titulo) }, ic("lixo", "Apagar")));
      cartao.append(acoes);
      if (renomeando === g.jogoId) cartao.append(areaRenomear(g, titulo));

      const antigas = g.versoes.slice(1);
      if (antigas.length) {
        const linha = h("ol", { class: "linha-tempo" });
        for (const v of antigas) {
          const manual = v.tipo === "manual";
          linha.append(h("li", { class: "versao" + (manual ? " versao-manual" : "") },
            h("span", { class: "versao-marca", "aria-hidden": "true" }, icone(manual ? "salvar" : "relogio")),
            h("div", { class: "versao-texto" },
              h("strong", { text: descreverQuando(v.quando) }),
              h("span", { class: "entrada-tipo", text: manual ? "Salvo por você" : "Guardado sozinho" }),
              h("span", { class: "subtitulo m0", text: qtdJogos(v.nJogos) + (v.nome && v.nome !== titulo ? " · “" + v.nome + "”" : "") })),
            h("button", { class: "btn btn-pequeno", type: "button", onclick: () => abrirVersao(g, v, true) }, ic("copiar", "Abrir uma cópia"))));
        }
        cartao.append(h("details", { class: "versoes" },
          h("summary", null, icone("seta"), h("span", { text: "Ver versões anteriores deste jogo (" + antigas.length + ")" })),
          h("p", { class: "subtitulo", text: "Abrir uma versão antiga abre uma CÓPIA dela, como um jogo novo em andamento. Este jogo e todas as versões continuam guardados do jeito que estão." }),
          linha));
      }
      return cartao;
    };

    const desenhar = (jogos, atual) => {
      lista.replaceChildren();
      const andamento = jogos.filter((g) => g.concluido !== true);
      const concluidos = jogos.filter((g) => g.concluido === true);
      const secoes = [
        ["andamento", "Jogos em andamento", andamento, "Jogos que ainda podem ser mudados.", "Nenhum jogo em andamento agora."],
        ["concluidos", "Jogos concluídos", concluidos, "Jogos que você finalizou. Ficam guardados só para ver; dá para começar um jogo novo a partir de qualquer um deles.", "Nenhum jogo concluído ainda. Quando terminar de passar os jogos, toque em “Finalizar e voltar ao início” na tela “Passar os jogos”."],
      ];
      let k = 0;
      for (const [id, titulo, gs, desc, vazio] of secoes) {
        const sec = h("section", { class: "secao-salvos", id: "secao-" + id, "aria-labelledby": "titulo-" + id });
        sec.append(h("h2", { id: "titulo-" + id, tabindex: "-1", text: titulo + " (" + gs.length + ")" }));
        sec.append(h("p", { class: "subtitulo", text: desc }));
        const l = h("div", { class: "lista-jogos" });
        if (!gs.length) l.append(h("div", { class: "cartao" }, h("p", { class: "vazio m0", text: vazio })));
        for (const g of gs) l.append(cartaoDe(g, k++, atual));
        sec.append(l);
        lista.append(sec);
      }
      if (secaoSalvos) {
        const alvo = document.getElementById("titulo-" + secaoSalvos);
        secaoSalvos = "";
        if (alvo) requestAnimationFrame(() => { alvo.scrollIntoView({ block: "start" }); alvo.focus({ preventScroll: true }); });
      }
    };
    api("/api/jogos").then((r) => desenhar(r.jogos || [], r.atual || "")).catch((e) => {
      lista.replaceChildren(h("p", { class: "aviso" }, ic("alerta", e.message)));
    });
    return frag;
  }

  // ---------- renomear e apagar jogo salvo ----------
  let renomeando = null; // jogoId do cartão com o campo de nome aberto

  function areaRenomear(g, titulo) {
    const id = "renomear-" + g.jogoId;
    const campo = h("input", { type: "text", id, maxlength: "60", value: g.titulo || "", "aria-label": "Novo nome para “" + titulo + "”" });
    const msg = h("p", { class: "recado recado-atencao", role: "status", hidden: true });
    const fechar = () => { renomeando = null; redesenhar('[data-renomear="' + g.jogoId + '"]'); };
    const gravar = async () => {
      const nome = campo.value.trim();
      try {
        // se há mudanças do jogo aberto ainda não enviadas, envia antes (para não gravar o nome antigo por cima)
        if (pendente) await salvarAutomatico(resumoPendente);
        const r = await api("/api/renomear", { jogoId: g.jogoId, nome });
        if (r.aberto && estado && estado.jogoId === g.jogoId) {
          estado.nome = nome;
          guardarRascunho(!pendente);
        }
        renomeando = null;
        recado("salvos", "O nome agora é " + (nome ? "“" + nome + "”" : "“Jogo sem nome”") + " (antes: “" + titulo + "”). Os jogos e as versões continuam guardados.");
        focoPendente = '[data-renomear="' + g.jogoId + '"]';
        redesenhar(null);
      } catch (e) {
        msg.hidden = false;
        msg.replaceChildren(...ic("alerta", "Não consegui mudar o nome: " + e.message));
      }
    };
    campo.addEventListener("keydown", (ev) => { if (ev.key === "Enter") { ev.preventDefault(); gravar(); } if (ev.key === "Escape") fechar(); });
    const area = h("div", { class: "area-renomear" },
      h("label", { class: "campo", for: id, text: "Novo nome:" }), campo, msg,
      h("div", { class: "acoes" },
        h("button", { class: "btn btn-principal btn-pequeno", type: "button", onclick: gravar }, ic("certo", "Salvar o nome")),
        h("button", { class: "btn btn-pequeno", type: "button", onclick: fechar }, "Cancelar")));
    setTimeout(() => { campo.focus({ preventScroll: true }); campo.select(); }, 30);
    return area;
  }

  // Controle "deslize para apagar", como o "deslize para desbloquear" do iPhone antigo.
  function deslizeParaApagar(aoConfirmar) {
    const trilho = h("div", { class: "deslize", id: "deslize-apagar" });
    const texto = h("span", { class: "deslize-texto", "aria-hidden": "true", text: "deslize para apagar ›››" });
    const alca = h("button", {
      class: "deslize-alca", type: "button", role: "slider", "aria-label": "Deslize para apagar",
      "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0", "aria-valuetext": "no começo",
    }, icone("seta-dir"));
    trilho.append(texto, alca);
    let inicioX = 0, x = 0, arrastando = false, feito = false, escala = 1;
    const maximo = () => Math.max(1, trilho.clientWidth - alca.offsetWidth - 8);
    const por = (v, animar) => {
      x = Math.max(0, Math.min(maximo(), v));
      alca.classList.toggle("voltando", !!animar);
      texto.classList.toggle("voltando", !!animar);
      alca.style.transform = "translateX(" + x + "px)";
      texto.style.opacity = String(Math.max(0, 1 - x / maximo()));
      const pct = Math.round((x / maximo()) * 100);
      alca.setAttribute("aria-valuenow", String(pct));
      alca.setAttribute("aria-valuetext", pct >= 100 ? "no fim" : pct + "%");
    };
    const concluir = () => {
      if (feito) return;
      feito = true;
      por(maximo(), false);
      trilho.classList.add("deslize-feito");
      texto.textContent = "apagando…";
      texto.style.opacity = "1";
      aoConfirmar();
    };
    alca.addEventListener("pointerdown", (ev) => {
      if (feito) return;
      arrastando = true;
      // com o zoom da página (100% = metade do tamanho), os pixels da tela e os do layout diferem
      escala = trilho.getBoundingClientRect().width / trilho.offsetWidth || 1;
      inicioX = ev.clientX - x * escala;
      alca.setPointerCapture(ev.pointerId);
      ev.preventDefault();
    });
    alca.addEventListener("pointermove", (ev) => {
      if (!arrastando || feito) return;
      por((ev.clientX - inicioX) / escala, false);
    });
    const soltar = () => {
      if (!arrastando || feito) return;
      arrastando = false;
      if (x >= maximo() * 0.92) concluir();
      else por(0, true); // voltou antes do fim: a alça volta ao começo
    };
    alca.addEventListener("pointerup", soltar);
    alca.addEventListener("pointercancel", soltar);
    // teclado: setas movem; Enter ou espaço levam até o fim
    alca.addEventListener("keydown", (ev) => {
      if (feito) return;
      if (ev.key === "ArrowRight") { ev.preventDefault(); por(x + maximo() / 5, false); if (x >= maximo() * 0.99) concluir(); }
      else if (ev.key === "ArrowLeft") { ev.preventDefault(); por(x - maximo() / 5, false); }
      else if (ev.key === "Home") { ev.preventDefault(); por(0, true); }
      else if (ev.key === "Enter" || ev.key === " " || ev.key === "End") { ev.preventDefault(); concluir(); }
    });
    return trilho;
  }

  function abrirApagar(g, titulo) {
    let modo = "deslize";
    const corpo = h("div", { class: "apagar-corpo" });
    const cancelar = h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar");
    const okTexto = h("button", { class: "btn btn-perigo", type: "button", id: "btn-apagar-ok" }, ic("lixo", "OK, apagar"));
    const abas = h("div", { class: "abas-apagar", role: "tablist", "aria-label": "Jeito de confirmar" });
    const aba = (id, rotulo) => h("button", {
      class: "btn btn-pequeno aba-apagar", type: "button", role: "tab", id: "aba-" + id, "aria-controls": "painel-apagar",
      onclick: () => { modo = id; desenhar(); },
    }, rotulo);
    abas.append(aba("deslize", "Deslizar para apagar"), aba("texto", "Escrever APAGAR"));

    const apagar = async () => {
      try {
        if (pendente) await salvarAutomatico(resumoPendente);
        const r = await api("/api/apagar", { jogoId: g.jogoId, confirmar: "APAGAR" });
        fecharDialogo();
        if (r.aberto) {
          // o jogo apagado era o aberto: começa do zero, sem trazer o rascunho dele de volta
          clearTimeout(temporizadorAutosave);
          temporizadorAutosave = null;
          desfazer.length = 0;
          atualizarBotaoDesfazer();
          estado = estadoNovo(estado.modalidade);
          pendente = false;
          guardarRascunho(true);
          for (const k of Object.keys(recados)) delete recados[k];
        }
        await atualizarConcluidos();
        recado("salvos", "“" + titulo + "” foi apagado" + (r.versoes ? ", com " + plural(r.versoes, "versão guardada", "versões guardadas") : "") + ". Os outros jogos salvos continuam guardados.");
        if (telaAtual === "historico") redesenhar(null);
        else ir("historico");
      } catch (e) {
        const m = $("#apagar-erro");
        if (m) { m.hidden = false; m.replaceChildren(...ic("alerta", "Não consegui apagar: " + e.message)); }
      }
    };
    okTexto.addEventListener("click", () => {
      const campo = $("#campo-apagar");
      if (!campo) return;
      if (campo.value.trim().toUpperCase() !== "APAGAR") {
        const m = $("#apagar-erro");
        m.hidden = false;
        m.replaceChildren(...ic("alerta", "Para apagar, escreva APAGAR no campo e depois toque em OK."));
        campo.focus();
        return;
      }
      apagar();
    });

    function desenhar() {
      for (const b of abas.querySelectorAll(".aba-apagar")) {
        const este = b.id === "aba-" + modo;
        b.setAttribute("aria-selected", String(este));
        b.classList.toggle("escolhida", este);
      }
      const painel = h("div", { id: "painel-apagar", role: "tabpanel", "aria-labelledby": "aba-" + modo });
      if (modo === "deslize") {
        painel.append(
          h("p", { text: "Para confirmar, arraste o botão até o fim da barra." }),
          deslizeParaApagar(apagar));
      } else {
        const campo = h("input", { type: "text", id: "campo-apagar", autocomplete: "off", autocapitalize: "characters", spellcheck: "false", "aria-describedby": "apagar-erro" });
        campo.addEventListener("keydown", (ev) => { if (ev.key === "Enter") { ev.preventDefault(); okTexto.click(); } });
        painel.append(
          h("label", { class: "campo", for: "campo-apagar", text: "Para confirmar, escreva APAGAR e toque em OK:" }),
          campo);
        setTimeout(() => campo.focus({ preventScroll: true }), 30);
      }
      corpo.replaceChildren(
        h("p", null, "Você vai apagar ", h("strong", { text: "“" + titulo + "”" }), ", com todas as versões dele. Não dá para desfazer."),
        abas, painel,
        h("p", { class: "recado recado-atencao", id: "apagar-erro", role: "alert", hidden: true }));
      $("#dialogo-acoes").replaceChildren(...(modo === "texto" ? [cancelar, okTexto] : [cancelar]));
    }
    abrirDialogo("Apagar este jogo salvo?", corpo, [cancelar]);
    desenhar();
  }


  function abrirVersao(g, v, copia) {
    const titulo = g.titulo || "Jogo sem nome";
    const corpo = copia
      ? [h("p", null, "Vou abrir uma ", h("strong", null, "cópia"), " da versão de " + descreverQuando(v.quando) + " de “" + titulo + "”."),
         h("p", { text: "Nada é apagado: o jogo “" + titulo + "”, as outras versões e o jogo aberto agora continuam guardados em “Jogos salvos”." })]
      : [h("p", { text: "Vou abrir “" + titulo + "”." }),
         h("p", { text: "Nada é apagado: o jogo aberto agora continua guardado em “Jogos salvos”." })];
    abrirDialogo(copia ? "Abrir uma cópia desta versão?" : "Abrir este jogo?", corpo, [
      h("button", { class: "btn", type: "button", onclick: fecharDialogo }, "Cancelar"),
      h("button", { class: "btn btn-principal", type: "button", onclick: async () => {
        fecharDialogo();
        await abrirVersaoDireto(g, v, copia);
      } }, copia ? ic("copiar", "Abrir a cópia") : ic("pasta", "Abrir")),
    ]);
  }

  async function abrirVersaoDireto(g, v, copia) {
    const titulo = g.titulo || "Jogo sem nome";
    try {
      if (pendente) await salvarAutomatico("guardado antes de abrir outro jogo", true);
      const r = await api("/api/abrir", { id: v.id, copia: !!copia });
      guardarParaDesfazer();
      estado = normalizarEstado(r.estado);
      pendente = false;
      guardarRascunho(true);
      const destino = estado.concluido ? "ver" : (estado.jogos.length ? "jogos" : "montar");
      const chave = destino === "ver" ? "ver" : (destino === "jogos" ? "jogos" : "desfazer");
      recado(chave, copia
        ? "Esta é a cópia" + (g.concluido ? " do jogo concluído “" + titulo + "”" : " da versão de " + descreverQuando(v.quando) + " de “" + titulo + "”") + ", como um jogo novo em andamento. O jogo original e as outras versões continuam guardados."
        : estado.concluido
          ? "Jogo concluído “" + titulo + "” aberto só para ver."
          : "Jogo “" + titulo + "” aberto. Os outros jogos continuam guardados em “Jogos salvos”.");
      ir(destino);
    } catch (err) {
      flutuar(err.message, "alerta");
    }
  }


  // ---------- exportar ----------
  // Texto para copiar e colar no site: só os números.
  function textoDosJogos() {
    return jogosMarcados().map((j) => j.numeros.map(dois).join(" ")).join("\r\n") + "\r\n";
  }

  // Texto do arquivo .txt: os números e, quando o jogo é o de uma pessoa, o nome dela entre parênteses.
  // O programa lê esse nome de volta ao importar; listas só com números continuam funcionando.
  function textoDoArquivo() {
    const linhas = [];
    if (estado.nome) linhas.push("Sorteio Honesto · " + mod().nome + " · " + estado.nome, "");
    for (const j of jogosMarcados()) {
      const nome = j.origem ? String(j.origem).replace(/[()\[\]\r\n]/g, " ").trim() : "";
      linhas.push(j.numeros.map(dois).join(" ") + (nome ? " (" + nome + ")" : ""));
    }
    return linhas.join("\r\n") + "\r\n";
  }

  // Nome de arquivo seguro (Windows, macOS e Linux) a partir do nome do jogo salvo.
  function nomeDeArquivo(nome) {
    let base = String(nome || "").trim().replace(/[<>:"/\\|?*\u0000-\u001f]/g, "-").replace(/^[.\s]+|[.\s]+$/g, "");
    base = Array.from(base).slice(0, 80).join("").replace(/[.\s]+$/g, "");
    if (!base) return "sorteio-honesto-jogos.txt";
    if (/^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(base)) base = "_" + base;
    return base + ".txt";
  }

  // ---------- concluir ----------
  async function marcarConcluido(valor, chave, textoErro) {
    try {
      if (pendente && !(await salvarAutomatico(resumoPendente, true))) throw new Error("sem conexão");
      clearTimeout(temporizadorAutosave);
      temporizadorAutosave = null;
      const r = await api("/api/concluir", { estado, concluido: valor });
      estado = normalizarEstado(r.estado);
      pendente = false;
      guardarRascunho(true);
      status("Tudo salvo automaticamente às " + horaAgora());
      await atualizarConcluidos();
      return true;
    } catch (e) {
      porRecado(chave, textoErro, "atencao");
      return false;
    }
  }

  // Quadro calmo, no fim de "Passar os jogos" e de "Um jogo por vez".
  function quadroFinalizar(chave, tela) {
    const q = h("section", { class: "cartao quadro-finalizar", "aria-labelledby": "titulo-finalizar" });
    if (estado.concluido) {
      q.append(h("h2", { id: "titulo-finalizar" }, ic("certo", "Este jogo está concluído")));
      q.append(h("p", { text: "Ele fica guardado em “Jogos concluídos”, só para ver. Para mudar alguma coisa, comece um jogo novo a partir dele." }));
      q.append(h("div", { class: "acoes" },
        h("button", { class: "btn btn-principal", type: "button", onclick: () => ir("inicio") }, ic("seta-esq", "Voltar ao início")),
        h("button", { class: "btn", type: "button", onclick: () => { voltarPara = tela; secaoSalvos = "concluidos"; ir("historico"); } }, ic("certo", "Ver jogos concluídos")),
        h("button", { class: "btn", type: "button", id: "btn-reabrir", onclick: async (ev) => {
          ev.currentTarget.disabled = true;
          if (await marcarConcluido(false, chave, "Não consegui voltar o jogo para “em andamento”. Tente de novo daqui a pouco.")) {
            recado(tela === "passar" ? "passar" : "exportar", "Pronto, este jogo voltou para “Jogos em andamento” e pode ser mudado de novo.");
            redesenhar(null);
          }
        } }, ic("desfazer", "Voltar para em andamento"))));
    } else {
      q.append(h("h2", { id: "titulo-finalizar", text: "Terminou de passar os jogos?" }));
      q.append(h("p", { text: "Toque em “Finalizar e voltar ao início” quando já tiver passado os jogos. O jogo vai para “Jogos concluídos” e fica guardado lá, só para ver. Na tela inicial ele não aparece mais em “Continuar”." }));
      q.append(h("p", { class: "subtitulo", text: "Nada é apagado. Se finalizar sem querer, dá para voltar o jogo para “em andamento” em “Jogos concluídos”." }));
      q.append(h("div", { class: "acoes" },
        h("button", { class: "btn btn-principal", type: "button", id: "btn-finalizar", onclick: async (ev) => {
          ev.currentTarget.disabled = true;
          guardarParaDesfazer();
          if (await marcarConcluido(true, chave, "Não consegui finalizar o jogo. Ele continua em “Jogos em andamento”. Tente de novo daqui a pouco.")) {
            recado("inicio", "Jogo finalizado" + (estado.nome ? " (“" + estado.nome + "”)" : "") + ". Ele está guardado em “Jogos concluídos”. Se foi sem querer, abra “Jogos concluídos” e toque em “Voltar para em andamento”.");
            ir("inicio");
          } else {
            desfazer.pop();
            atualizarBotaoDesfazer();
            ev.currentTarget.disabled = false;
          }
        } }, ic("certo", "Finalizar e voltar ao início"))));
    }
    q.append(mostrarRecado(chave));
    return q;
  }

  function telaExportar() {
    const frag = h("div");
    const jogos = jogosMarcados();
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Passar os jogos" }),
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => voltarTela(voltarPara === "exportar" ? "inicio" : voltarPara) }, ic("seta-esq", "Voltar"))));
    if (!jogos.length) {
      frag.append(h("p", { text: "Não há jogos marcados." }));
      return frag;
    }
    const centavos = jogos.reduce((s, j) => s + precoInfo(j.numeros.length).centavos, 0);
    frag.append(h("p", { class: "total", text: jogos.length + (jogos.length === 1 ? " jogo marcado · " : " jogos marcados · ") + reais(centavos) }));

    const area = h("textarea", { class: "texto-jogos", readonly: true, rows: "12", "aria-label": "Jogos em texto" });
    area.value = textoDosJogos().replace(/\r\n/g, "\n");
    frag.append(area);

    const acoes = h("div", { class: "acoes" });
    acoes.append(h("button", { class: "btn btn-principal", type: "button", onclick: async () => {
      const texto = textoDosJogos();
      try {
        await navigator.clipboard.writeText(texto);
        porRecado("exportar", "Copiado! Agora é só colar onde quiser (Ctrl+V).");
      } catch (e) {
        area.focus(); area.select();
        let ok = false;
        try { ok = document.execCommand("copy"); } catch (e2) { ok = false; }
        porRecado("exportar", ok ? "Copiado! Agora é só colar onde quiser (Ctrl+V)." : "O texto dos jogos ficou selecionado. Aperte Ctrl+C (no Mac, Command+C) para copiar.", ok ? "ok" : "atencao");
      }
    } }, ic("copiar", "Copiar")));
    acoes.append(h("button", { class: "btn", type: "button", onclick: async () => {
      try {
        const r = await fetch("/api/exportar", {
          method: "POST",
          headers: { "X-Token": token, "Content-Type": "application/json" },
          body: JSON.stringify({ texto: textoDoArquivo(), nome: estado.nome || "" }),
        });
        if (!r.ok) throw new Error("falhou");
        const blob = await r.blob();
        const url = URL.createObjectURL(blob);
        const a = h("a", { href: url, download: nomeDeArquivo(estado.nome) });
        document.body.append(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 5000);
        porRecado("exportar", "Arquivo “" + nomeDeArquivo(estado.nome) + "” salvo na pasta Downloads.");
      } catch (e) {
        porRecado("exportar", "Não consegui salvar o arquivo. Tente “Copiar” ou “Imprimir”.", "atencao");
      }
    } }, ic("arquivo", "Salvar arquivo .txt")));
    acoes.append(h("button", { class: "btn", type: "button", onclick: imprimir }, ic("impressora", "Imprimir")));
    acoes.append(h("button", { class: "btn btn-azul", type: "button", onclick: () => { indicePassar = 0; marcadosPassar = new Set(); ir("passar"); } }, ic("um-por-vez", "Um jogo por vez")));
    frag.append(acoes);
    frag.append(mostrarRecado("exportar"));
    frag.append(quadroFinalizar("fim-exportar", "exportar"));
    frag.append(h("p", { class: "subtitulo", class: "subtitulo mt18", text: "“Um jogo por vez” mostra cada jogo bem grande, para marcar no site ou no volante da lotérica com calma." }));
    return frag;
  }

  function imprimir() {
    const jogos = jogosMarcados();
    const imp = $("#impressao");
    const tabela = h("table");
    jogos.forEach((j, i) => {
      tabela.append(h("tr", null,
        h("td", { class: "caixa" }, h("span")),
        h("td", { text: (i + 1) + "." }),
        h("td", { class: "nums", text: j.numeros.map(dois).join("  ") }),
        h("td", { text: j.origem ? "(" + j.origem + ")" : "" })));
    });
    const centavos = jogos.reduce((s, j) => s + precoInfo(j.numeros.length).centavos, 0);
    imp.replaceChildren(
      h("h1", { text: "Sorteio Honesto · " + mod().nome + (estado.nome ? " · " + estado.nome : "") }),
      tabela,
      h("p", { class: "rodape-imp", text: jogos.length + " jogos · " + reais(centavos) + ". Cada jogo tem a mesma chance de qualquer outro; nada aqui aumenta essa chance." }));
    window.print();
  }

  // ---------- um jogo por vez ----------
  let indicePassar = 0;
  let marcadosPassar = new Set();

  function telaPassar() {
    const jogos = jogosMarcados();
    const frag = h("div", { class: "um-por-vez" });
    if (!jogos.length) {
      frag.append(h("h1", { text: "Um jogo por vez" }), h("p", { text: "Não há jogos marcados." }));
      return frag;
    }
    if (indicePassar >= jogos.length) indicePassar = jogos.length - 1;
    const j = jogos[indicePassar];
    const feito = marcadosPassar.has(indicePassar);
    frag.append(h("h1", { text: "Jogo " + (indicePassar + 1) + " de " + jogos.length }));
    frag.append(h("p", { class: "progresso", text: "Já marcados: " + marcadosPassar.size + " de " + jogos.length + (j.origem ? " · " + j.origem : "") }));
    const bolas = h("div", { class: "bolas" + (feito ? " ja-marcado" : "") });
    j.numeros.forEach((n) => bolas.append(h("span", { class: "bola", text: dois(n) })));
    frag.append(bolas);
    if (feito) frag.append(h("p", { class: "sucesso" }, ic("certo", "Este já foi marcado.")));

    const acoes = h("div", { class: "acoes centro-h" });
    acoes.append(h("button", { class: "btn", type: "button", id: "btn-anterior", disabled: indicePassar === 0, onclick: () => { indicePassar--; redesenhar(indicePassar === 0 ? "#btn-proximo" : "#btn-anterior"); } }, ic("seta-esq", "Anterior")));
    acoes.append(h("button", { type: "button", class: "btn btn-principal largo", onclick: () => {
      marcadosPassar.add(indicePassar);
      if (indicePassar < jogos.length - 1) { indicePassar++; redesenhar("#btn-ja-marquei"); }
      else redesenhar(null);
    } }, ic("certo", "Já marquei")));
    acoes.lastChild.id = "btn-ja-marquei";
    acoes.append(h("button", { class: "btn", type: "button", id: "btn-proximo", disabled: indicePassar >= jogos.length - 1, onclick: () => { indicePassar++; redesenhar(indicePassar >= jogos.length - 1 ? "#btn-anterior" : "#btn-proximo"); } }, ci("Próximo", "seta-dir")));
    frag.append(acoes);
    if (marcadosPassar.size === jogos.length) {
      frag.append(h("p", { class: "sucesso mt20" }, ic("certo", "Todos os jogos foram marcados!")));
    }
    frag.append(h("div", { class: "acoes centro-h" },
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => voltarTela("exportar") }, ic("seta-esq", "Voltar para Passar os jogos"))));
    if (marcadosPassar.size === jogos.length) frag.append(quadroFinalizar("fim-passar", "passar"));
    return frag;
  }

  // ---------- como funciona ----------
  function telaComo() {
    const frag = h("div", { class: "como" });
    frag.append(h("div", { class: "barra-jogos" },
      h("h1", { text: "Como funciona" }),
      h("button", { class: "btn btn-pequeno", type: "button", onclick: () => voltarTela(voltarPara === "como" ? "inicio" : voltarPara) }, ic("seta-esq", "Voltar"))));
    frag.append(h("div", { class: "cartao" },
      h("p", null, "Este programa ", h("strong", null, "não adivinha"), " e ", h("strong", null, "não aumenta"), " a chance de ganhar. Na Mega-Sena, cada jogo de 6 números tem 1 chance em 50.063.860, seja qual for. Ninguém tem segredo; quem vende isso está enganando."),
      h("p", { text: "O que ele faz: junta os números do pessoal, mistura de forma justa usando o sorteio do próprio computador e monta os jogos que você pedir, guardando tudo." }),
      h("p", null, "A opção “evitar jogos que muita gente faz” ", h("strong", null, "não muda a sua chance"), ". Ela só ajuda a, se você ganhar, ter menos gente pra dividir o prêmio."),
      h("p", { text: "De cada R$ 100 apostados, cerca de R$ 44 voltam como prêmio. Jogue pela diversão e só o que não fizer falta." }),
      h("p", { text: "Programa aberto: qualquer um pode ler o código." })));

    frag.append(h("h2", { text: "As chances em cada loteria" }));
    const tab = h("div", { class: "cartao" });
    for (const m of modalidades) {
      tab.append(h("p", null, h("strong", { text: m.nome + ": " }), "volante de 1 a " + m.volante + ", jogo de " + m.base + " a " + m.maximo + " números. Prêmio máximo com " + m.base + " números: " + m.chance + "."));
    }
    tab.append(h("p", { class: "subtitulo", text: "Na Lotofácil, 11, 12 e 13 acertos pagam valor fixo; só 14 e 15 são divididos. Por isso, lá, evitar jogos comuns faz pouca diferença nas faixas menores." }));
    frag.append(tab);

    frag.append(h("h2", { text: "Jogar mais números" }));
    const mega = modalidades.find((m) => m.id === "mega");
    if (mega) {
      const ul = h("ul");
      for (const p of mega.precos.filter((p) => [6, 7, 8, 10, 15, 20].includes(p.dezenas))) {
        ul.append(h("li", { text: p.dezenas + " números: " + p.preco + " · chance da sena " + p.chance }));
      }
      frag.append(h("div", { class: "cartao" },
        h("p", { text: "Um jogo com mais números equivale a vários jogos simples, e custa exatamente o mesmo que eles. O preço por chance é sempre igual:" }), ul));
    }

    frag.append(h("h2", { text: "E os “fechamentos”?" }));
    frag.append(h("div", { class: "cartao" },
      h("p", { text: "Fechamentos organizam vários jogos para garantir um prêmio menor se alguns dos seus números saírem. Mas cada jogo continua com a mesma chance, e o preço por chance não muda. Por isso este programa não vende “fechamento milagroso”. A opção “espalhar os números” só divide os números do pessoal de forma parecida entre os jogos." })));

    frag.append(h("h2", { text: "O sorteio do computador" }));
    frag.append(h("div", { class: "cartao" },
      h("p", { text: "Para misturar os números, o programa usa o sorteio seguro do próprio sistema (Windows, Mac ou Linux), o mesmo tipo usado para proteger senhas. Ele não puxa a mistura para lado nenhum. Mesmo assim, nenhum sorteio muda a chance do jogo: ele só garante que a escolha é justa." })));

    frag.append(h("h2", { text: "Privacidade" }));
    frag.append(h("div", { class: "cartao" },
      h("p", { text: "Tudo fica neste computador. O programa não usa internet, não manda nada para ninguém e guarda os jogos numa pasta só sua." })));
    return frag;
  }

  // ---------- topo, desfazer, fechar ----------
  $("#btn-inicio").addEventListener("click", () => ir("inicio"));
  $("#btn-historico-topo").addEventListener("click", () => { voltarPara = telaAtual; secaoSalvos = ""; ir("historico"); });
  $("#btn-como-topo").addEventListener("click", () => { voltarPara = telaAtual; ir("como"); });
  $("#btn-zoom-topo").addEventListener("click", abrirAcessibilidade);
  aplicarZoom();
  $("#btn-desfazer").addEventListener("click", () => {
    if (!desfazer.length) return;
    estado = desfazer.pop();
    atualizarBotaoDesfazer();
    mudou("voltou o que fez");
    for (const k of Object.keys(recados)) delete recados[k];
    notaJogo = null;
    const destino = telaAtual === "inicio" || telaAtual === "historico" ? (estado.jogos.length ? "jogos" : "montar") : telaAtual;
    recado(destino === "jogos" ? "jogos" : destino === "montar" ? "desfazer" : "inicio", "Pronto, “Voltar o que fiz” desfez a última mudança.");
    if (destino === telaAtual) redesenhar(desfazer.length ? "#btn-desfazer" : null);
    else ir(destino);
  });
  document.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "z" && !dialogo.open) {
      ev.preventDefault();
      $("#btn-desfazer").click();
    }
  });
  $("#btn-fechar").addEventListener("click", () => {
    confirmar("Fechar o programa?", "Tudo o que você fez fica salvo.", "Fechar", async () => {
      fechadoPeloBotao = true;
      try {
        if (temporizadorAutosave || pendente) await salvarAutomatico("antes de fechar", true);
        await api("/api/fechar", {});
      } catch (e) { /* já fechou */ }
      if (foraDoAr.open) foraDoAr.close();
      document.body.replaceChildren(h("main", null,
        h("h1", { text: "Programa fechado." }),
        h("p", { text: "Pode fechar esta janela do navegador. Para usar de novo, abra o Sorteio Honesto pelo atalho." })));
    });
  });

  window.addEventListener("beforeunload", () => {
    if (temporizadorAutosave || pendente) {
      try {
        fetch("/api/estado", { method: "POST", keepalive: true, headers: { "X-Token": token, "Content-Type": "application/json" }, body: JSON.stringify({ estado, resumo: "ao fechar a janela", guardarVersao: true }) });
      } catch (e) { /* nada */ }
    }
  });

  // ---------- o programa ainda está aberto? ----------
  // A cada 3 segundos a tela pergunta ao programa se ele está vivo. Se não responder,
  // a tela inteira é coberta por um aviso grande. Quando o programa volta, a tela volta sozinha.
  const foraDoAr = $("#fora-do-ar");
  let programaOk = true;
  let fechadoPeloBotao = false;
  foraDoAr.addEventListener("cancel", (ev) => ev.preventDefault()); // Esc não fecha o aviso

  async function programaResponde() {
    const ctl = new AbortController();
    const t = setTimeout(() => ctl.abort(), 2500);
    try {
      const r = await fetch("/api/pulso", { headers: { "X-Token": token }, cache: "no-store", signal: ctl.signal });
      return r.ok;
    } catch (e) {
      return false;
    } finally {
      clearTimeout(t);
    }
  }

  function mostrarForaDoAr() {
    if (!programaOk) return;
    programaOk = false;
    clearTimeout(temporizadorAutosave);
    temporizadorAutosave = null;
    guardarRascunho(!pendente);
    if (!foraDoAr.open) foraDoAr.showModal();
    document.title = "Sorteio Honesto: o programa fechou";
  }

  async function voltouAoAr() {
    programaOk = true;
    if (foraDoAr.open) foraDoAr.close();
    document.title = "Sorteio Honesto";
    try {
      if (pendente) {
        // o que estava na tela e não tinha chegado ao programa vai agora
        await salvarAutomatico(resumoPendente || "salvo depois que o programa voltou", true);
        flutuar("O programa voltou. Tudo o que você fez foi salvo.", "certo");
      } else {
        const r = await api("/api/inicio");
        modalidades = r.modalidades;
        concluidosInfo = r.concluidos || {};
        if (r.estado && JSON.stringify(normalizarEstado(r.estado)) !== JSON.stringify(estado)) {
          estado = normalizarEstado(r.estado);
          if (!dialogo.open) ir(telaAtual === "passar" ? "exportar" : telaAtual);
        }
        flutuar("O programa voltou. Pode continuar.", "certo");
      }
    } catch (e) { /* o próximo pulso tenta de novo */ }
  }

  async function vigiar() {
    if (fechadoPeloBotao) return;
    const ok = await programaResponde();
    if (fechadoPeloBotao) return;
    if (!ok) mostrarForaDoAr();
    else if (!programaOk) await voltouAoAr();
    setTimeout(vigiar, 3000);
  }

  // ---------- começar ----------
  async function comecar() {
    try {
      const r = await api("/api/inicio");
      modalidades = r.modalidades;
      estado = r.estado && typeof r.estado === "object" ? normalizarEstado(r.estado) : estadoNovo("mega");
      concluidosInfo = r.concluidos || {};
      if (r.estado) status("Aberto com o que estava salvo");
      ir("inicio");
      oferecerRascunho(r.estado);
      setTimeout(vigiar, 3000);
    } catch (e) {
      tela.replaceChildren(
        h("h1", { text: "Não consegui abrir" }),
        h("p", { text: e.message }),
        h("p", { text: "Feche esta janela e abra o Sorteio Honesto de novo pelo atalho." }));
    }
  }
  // Se o navegador guardou mudanças que o programa não chegou a receber (por exemplo, o
  // programa fechou no meio), pergunta se quer continuar de onde parou.
  let rascunhoPendente = null;
  function oferecerRascunho(doPrograma) {
    const r = lerRascunho();
    if (!r || r.salvo || !r.estado || typeof r.estado !== "object") return;
    const rascunho = normalizarEstado(r.estado);
    const doProg = doPrograma ? normalizarEstado(doPrograma) : null;
    if (doProg && JSON.stringify(doProg) === JSON.stringify(rascunho)) { guardarRascunho(true); return; }
    if (doProg && String(doProg.atualizado || "") >= String(rascunho.atualizado || "")) return;
    rascunhoPendente = { rascunho, doProg };
    if (telaAtual === "inicio") redesenhar();
  }
  function quadroRascunho() {
    if (!rascunhoPendente) return null;
    const { rascunho, doProg } = rascunhoPendente;
    const quando = rascunho.atualizado ? descreverQuando(isoLocal(rascunho.atualizado)) : "";
    return h("div", { class: "aviso-calmo quadro-rascunho", role: "region", "aria-label": "Continuar de onde parou?" }, icone("relogio"),
      h("div", null,
        h("p", { class: "m0" }, h("strong", null, "Continuar de onde parou? "),
          "Achei mudanças feitas" + (quando ? " (" + quando + ")" : "") + " que ainda não tinham sido salvas no programa."),
        h("p", { class: "mt10" }, "Se escolher continuar, elas voltam para a tela. O que estava salvo antes continua guardado em “Jogos salvos”."),
        h("div", { class: "acoes" },
          h("button", { class: "btn btn-principal", type: "button", onclick: async () => {
            rascunhoPendente = null;
            if (doProg) await salvarAutomatico("guardado antes de recuperar o rascunho", true);
            estado = rascunho;
            await salvarAutomatico("recuperado do navegador", true);
            const destino = estado.jogos.length ? "jogos" : "montar";
            recado(destino === "jogos" ? "jogos" : "desfazer", "Pronto, voltamos de onde você parou.");
            ir(destino);
          } }, ic("certo", "Sim, continuar de onde parei")),
          h("button", { class: "btn", type: "button", onclick: () => {
            rascunhoPendente = null;
            try { localStorage.removeItem(CHAVE_RASCUNHO); } catch (e) { /* nada */ }
            recado("inicio", "Certo, ficou o que estava salvo no programa.");
            redesenhar();
          } }, "Não, usar o que estava salvo"))));
  }

  // ícones dos botões do topo
  $("#btn-desfazer").replaceChildren(...ic("desfazer", "Voltar o que fiz"));
  $("#btn-historico-topo").replaceChildren(...ic("pasta", "Jogos salvos"));
  $("#btn-como-topo").replaceChildren(...ic("ajuda", "Como funciona"));
  $("#btn-fechar").replaceChildren(...ic("desligar", "Fechar o programa"));
  $("#fora-do-ar-icone").replaceChildren(icone("alerta"));

  comecar();
})();
