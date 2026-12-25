#!/bin/sh
# Instala ou atualiza o servidor do Eco neste computador (Linux com Docker).
# Uso:  curl -fsSL https://github.com/felipeestreladev/eco/releases/latest/download/install.sh | sh
set -eu

DIR="${ECO_DIR:-$HOME/eco}"
SRC="https://github.com/felipeestreladev/eco/archive/refs/heads/main.tar.gz"

fail() { echo "Erro: $1" >&2; exit 1; }

# Another program could be the one answering on this port, so the content is checked too.
answers() { curl -fsS -m 2 --noproxy '*' http://127.0.0.1:8090/api/status 2>/dev/null | grep -q '"playing"'; }

# Only "enabled" survives a reboot: "enabled-runtime" does not, and docker.socket alone
# starts Docker when somebody uses it, not at boot.
enabled() { [ "$(systemctl "$@" 2>/dev/null)" = enabled ]; }

# Succeeds if Docker starts at boot; otherwise FIX is the command that solves it, if known.
starts_at_boot() {
  FIX=""
  [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1 || return 1
  SUDO="sudo "
  [ "$(id -u)" != 0 ] || SUDO=""
  case "$(docker info --format '{{.DockerRootDir}} {{.SecurityOptions}}' 2>/dev/null)" in
    *name=rootless*)
      FIX="systemctl --user enable docker && ${SUDO}loginctl enable-linger $(id -un)"
      enabled --user is-enabled docker.service &&
        [ "$(loginctl show-user "$(id -un)" --property=Linger 2>/dev/null)" = "Linger=yes" ]
      return ;;
    /var/snap/docker/*)
      FIX="${SUDO}snap start --enable docker"
      enabled is-enabled snap.docker.dockerd.service
      return ;;
  esac
  ! enabled is-enabled docker.service || return 0
  systemctl cat docker.service >/dev/null 2>&1 || return 1
  FIX="${SUDO}systemctl enable docker"
  echo "O Docker não liga junto com o sistema. Ativando (pode pedir a sua senha) ..."
  # sudo asks for the password on the terminal; stdin is this script when it comes from curl.
  $FIX </dev/null || true
  enabled is-enabled docker.service
}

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

echo "Conferindo se o servidor responde ..."
TRIES=0
until answers; do
  TRIES=$((TRIES + 1))
  if [ "$TRIES" -ge 20 ]; then
    docker compose logs --tail 20 >&2 || true
    fail "o servidor não respondeu em http://127.0.0.1:8090. As últimas mensagens dele estão acima."
  fi
  sleep 1
done

if starts_at_boot; then
  BOOT="O servidor liga sozinho junto com este computador."
elif [ -n "$FIX" ]; then
  BOOT="Atenção: depois de reiniciar, o servidor NÃO volta sozinho. Para resolver, rode uma vez:
  $FIX"
else
  BOOT="Atenção: não consegui confirmar se o Docker liga junto com este sistema. Se não ligar, o servidor não volta sozinho."
fi

IP="$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p')"
echo
echo "Pronto. Abra http://${IP:-IP-DESTE-COMPUTADOR}:8090 e clique em 'Tocar teste'."
echo "No Windows, use este endereço no Eco: ${IP:-IP-DESTE-COMPUTADOR}"
echo "$BOOT"
echo "Para remover: cd $DIR && docker compose down"
