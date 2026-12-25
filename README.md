<p align="center">
  <img src="docs/og.png" alt="Eco: o som do seu PC na caixa do outro cômodo, com controle remoto no celular" width="100%">
</p>

<h1 align="center">A caixa de som está lá. O som está aqui no PC.</h1>

<p align="center">
  Plugue a caixa em um <b>computador com Linux</b>, mande o som do <b>Windows</b> pela sua rede<br>
  e controle tudo pelo <b>celular</b>. Sem driver, sem nuvem, sem conta.
</p>

<p align="center">
  <a href="../../releases/latest/download/EcoSetup.exe"><img src="docs/baixar-windows.svg" alt="Baixar o Eco para Windows" height="60"></a>
  <a href="../../releases/latest/download/EcoControle.apk"><img src="docs/baixar-android.svg" alt="Baixar o controle remoto para Android" height="60"></a>
  <a href="#1-servidor-computador-da-caixa-linux"><img src="docs/baixar-linux.svg" alt="Instalar o servidor no Linux" height="60"></a>
</p>

<p align="center">
  <a href="https://felipeestreladev.github.io/eco/"><b>Ver o site</b></a> &nbsp;·&nbsp; <a href="#instalar"><b>Como instalar</b></a> &nbsp;·&nbsp; <a href="../../releases"><b>Todas as versões</b></a>
</p>

https://github.com/user-attachments/assets/e88e175c-41a3-4f44-9ed4-9bc016865664

---

## Como funciona

<p align="center"><img src="docs/passos.png" alt="O PC com Windows envia o som para o computador da caixa, e o celular controla o volume" width="100%"></p>

| 1. Ligue a caixa | 2. Abra o Eco | 3. Dê o play |
|---|---|---|
| Na saída de áudio do computador Linux, com o servidor rodando. | No Windows, adicione o servidor e ligue **Enviar som**. | Tudo que o PC tocaria sai na caixa, e o PC fica mudo. |

## No PC

<table>
<tr>
<td width="33%"><img src="docs/app.png" alt="Eco no Windows: tocando, com volume"></td>
<td width="33%"><img src="docs/opcoes.png" alt="Opções do Eco: enviar som, atraso, servidores"></td>
<td width="33%"><img src="docs/servidor.png" alt="Página do servidor, aberta no navegador"></td>
</tr>
<tr><td align="center"><b>Eco no Windows</b></td><td align="center"><b>Opções</b></td><td align="center"><b>No navegador</b></td></tr>
</table>

## No celular

O **Eco Controle** é um controle remoto: não toca som no celular, só comanda a caixa.

<table>
<tr>
<td width="33%"><img src="docs/controle.png" alt="Eco Controle: volume, mudo e teste"></td>
<td width="33%"><img src="docs/controle-mudo.png" alt="Eco Controle com a caixa no mudo"></td>
<td width="33%"><img src="docs/controle-servidores.png" alt="Lista de servidores com nome no Eco Controle"></td>
</tr>
<tr><td align="center"><b>Volume</b></td><td align="center"><b>Mudo</b></td><td align="center"><b>Várias caixas</b></td></tr>
</table>

## O que ele faz

| | |
|---|---|
| 🔈 **Sem driver** | Captura o som do Windows e silencia os alto-falantes enquanto envia. Ao parar, volta como estava. |
| 📱 **Controle no celular** | Volume, mudo e teste no Android, também pelos botões de volume do aparelho. |
| 🏠 **Várias caixas** | Dê nome a cada servidor e troque entre eles, no PC e no celular. |
| 🔁 **Lembra de você** | O último servidor fica salvo e reconecta sozinho ao abrir. |
| 🚀 **Liga sozinho** | O Eco pode iniciar com o Windows, e o servidor volta quando o Linux reinicia. |
| 🪶 **Leve** | Servidor com menos de 1 MB de RAM. No PC, poucos MB em segundo plano. |
| ⏱️ **Atraso à escolha** | Auto, 30, 60 ou 140 ms de buffer. |

## Instalar

| Onde | O que instalar | Para quê |
|---|---|---|
| Computador da caixa (Linux) | **Servidor**, com um comando | Recebe o som e toca |
| Seu PC (Windows 10 ou 11) | **[EcoSetup.exe](../../releases/latest/download/EcoSetup.exe)** | Envia o som |
| Celular (Android 8 ou mais novo) | **[EcoControle.apk](../../releases/latest/download/EcoControle.apk)**, opcional | Controla a caixa |

Comece pelo servidor. Todos precisam estar na **mesma rede**.

### 1. Servidor (computador da caixa, Linux)

Precisa de [Docker](https://docs.docker.com/engine/install/) com `docker compose` e de uma placa de som.

```bash
curl -fsSL https://github.com/felipeestreladev/eco/releases/latest/download/install.sh | sh
```

No fim ele mostra o endereço, algo como `http://192.168.1.50:8090`, e diz se vai ligar junto com o computador.
Abra o endereço no navegador e clique em **Tocar teste**.

<details>
<summary>Prefiro fazer na mão</summary>

```bash
git clone https://github.com/felipeestreladev/eco.git
cd eco/server
docker compose up -d --build
sudo systemctl enable docker   # para voltar sozinho quando reiniciar
```
</details>

<details>
<summary>Atualizar, remover e resolver problemas</summary>

- **Atualizar:** rode o mesmo comando de novo.
- **Remover:** `cd ~/eco && docker compose down`
- **Sem som no teste:** veja as placas com `aplay -l` e ajuste `DEVICE` e `MIXER` em `~/eco/compose.yaml`.
  Depois, `docker compose up -d`. Confira também o conector (o verde é a saída).
- **Endereço mudando:** fixe o IP desse computador no roteador.
</details>

### 2. Eco (Windows 10 ou 11)

1. Baixe o **[EcoSetup.exe](../../releases/latest/download/EcoSetup.exe)** e abra. Não pede administrador.
   Se o Windows avisar que o programa é desconhecido, clique em **Mais informações** e **Executar assim mesmo**.
2. No Eco, em **Servidores**, adicione o IP do servidor e dê um nome.
3. Ligue **Enviar som** e dê o play em qualquer coisa.

<details>
<summary>Parar, trocar de caixa, desinstalar</summary>

- **Parar:** desligue **Enviar som**. O PC volta a tocar normalmente.
- **Trocar de caixa:** clique em outro servidor da lista.
- **Atraso:** comece no **Auto**. Se cortar muito, experimente **140 ms**.
- **Desinstalar:** em Configurações do Windows, Aplicativos, procure **Eco**.
- **Sem instalar:** o [eco.exe](../../releases/latest/download/eco.exe) sozinho também funciona.
</details>

### 3. Eco Controle (Android, opcional)

1. No celular, baixe o **[EcoControle.apk](../../releases/latest/download/EcoControle.apk)** e abra.
   O Android pede para permitir a instalação por essa fonte, porque o app não está na Play Store.
2. Com o celular no **Wi-Fi de casa**, abra o app. Ele procura o servidor sozinho; se não achar, digite o IP.
3. Pronto. Da próxima vez ele já abre conectado.

## Leia antes de usar

- **Só na rede local.** PC, servidor e celular precisam estar na mesma rede.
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
android/ controle remoto (Kotlin e WebView, sem bibliotecas)
docs/    o site
```

- Nova versão: crie uma tag `vX.Y.Z` e o GitHub compila o app do Windows, testa o instalador e publica. O APK é assinado e anexado depois, à mão.
- Compilar o app: `cd app && cargo build --release`
- Compilar o controle: `cd android && ./gradlew assembleRelease` (ou `build.ps1`). Sem `keystore.properties`, usa a chave de depuração.
- Portas: `4010/udp` (áudio) e `8090/tcp` (controle). O app usa `127.0.0.1:47810` pra própria janela.
- O pacote de áudio segue o formato do [Scream](https://github.com/duncanthrax/scream): 5 bytes de cabeçalho e PCM.
  O quinto byte leva o buffer pedido, em ms (0 é automático).
