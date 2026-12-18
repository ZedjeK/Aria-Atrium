// Le travailleur audio de la dictée : il reçoit le son du micro par morceaux de 128 échantillons et les rend à la page,
// qui les garde en mémoire. Rien n'est écrit sur le disque. Il n'a aucune sortie : jamais de retour dans les haut-parleurs.
class CaptureDictee extends AudioWorkletProcessor {
  process(entrees) {
    const canal = entrees[0] && entrees[0][0];
    if (canal && canal.length > 0) this.port.postMessage(canal.slice(0));
    return true;
  }
}

registerProcessor('capture-dictee', CaptureDictee);