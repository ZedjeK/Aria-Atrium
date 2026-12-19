# -*- coding: utf-8 -*-
"""Le travailleur de la voix premium d'Aria Atrium : Ming 3.0 (0,5B), sur la carte graphique NVIDIA.

Il ne parle que par ses tubes : une ligne JSON par demande sur l'entrée standard, une ligne JSON par réponse sur la
sortie standard. Tout ce que les bibliothèques impriment va sur l'erreur standard, que l'appli garde pour dire ce qui
a cassé. Il n'ouvre aucun port, n'écrit aucun fichier de son et ne lit rien d'autre que le dossier du modèle.

Demandes :
  {"op": "charger", "modele": "<dossier du modèle>"}       -> {"etat": "pret", "ms": N, "vram_mo": N, "carte": "..."}
  {"op": "dire", "id": N, "texte": "...", "voix": "..."}    -> {"id": N, "taux": 44100, "pcm": "<base64>", "ms": N}
  {"op": "quitter"}                                         -> (il s'arrête)
Toute erreur se rend {"erreur": "..."}, avec "id" quand elle répond à une demande de lecture.

Avec `--sonde`, il imprime ce que PyTorch voit de la carte (une ligne JSON), puis s'arrête : c'est l'essai de
l'installation.
"""
import base64
import json
import os
import sys
import time

# La vraie sortie standard est gardée pour les réponses ; le reste de ce que le programme imprime part sur l'erreur.
SORTIE = sys.stdout.buffer
# L'erreur standard est en UTF-8, jamais dans la page de code de Windows : l'appli la lit ligne à ligne.
sys.stderr.reconfigure(encoding="utf-8", errors="replace")
sys.stdout = sys.stderr

# Les trois voix intégrées de Ming que l'appli propose, et les réglages choisis à l'oreille le 2026-12-18 : 4 pas de
# calcul sans guidage (à 5 pas avec guidage, le son sature). La graine est fixe : un même texte rend le même son.
VOIX = ("UK_Charlotte", "UK_George", "US_Emma")
PAS = 4
CFG = 1.0
GRAINE = 11
TEXTE_MAX = 1000

# La voix intégrée de Ming ne garde pas son timbre d'un appel à l'autre : redemandée à chaque morceau, elle glisse d'une
# voix à une autre (mesuré le 2026-12-19 : 0,59 de similarité au plus bas entre deux morceaux). La voie que Ming
# documente pour garder une voix est un clip de référence : la voix intégrée dit une fois cette phrase, et tous les
# morceaux suivants la prennent pour modèle (clonage, tâche MULTILINGUAL, français). Plus stable : 0,71 au plus bas, et
# aucun son tronqué sur 16 morceaux.
REFERENCE = "Bonjour, je suis la voix qui lit tes réponses, tranquillement."
SIGNE_REFERENCE = "ref:"
# Un morceau dont le son dure moins du tiers de ce qu'un texte de cette longueur demande est un échec : on le refait.
CARACTERES_PAR_SECONDE = 15.0


def repondre(objet):
    SORTIE.write((json.dumps(objet, ensure_ascii=False) + "\n").encode("utf-8"))
    SORTIE.flush()


def est_eleve():
    try:
        import ctypes

        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except Exception:  # pas Windows, ou appel impossible : on ne bloque pas
        return False


def carte():
    import torch

    if not torch.cuda.is_available():
        return None
    return {
        "carte": torch.cuda.get_device_name(0),
        "vram_mo": int(torch.cuda.get_device_properties(0).total_memory // (1024 * 1024)),
    }


def sonde():
    import torch

    info = {"python": sys.version.split()[0], "torch": torch.__version__, "cuda": torch.cuda.is_available()}
    c = carte()
    if c:
        info.update(c)
    repondre(info)
    return 0 if info["cuda"] else 1


class Voix:
    def __init__(self):
        self.tts = None
        # Pour chaque voix : les latents et l'empreinte de locuteur de sa phrase de référence, gardés en mémoire.
        self.references = {}

    def charger(self, dossier):
        import torch

        debut = time.perf_counter()
        if not torch.cuda.is_available():
            return {"erreur": "PyTorch ne voit aucune carte NVIDIA utilisable : le pilote est absent ou trop ancien."}
        if not isinstance(dossier, str) or not os.path.isdir(dossier):
            return {"erreur": "le dossier du modèle est introuvable"}
        from ming_tts import MingTTS

        try:
            self.tts = MingTTS(dossier, device="cuda:0", text_normalization=False)
        except torch.cuda.OutOfMemoryError:
            return {"erreur": "la mémoire vidéo ne suffit pas pour charger la voix (environ 3 Go sont nécessaires)"}
        flux = self.tts.model.flowloss
        original = flux.sample
        flux.sample = lambda *a, **k: original(*a, **{**k, "steps": PAS})
        # Le clip de référence n'existe qu'en mémoire : `prepare_prompt` rend ce qui a été gardé pour un chemin « ref:voix ».
        prepare = self.tts.prepare_prompt

        def prepare_prompt(chemin, use_spk_emb):
            cle = chemin[0] if isinstance(chemin, list) else chemin
            if isinstance(cle, str) and cle.startswith(SIGNE_REFERENCE):
                latents, empreinte = self.references[cle[len(SIGNE_REFERENCE):]]
                return latents, (empreinte if use_spk_emb else None)
            return prepare(chemin, use_spk_emb)

        self.tts.prepare_prompt = prepare_prompt
        self.reference(VOIX[0])  # la voix d'office se prépare au chargement, pas sur la première phrase
        torch.cuda.synchronize()
        info = carte() or {}
        return {
            "etat": "pret",
            "ms": int((time.perf_counter() - debut) * 1000),
            "vram_mo": int(torch.cuda.memory_allocated() // (1024 * 1024)),
            "carte": info.get("carte", ""),
        }

    def reference(self, voix):
        """La phrase de référence de `voix`, dite par la voix intégrée et gardée en mémoire (une seule fois par voix)."""
        if voix not in self.references:
            import torch

            torch.manual_seed(GRAINE)
            onde = self.tts.synthesize(
                task="IP",
                text=REFERENCE,
                language_id="fr",
                controls={"ip": voix},
                use_zero_spk_emb=True,
                cfg=CFG,
            )
            self.references[voix] = self.tts._prepare_generated_prompt(onde)
        return self.references[voix]

    def synthetiser(self, texte, voix):
        """Le son d'un morceau : au timbre de la phrase de référence ; la voix intégrée seule si cela échoue."""
        import torch

        self.reference(voix)
        torch.manual_seed(GRAINE)
        onde = None
        try:
            onde = self.tts.synthesize(
                task="MULTILINGUAL",
                text=texte,
                language_id="fr",
                prompt_wav_path=SIGNE_REFERENCE + voix,
                prompt_text=REFERENCE,
                use_spk_emb=True,
                cfg=CFG,
            )
        except torch.cuda.OutOfMemoryError:
            raise
        except Exception:  # noqa: BLE001 : la lecture continue avec la voix intégrée seule
            onde = None
        if onde is not None and onde.shape[-1] / self.tts.sample_rate >= len(texte) / CARACTERES_PAR_SECONDE / 3:
            return onde
        torch.manual_seed(GRAINE)
        return self.tts.synthesize(
            task="IP",
            text=texte,
            language_id="fr",
            controls={"ip": voix},
            use_zero_spk_emb=True,
            cfg=CFG,
        )

    def dire(self, demande):
        ident = demande.get("id")
        if self.tts is None:
            return {"id": ident, "erreur": "la voix n'est pas chargée"}
        texte = demande.get("texte")
        voix = demande.get("voix")
        if not isinstance(texte, str) or not texte.strip() or len(texte) > TEXTE_MAX:
            return {"id": ident, "erreur": "texte refusé"}
        if any(ord(c) < 32 and c != "\n" for c in texte):
            return {"id": ident, "erreur": "texte refusé"}
        if voix not in VOIX:
            return {"id": ident, "erreur": "voix refusée"}
        import numpy as np
        import torch

        debut = time.perf_counter()
        try:
            onde = self.synthetiser(texte, voix)
        except torch.cuda.OutOfMemoryError:
            return {"id": ident, "erreur": "la mémoire vidéo ne suffit plus (une autre appli l'occupe ?)"}
        son = onde.squeeze(0).float().cpu().numpy()
        # De -1 à 1 en 16 bits : ce qui dépasse est coupé, jamais renvoyé tel quel.
        pcm = (np.clip(son, -1.0, 1.0) * 32767.0).astype("<i2").tobytes()
        return {
            "id": ident,
            "taux": int(self.tts.sample_rate),
            "pcm": base64.b64encode(pcm).decode("ascii"),
            "ms": int((time.perf_counter() - debut) * 1000),
        }


def boucle():
    sys.stdin.reconfigure(encoding="utf-8")
    voix = Voix()
    for ligne in sys.stdin:
        ligne = ligne.strip()
        if not ligne:
            continue
        try:
            demande = json.loads(ligne)
            operation = demande.get("op") if isinstance(demande, dict) else None
            if operation == "charger":
                repondre(voix.charger(demande.get("modele")))
            elif operation == "dire":
                repondre(voix.dire(demande))
            elif operation == "quitter":
                return 0
            else:
                repondre({"erreur": "demande inconnue"})
        except Exception as e:  # une demande qui casse ne doit pas tuer le travailleur sans le dire
            ident = demande.get("id") if isinstance(demande, dict) else None
            repondre({"id": ident, "erreur": f"{type(e).__name__} : {e}"[:300]})
    return 0


def principal():
    if est_eleve():
        repondre({"erreur": "la voix premium refuse de tourner avec des droits d'administrateur"})
        return 1
    if "--sonde" in sys.argv:
        return sonde()
    return boucle()


if __name__ == "__main__":
    sys.exit(principal())
