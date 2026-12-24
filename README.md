<p align="center">
  <img src="docs/og.png" alt="Eco: o som do seu PC na caixa do outro cômodo" width="100%">
</p>

<h1 align="center">A caixa de som está lá. O som está aqui no PC.</h1>

<p align="center">
  Plugue a caixa em um <b>computador com Linux</b> e mande o som do <b>Windows</b> pra ela pela sua rede.<br>
  Feito em Rust, sem driver, sem nuvem, sem conta.
</p>

<p align="center">
  <a href="https://felipeestreladev.github.io/eco/"><b>🌐 Ver o site</b></a> &nbsp;·&nbsp; <a href="../../releases/latest"><b>⬇️ Baixar o Eco</b></a>
</p>

---

## Como funciona

| 1. Ligue a caixa | 2. Abra o Eco | 3. Dê o play |
|---|---|---|
| Na saída de áudio do computador Linux, com o servidor rodando. | No Windows, informe o endereço do servidor e ligue **Enviar som**. | Tudo que o PC tocaria sai na caixa, e o PC fica mudo. |

<table>
<tr>
<td width="33%"><img src="docs/app.png" alt="Eco no Windows: tocando, com volume"></td>
<td width="33%"><img src="docs/opcoes.png" alt="Opções do Eco: enviar som, atraso, iniciar com o Windows"></td>
<td width="33%"><img src="docs/servidor.png" alt="Página do servidor, aberta no navegador"></td>
</tr>
<tr><td align="center">No PC</td><td align="center">Opções</td><td align="center">No navegador</td></tr>
</table>

## O que ele faz

| | |
|---|---|
| 🔈 **Sem driver** | Captura o som do Windows e silencia os alto-falantes enquanto envia. Ao parar, volta como estava. |
| 🪶 **Leve** | Servidor com menos de 1 MB de RAM. No PC, poucos MB em segundo plano. |
| 🎚️ **Controle remoto** | Volume, mudo e som de teste, no app ou pelo navegador. |
| ⏱️ **Atraso à escolha** | Auto, 30, 60 ou 140 ms de buffer. |
| 🚀 **Liga sozinho** | Pode iniciar com o Windows, em segundo plano, com ou sem ícone na bandeja. |

## Instalar

### No computador da caixa (Linux com Docker)

```bash
git clone https://github.com/felipeestreladev/eco.git
cd eco/server
docker compose up -d --build
```

Abra `http://IP-DO-SERVIDOR:8090` e clique em **Tocar teste**. Se não sair som, confira a placa com `aplay -l`
e ajuste `DEVICE` e `MIXER` no [`compose.yaml`](server/compose.yaml).

### No Windows (10 ou 11)

1. Baixe o **[eco.exe](../../releases/latest/download/eco.exe)** e abra. Não tem instalador.
2. Em **Endereço do servidor**, digite o IP do computador da caixa.
3. Ligue **Enviar som**.

O programa não é assinado: se o Windows avisar, clique em **Mais informações** e **Executar assim mesmo**.
Ele usa o WebView2, que já vem no Windows 11.

## Leia antes de usar

- **Só na rede local.** Use o mesmo roteador nos dois computadores.
- **Sem senha e sem criptografia.** Quem estiver na sua rede pode tocar som na caixa e mexer no volume. Não use em rede pública.
- **O atraso depende da rede.** O valor escolhido é só o buffer; captura e rede somam mais. No Wi-Fi em que foi testado,
  houve cortes em todas as opções: num minuto, cerca de 20 com 30 ou 60 ms e 9 com 140 ms. Com cabo de rede dá pra esperar menos, mas isso ainda não foi medido.
- **Vídeo e jogo:** com atraso alto, a boca sai fora de sincronia. Pra música não faz diferença.
- **Não aparece como dispositivo** na lista de saídas do Windows. Se quiser isso, instale o
  [VB-CABLE](https://vb-audio.com/Cable/), escolha **CABLE Input** como saída e o Eco captura dele sozinho (não testado).
- **Tailscale no servidor:** se ele não responder na rede local, veja se está aceitando uma rota para a própria rede
  (`tailscale set --accept-routes=false`).

## Para quem programa

```
app/     programa do Windows: captura (WASAPI), bandeja e janela (WebView2)
server/  receptor no Linux: UDP → ALSA, e a página de controle
docs/    este site
```

- Compilar o app: `cd app && cargo build --release`
- Portas: `4010/udp` (áudio) e `8090/tcp` (controle). O app usa `127.0.0.1:47810` pra própria janela.
- O pacote de áudio segue o formato do [Scream](https://github.com/duncanthrax/scream): 5 bytes de cabeçalho e PCM.
  O quinto byte leva o buffer pedido, em ms (0 é automático).
