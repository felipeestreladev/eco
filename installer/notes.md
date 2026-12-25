## Baixar

| Aparelho | Arquivo |
|---|---|
| **Windows 10 ou 11** | [EcoSetup.exe](https://github.com/felipeestreladev/eco/releases/latest/download/EcoSetup.exe) |
| **Android 8 ou mais novo** (controle remoto) | [EcoControle.apk](https://github.com/felipeestreladev/eco/releases/latest/download/EcoControle.apk) |
| **Linux com Docker** (computador da caixa) | `curl -fsSL https://github.com/felipeestreladev/eco/releases/latest/download/install.sh \| sh` |

Atualizando da 1.2.0? Só o programa do Windows mudou: abra o `EcoSetup.exe` novo por cima. Suas opções ficam. De uma versão mais antiga, rode também o comando no servidor.

## Novidades

- **O som volta sozinho:** se a captura do Windows parar ou o som deixar de chegar na caixa, o Eco percebe e religa o envio. Antes, às vezes era preciso mexer no atraso para voltar.
- **Registro:** cada religada por falha fica anotada, com hora e motivo, em `%APPDATA%\Eco\eco.log`.

## Bom saber

- O instalador e o APK não vêm de loja. No Windows, se aparecer o aviso, clique em **Mais informações** e **Executar assim mesmo**. No Android, permita a instalação por essa fonte.
- Funciona só na rede local, sem senha e sem criptografia. No Wi-Fi o som ainda pode picotar.

Passo a passo completo no [README](https://github.com/felipeestreladev/eco#instalar).
