"""Une recherche web avec SearXNG, sans serveur ni port ouvert : l'appli SearXNG est interrogée dans ce processus.

Lancé par Aria Atrium dans le Linux isolé : `python -I -c <ce script> <requête> <langue> <nombre>`.
"""

import logging
import os
import sys

RESULTATS = int(sys.argv[3])
EXTRAIT = 300

logging.disable(logging.CRITICAL)
os.environ["SEARXNG_SETTINGS_PATH"] = "/opt/searxng/settings.yml"
sys.path.insert(0, "/opt/searxng/src")

import searx.webapp  # noqa: E402

searx.webapp.init()
reponse = searx.webapp.app.test_client().post(
    "/search", data={"q": sys.argv[1], "format": "json", "language": sys.argv[2]}
)
if reponse.status_code != 200:
    sys.exit(f"recherche refusée par SearXNG : {reponse.status_code}")
donnees = reponse.get_json()


def court(texte):
    texte = " ".join(str(texte or "").split())
    return texte if len(texte) <= EXTRAIT else texte[:EXTRAIT] + "…"


for directe in donnees.get("answers", [])[:2]:
    print("Réponse directe :", court(directe.get("answer") if isinstance(directe, dict) else directe))
for rang, r in enumerate(donnees.get("results", [])[:RESULTATS], 1):
    print(f"{rang}. {court(r.get('title'))}\n   {r.get('url')}\n   {court(r.get('content'))}")
if not donnees.get("results") and not donnees.get("answers"):
    muets = ", ".join(f"{nom} ({raison})" for nom, raison in donnees.get("unresponsive_engines", []))
    print("Aucun résultat." + (f" Moteurs sans réponse : {muets}." if muets else ""))
sys.stdout.flush()
# Des fils de SearXNG peuvent encore attendre un moteur lent : inutile de les attendre.
os._exit(0)
