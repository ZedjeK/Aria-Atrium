<!--
  La poignée entre deux colonnes : on la tire à la souris, ou on la déplace aux flèches. Un double clic remet la
  largeur d'origine.
-->
<script lang="ts">
  interface Props {
    /** La largeur affichée du panneau que la poignée règle. */
    valeur: number;
    /** 1 : le panneau est à gauche de la poignée ; -1 : à droite. */
    sens: 1 | -1;
    nom: string;
    changer: (largeur: number) => void;
    remettre: () => void;
  }

  let { valeur, sens, nom, changer, remettre }: Props = $props();

  let depart: { x: number; largeur: number } | null = null;

  function saisir(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    depart = { x: e.clientX, largeur: valeur };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function tirer(e: PointerEvent) {
    if (depart) changer(depart.largeur + sens * (e.clientX - depart.x));
  }

  function clavier(e: KeyboardEvent) {
    const pas = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!pas) return;
    e.preventDefault();
    changer(valeur + sens * pas * (e.shiftKey ? 64 : 16));
  }
</script>

<button
  type="button"
  class="poignee"
  aria-label={`Largeur ${nom} : ${valeur} pixels. Flèches pour changer, double clic pour remettre.`}
  title="Tirer pour élargir ou rétrécir (double clic : largeur d'origine)"
  onpointerdown={saisir}
  onpointermove={tirer}
  onpointerup={() => (depart = null)}
  onpointercancel={() => (depart = null)}
  ondblclick={remettre}
  onkeydown={clavier}
></button>

<style>
  .poignee {
    position: relative;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    cursor: col-resize;
    touch-action: none;
  }

  /* Un trait discret au milieu, qui s'allume quand on l'attrape. */
  .poignee::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 50%;
    width: 2px;
    transform: translateX(-50%);
    background: var(--ligne);
  }

  .poignee:hover::after,
  .poignee:focus-visible::after,
  .poignee:active::after {
    background: var(--cyan);
  }

  .poignee:focus-visible {
    outline: none;
  }
</style>
