# Referme le Linux autour d'un programme de l'agent. Lancé en root dans ses propres montages et processus :
#   sh -c <ce script> sh <dossier de la conversation> <programme> [arguments...]
set -eu
dossier=$1
shift

cacher() {
    if [ -d "$1" ]; then mount -t tmpfs -o mode=000,size=4k tmpfs "$1"; fi
}

# La prise d'interopérabilité de WSL (programmes Windows) et celles de WSLg : écran, presse-papiers et micro de Windows.
cacher /run/WSL
cacher /mnt/wslg
cacher /run/user
# Le dossier partagé entre les distributions ; seule la résolution des noms en est gardée.
noms=$(cat /etc/resolv.conf 2>/dev/null || true)
if [ -d /mnt/wsl ]; then
    mount -t tmpfs -o mode=755,size=64k tmpfs /mnt/wsl
    printf '%s\n' "$noms" > /mnt/wsl/resolv.conf
fi
# /tmp et /dev/shm propres à ce programme (dont /tmp/.X11-unix).
mount -t tmpfs -o mode=1777 tmpfs /tmp
mount -t tmpfs -o mode=1777 tmpfs /dev/shm

# Seul le dossier de cette conversation reste visible. Son parent est à root : l'agent ne peut pas y poser de lien.
install -d -o pilote -g pilote -m 750 "$dossier"
mkdir /tmp/garde
mount --bind "$dossier" /tmp/garde
mount -t tmpfs -o mode=755,size=64k tmpfs "$(dirname "$dossier")"
mkdir "$dossier"
mount --bind /tmp/garde "$dossier"
umount /tmp/garde
rmdir /tmp/garde
cd "$dossier"

# `--pdeathsig` est reposé : changer de compte l'efface, et le programme survivrait à l'arrêt de `unshare`.
exec setpriv --reuid=pilote --regid=pilote --init-groups --inh-caps=-all --pdeathsig KILL -- \
    env -i HOME=/home/pilote USER=pilote PATH=/usr/local/bin:/usr/bin:/bin LANG=C.UTF-8 "$@"
