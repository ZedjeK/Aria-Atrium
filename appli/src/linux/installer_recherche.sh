# Installe SearXNG dans /opt/searxng, à root : l'agent peut le lancer par ses outils, jamais le modifier.
# Lancé en root par l'appli, qui remplace les deux repères ; relançable sans danger.
set -eu
commit=@COMMIT@
cible=/opt/searxng

rm -rf "$cible"
install -d -m 755 "$cible" "$cible/src"
cd "$cible/src"
# Le commit figé : git vérifie que ce qui arrive est bien lui.
git init -q
git fetch -q --depth 1 https://github.com/searxng/searxng "$commit"
git -c advice.detachedHead=false checkout -q FETCH_HEAD
[ "$(git rev-parse HEAD)" = "$commit" ]

cat > "$cible/paquets.txt" <<'FIN'
@PAQUETS@
FIN
python3 -m venv "$cible/venv"
"$cible/venv/bin/pip" install --quiet --no-cache-dir --require-hashes --no-deps --only-binary=:all: -r "$cible/paquets.txt"
"$cible/venv/bin/pip" check

# La version est écrite une fois : sans elle, SearXNG interrogerait git à chaque recherche.
"$cible/venv/bin/python" -m searx.version freeze
rm -rf .git

cat > "$cible/settings.yml" <<YML
use_default_settings: true
general:
  enable_metrics: false
search:
  formats:
    - json
server:
  secret_key: "$(python3 -c 'import secrets; print(secrets.token_hex(32))')"
YML
chmod -R go-w "$cible"
echo "$commit" > "$cible/version"
