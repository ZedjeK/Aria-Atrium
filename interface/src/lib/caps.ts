// Le fond animé de Pilote : des caps. Une aiguille et son arc de cercle apparaissent, pivotent vers un cap, puis
// s'effacent (docs\FICHE.md). Les règles du fond (nombre, vitesse, pause) sont celles du socle.
import type { ElementFond, HasardElement, MotifFond } from 'aria-interface';

/** L'orange de la palette : le socle ne donne au motif que le cyan ou le bleu. */
const ORANGE = '#ff8a1f';

/** La place, le rayon et le cap d'un élément à un instant donné, en pixels du canvas et en radians. */
export function cap(
  hasard: HasardElement,
  avance: number,
  zone: { largeur: number; hauteur: number; ratio: number },
): { x: number; y: number; rayon: number; depart: number; angle: number; opacite: number; orange: boolean } {
  const [place, taille, tour] = hasard.valeurs;
  // L'aiguille a fini de tourner aux trois quarts du passage, en ralentissant.
  const adouci = 1 - (1 - Math.min(1, avance / 0.75)) ** 3;
  return {
    x: (0.08 + place * 0.84) * zone.largeur,
    y: hasard.ligne * zone.hauteur,
    rayon: (26 + taille * 62) * zone.ratio,
    depart: hasard.angle,
    angle: hasard.angle + hasard.sens * (0.8 + tour * 3) * adouci,
    opacite: Math.sin(Math.PI * avance) * 0.55,
    orange: tour > 0.7,
  };
}

export const motifCaps: MotifFond = ({ contexte, avance, couleur, hasard, largeur, hauteur, ratio }: ElementFond) => {
  const c = cap(hasard, avance, { largeur, hauteur, ratio });
  contexte.translate(c.x, c.y);
  contexte.globalAlpha = Math.max(0, c.opacite);
  contexte.strokeStyle = contexte.fillStyle = c.orange ? ORANGE : couleur;
  contexte.lineWidth = 1.5 * ratio;

  contexte.beginPath();
  contexte.arc(0, 0, c.rayon, c.depart, c.angle, hasard.sens < 0);
  contexte.stroke();

  // Les graduations, une longue tous les quarts de tour, tracées d'un seul trait : un tracé par graduation coûte cher.
  contexte.beginPath();
  for (let i = 0; i < 24; i++) {
    const a = (i * Math.PI) / 12;
    const dedans = c.rayon + 5 * ratio;
    const dehors = c.rayon + (i % 6 === 0 ? 14 : 9) * ratio;
    contexte.moveTo(Math.cos(a) * dedans, Math.sin(a) * dedans);
    contexte.lineTo(Math.cos(a) * dehors, Math.sin(a) * dehors);
  }
  contexte.stroke();

  // L'aiguille : pointe pleine vers le cap, queue en contour.
  contexte.rotate(c.angle);
  const demi = 5 * ratio;
  contexte.beginPath();
  contexte.moveTo(c.rayon - 4 * ratio, 0);
  contexte.lineTo(0, -demi);
  contexte.lineTo(0, demi);
  contexte.closePath();
  contexte.fill();
  contexte.beginPath();
  contexte.moveTo(-c.rayon * 0.55, 0);
  contexte.lineTo(0, -demi);
  contexte.lineTo(0, demi);
  contexte.closePath();
  contexte.stroke();
};
