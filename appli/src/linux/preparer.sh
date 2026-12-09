# Prépare la distribution « Aria-Atrium » : un compte sans privilège pour l'agent, les disques de Windows et le
# lancement de ses programmes coupés, puis les outils. Lancé en root par l'appli ; relançable sans danger.
set -eu

# Aucun disque de Windows monté, aucun programme Windows lançable, pas de service en fond.
cat > /etc/wsl.conf <<'CONF'
[automount]
enabled = false
mountFsTab = false

[interop]
enabled = false
appendWindowsPath = false

[boot]
systemd = false

[user]
default = atrium
CONF

# Le compte de l'agent : sans sudo, sans mot de passe.
if ! id atrium >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash atrium
fi
install -d -o atrium -g atrium -m 750 /home/atrium
# Les dossiers des conversations : leur parent est à root.
install -d -o root -g root -m 755 /travail

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get -y -q upgrade
apt-get install -y -q --no-install-recommends python3 python3-pip python3-venv git ca-certificates procps
apt-get clean
