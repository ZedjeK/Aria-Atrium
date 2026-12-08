<!--
  L'onglet « Terminal » : ton PowerShell, dans le dossier de la conversation. Il continue de tourner quand tu changes
  d'onglet. Le modèle n'y a aucun accès.
-->
<script lang="ts">
  import { FitAddon } from '@xterm/addon-fit';
  import { Terminal } from '@xterm/xterm';
  import '@xterm/xterm/css/xterm.css';
  import { Bouton, Dialogue, ASavoir, messageErreur } from 'aria-interface';
  import { ecrireTerminal, fermerTerminal, ouvrirPowershellAdmin, ouvrirTerminal, tailleTerminal } from '../api';
  import { reprendreStyles } from '../lib/styles-construits';

  interface Props {
    conversation: number;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { conversation, signaler }: Props = $props();

  /** Change pour relancer un terminal neuf. */
  let tour = $state(0);
  let admin = $state(false);

  const dire = (e: unknown) => signaler(messageErreur(e), true);

  function brancher(zone: HTMLDivElement) {
    const id = conversation;
    const ecran = new Terminal({
      fontFamily: '"IBM Plex Mono", Consolas, monospace',
      fontSize: 12.5,
      scrollback: 3000,
      theme: { background: '#01040a', foreground: '#ddebff', cursor: '#7df9ff', selectionBackground: '#274066' },
    });
    const ajuste = new FitAddon();
    ecran.loadAddon(ajuste);
    const oublierStyles = reprendreStyles(zone);
    ecran.open(zone);
    ajuste.fit();

    // Ctrl+C copie quand du texte est sélectionné, sinon interrompt ; Ctrl+V colle par le navigateur.
    ecran.attachCustomKeyEventHandler((touche) => {
      if (touche.type !== 'keydown' || !touche.ctrlKey) return true;
      const lettre = touche.key.toLowerCase();
      if (lettre === 'v') return false;
      if (lettre === 'c' && ecran.hasSelection()) {
        void navigator.clipboard.writeText(ecran.getSelection()).catch(dire);
        ecran.clearSelection();
        return false;
      }
      return true;
    });

    // Ce qui arrive avant l'historique attend son tour.
    let attente: string[] | null = [];
    ouvrirTerminal(id, ecran.cols, ecran.rows, (texte) => {
      if (attente) attente.push(texte);
      else ecran.write(texte);
    })
      .then((historique) => {
        ecran.write(historique);
        attente?.forEach((texte) => ecran.write(texte));
        attente = null;
        ecran.onData((texte) => void ecrireTerminal(id, texte).catch(dire));
        ecran.focus();
      })
      .catch(dire);

    const taille = new ResizeObserver(() => {
      if (zone.clientWidth === 0) return;
      ajuste.fit();
      void tailleTerminal(id, ecran.cols, ecran.rows).catch(dire);
    });
    taille.observe(zone);

    return () => {
      taille.disconnect();
      ecran.dispose();
      oublierStyles();
    };
  }

  async function relancer() {
    try {
      await fermerTerminal(conversation);
      tour += 1;
    } catch (e) {
      dire(e);
    }
  }
</script>

{#key `${conversation}-${tour}`}
  <div class="zone" {@attach brancher}></div>
{/key}
<div class="dessous">
  <Bouton genre="discret" petit onclick={() => void relancer()}>Relancer</Bouton>
  <Bouton genre="discret" petit onclick={() => (admin = true)}>PowerShell admin</Bouton>
</div>

{#if admin}
  <Dialogue titre="Ouvrir un PowerShell administrateur" fermer={() => (admin = false)}>
    <ASavoir>Il s'ouvre dans sa propre fenêtre, après l'accord de Windows. Ni l'appli ni le modèle n'y écrivent rien.</ASavoir>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (admin = false)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          admin = false;
          void ouvrirPowershellAdmin().catch(dire);
        }}
      >
        Ouvrir
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .zone {
    flex: 1;
    min-height: 220px;
    overflow: hidden;
    border: 1px solid var(--ligne);
    padding: 6px;
    background: #01040a;
  }

  .dessous {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
