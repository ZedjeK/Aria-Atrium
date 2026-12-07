"""Lit le texte d'une page web, depuis Internet seulement : ni ce PC, ni le réseau local.

Lancé par Aria Pilote dans le Linux isolé : `python -I -c <ce script> <adresse> <premier caractère>`.
"""

import ipaddress
import socket
import sys
from urllib.parse import urljoin, urlsplit

sys.path.insert(0, "/opt/searxng/src")

from curl_cffi import CurlOpt, requests  # noqa: E402
from lxml import html  # noqa: E402

OCTETS_MAX = 3 * 1024 * 1024
MORCEAU = 8_000
SAUTS_MAX = 5


def adresse_publique(url):
    """Le nom et le port de l'adresse, et une de ses IP, si toutes sont sur Internet."""
    morceaux = urlsplit(url)
    if morceaux.scheme not in ("http", "https") or not morceaux.hostname or morceaux.username or morceaux.password:
        sys.exit("adresse refusée : il faut une adresse http ou https, sans identifiant")
    port = morceaux.port or (443 if morceaux.scheme == "https" else 80)
    try:
        trouvees = socket.getaddrinfo(morceaux.hostname, port, type=socket.SOCK_STREAM)
    except OSError:
        sys.exit(f"adresse introuvable : {morceaux.hostname}")
    ips = [ipaddress.ip_address(t[4][0].split("%")[0]) for t in trouvees]
    if not ips or not all(ip.is_global and not ip.is_multicast for ip in ips):
        sys.exit("adresse refusée : elle mène à ce PC ou au réseau local")
    choisie = next((ip for ip in ips if ip.version == 4), ips[0])
    return morceaux.hostname, port, choisie


def telecharger(url):
    """Suit les redirections une à une, en vérifiant chacune ; la connexion va à l'IP qui a été vérifiée."""
    for _ in range(SAUTS_MAX):
        nom, port, ip = adresse_publique(url)
        recu = bytearray()

        def recevoir(bloc):
            recu.extend(bloc)
            if len(recu) > OCTETS_MAX:
                raise OverflowError

        cible = f"[{ip}]" if ip.version == 6 else str(ip)
        try:
            reponse = requests.get(
                url,
                impersonate="chrome",
                allow_redirects=False,
                timeout=20,
                content_callback=recevoir,
                curl_options={CurlOpt.RESOLVE: [f"{nom}:{port}:{cible}"]},
            )
        except Exception as e:  # noqa: BLE001
            if len(recu) <= OCTETS_MAX:
                sys.exit(f"page injoignable : {e}")
            sys.exit("page trop grosse")
        suite = reponse.headers.get("location")
        if reponse.status_code in (301, 302, 303, 307, 308) and suite:
            url = urljoin(url, suite)
            continue
        if reponse.status_code != 200:
            sys.exit(f"la page répond {reponse.status_code}")
        return url, reponse.headers.get("content-type", ""), bytes(recu)
    sys.exit("trop de redirections")


def texte_de(genre, octets):
    if "html" in genre or octets.lstrip()[:1] == b"<":
        page = html.fromstring(octets)
        for inutile in page.xpath("//script|//style|//noscript|//svg|//nav|//footer|//form|//iframe"):
            inutile.drop_tree()
        for bloc in page.xpath("//p|//div|//li|//h1|//h2|//h3|//h4|//tr|//br|//pre"):
            bloc.tail = "\n" + (bloc.tail or "")
        titre = page.findtext(".//title") or ""
        brut = titre + "\n" + page.text_content()
    elif genre.startswith(("text/", "application/json", "application/xml")) or not genre:
        brut = octets.decode("utf-8", errors="replace")
    else:
        sys.exit(f"ce n'est pas une page de texte ({genre})")
    lignes = (" ".join(ligne.split()) for ligne in brut.splitlines())
    return "\n".join(ligne for ligne in lignes if ligne)


arrivee, genre, octets = telecharger(sys.argv[1])
texte = texte_de(genre, octets)
debut = max(int(sys.argv[2]), 0)
fin = debut + MORCEAU
print(f"Page : {arrivee}")
print(texte[debut:fin] or "(rien à cet endroit)")
if len(texte) > fin:
    print(f"[la suite à partir du caractère {fin} sur {len(texte)}]")
