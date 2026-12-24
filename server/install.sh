#!/bin/sh
# Instala ou atualiza o servidor do Eco neste computador (Linux com Docker).
# Uso:  curl -fsSL https://github.com/felipeestreladev/eco/releases/latest/download/install.sh | sh
set -eu

DIR="${ECO_DIR:-$HOME/eco}"
SRC="https://github.com/felipeestreladev/eco/archive/refs/heads/main.tar.gz"

fail() { echo "Erro: $1" >&2; exit 1; }

command -v docker >/dev/null 2>&1 || fail "o Docker não está instalado (https://docs.docker.com/engine/install/)."
docker compose version >/dev/null 2>&1 || fail "falta o 'docker compose'."
docker info >/dev/null 2>&1 || fail "sem permissão para usar o Docker. Entre no grupo 'docker' ou rode com sudo."
[ -d /dev/snd ] || fail "nenhuma placa de som encontrada (/dev/snd)."

echo "Baixando o servidor em $DIR ..."
mkdir -p "$DIR"
curl -fsSL "$SRC" | tar -xz -C "$DIR" --strip-components=2 eco-main/server

# The "audio" group number changes between distributions.
GID_AUDIO="$(getent group audio | cut -d: -f3 || true)"
[ -n "$GID_AUDIO" ] && sed -i "s/- \"29\"/- \"$GID_AUDIO\"/" "$DIR/compose.yaml"

echo "Construindo e ligando (a primeira vez demora alguns minutos) ..."
cd "$DIR"
docker compose up -d --build

IP="$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p')"
echo
echo "Pronto. Abra http://${IP:-IP-DESTE-COMPUTADOR}:8090 e clique em 'Tocar teste'."
echo "No Windows, use este endereço no Eco: ${IP:-IP-DESTE-COMPUTADOR}"
echo "Para remover: cd $DIR && docker compose down"
