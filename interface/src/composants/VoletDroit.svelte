<!--
  Le panneau droit : ce que la conversation utilise, le plan de l'agent, ce qu'il a écrit, et ton terminal.
-->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets, messageErreur, type Identite } from 'aria-interface';
  import {
    annulerModification,
    etatNavigateur,
    listerArtefacts,
    listerModifications,
    mainNavigateur,
    sourceArtefact,
    type Artefact,
    type EtatNavigateur,
    type Modification,
  } from '../api';
  import { agentsAppeles, dernierPlan, gesteEnCours, planAValider } from '../lib/agent';
  import { chat, resumerMaintenant } from '../lib/chat.svelte';
  import { peutResumer } from '../lib/contexte';
  import { linux } from '../lib/linux.svelte';
  import { modele } from '../lib/modele.svelte';
  import { moteurs } from '../lib/moteurs.svelte';
  import { vue } from '../lib/vue.svelte';
  import ArrierePlan from './ArrierePlan.svelte';
  import Cadre from './Artefact.svelte';
  import JaugeContexte from './JaugeContexte.svelte';
  import Terminal from './Terminal.svelte';

  interface Props {
    identite: Identite | null;
    /** Le dossier de travail de la conversation affichée. */
    travail: string | null;
    /** Les droits donnés au dossier de travail, et comment les changer. */
    sansDemander: boolean;
    livrer: boolean;
    donner: (sansDemander: boolean, livrer: boolean) => void;
    /** La commande de vérification de la conversation, et comment la changer. */
    verification: string | null;
    verifierAvec: (commande: string | null) => Promise<void>;
    /** « Plan d'abord » pour la conversation, et les deux réponses à donner au plan. */
    planDAbord: boolean;
    validerPlan: () => void;
    refuserPlan: () => void;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let {
    identite,
    travail,
    sansDemander,
    livrer,
    donner,
    verification,
    verifierAvec,
    planDAbord,
    validerPlan,
    refuserPlan,
    signaler,
  }: Props = $props();

  const onglets = [
    { id: 'environnement', titre: 'Environnement' },
    { id: 'plan', titre: 'Plan' },
    { id: 'modifications', titre: 'Modifs' },
    { id: 'artefact', titre: 'Artefact' },
    { id: 'terminal', titre: 'Terminal' },
    { id: 'fond', titre: 'Arrière-plan' },
  ];
  let artefacts = $state.raw<Artefact[]>([]);
  const ici = $derived(artefacts.filter((a) => a.conversation === chat.id));
  /** Celui qu'on a choisi s'il est d'ici, sinon le dernier de la conversation. */
  const montre = $derived(ici.find((a) => a.numero === vue.artefact) ?? ici.at(-1) ?? null);
  const enAttente = $derived(modele.charge ? [] : (moteurs.etat?.moteurs ?? []));
  const plan = $derived(dernierPlan(chat.messages));
  const appeles = $derived(agentsAppeles(chat.messages));
  const auTravail = $derived(chat.enCours?.id === chat.id ? chat.agents : []);
  let modifications = $state.raw<Modification[]>([]);

  $effect(() => {
    const id = chat.id;
    // Relue à chaque étape de l'agent.
    void chat.etapes;
    if (id === null) {
      modifications = [];
      return;
    }
    listerModifications(id)
      .then((liste) => {
        if (chat.id === id) modifications = liste;
      })
      .catch((e: unknown) => signaler(messageErreur(e), true));
  });

  $effect(() => {
    // Relus à chaque étape de l'agent.
    void chat.etapes;
    listerArtefacts()
      .then((liste) => (artefacts = liste))
      .catch((e: unknown) => signaler(messageErreur(e), true));
  });

  let navigateur = $state.raw<EtatNavigateur | null>(null);

  $effect(() => {
    // Relu à chaque étape de l'agent et en revenant sur l'onglet.
    void [chat.etapes, vue.onglet];
    etatNavigateur()
      .then((lu) => (navigateur = lu))
      .catch((e: unknown) => signaler(messageErreur(e), true));
  });

  async function main(prise: boolean) {
    try {
      navigateur = await mainNavigateur(prise);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function copier(numero: number) {
    try {
      await navigator.clipboard.writeText(await sourceArtefact(numero));
      signaler('Code de la page copié.');
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function annuler(numero: number) {
    if (chat.id === null) return;
    try {
      modifications = await annulerModification(chat.id, numero);
      signaler('Écriture annulée : le fichier est revenu à son état d’avant.');
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }
</script>

<aside class="volet" aria-label="Panneau de la conversation">
  <SousOnglets {onglets} bind:actif={vue.onglet} />
  <div class="corps">
    {#if vue.onglet === 'environnement'}
      <Panneau titre="Modèle">
        <dl>
          <dt>Nom</dt>
          <dd>{modele.charge?.nom ?? 'aucun'}</dd>
          {#if modele.charge}
            <dt>Lancé avec</dt>
            <dd>{modele.charge.moteur}</dd>
          {/if}

          <!-- Un modèle chargé dit déjà avec quel moteur : la liste des moteurs ne sert qu'avant. -->
          {#each enAttente as moteur (moteur.id)}
            <dt>{moteur.nom}</dt>
            <dd>{moteur.enService ?? 'pas encore installé'}</dd>
          {/each}
        </dl>
      </Panneau>
      {#if modele.charge}
        <Panneau titre="Contexte">
          <JaugeContexte
            occupe={chat.occupe}
            total={modele.charge.contexte}
            resumer={{
              possible: peutResumer(chat.messages, chat.enCours !== null, chat.enResume !== null),
              enCours: chat.enResume !== null,
              erreur: chat.erreurResume,
              surClic: resumerMaintenant,
            }}
          />
        </Panneau>
      {/if}
      <Panneau titre="Agents">
        {#if appeles.length === 0 && auTravail.length === 0}
          <p>Aucun appelé dans cette conversation : le modèle les lance quand la demande s'y prête.</p>
        {:else}
          <ul>
            {#each appeles as a (a.id)}
              <li>
                <details>
                  <summary>{a.agent}{a.echec ? ' (échec)' : ''}, {a.gestes} geste(s)</summary>
                  <p>{a.mission}</p>
                </details>
              </li>
            {/each}
            {#each auTravail as a, n (n)}
              <li>{a.agent} : {gesteEnCours(a)}</li>
            {/each}
          </ul>
        {/if}
      </Panneau>
      <Panneau titre="Dossier de travail">
        {#if travail}
          <p class="code">{travail}</p>
          <p>Le modèle et ses agents lisent ce dossier librement.</p>
          <label class="droit">
            <input
              type="checkbox"
              checked={sansDemander}
              disabled={chat.enCours !== null}
              onchange={(e) => donner(e.currentTarget.checked, livrer)}
            />
            Écrire sans demander
          </label>
          <p class="aide">Chaque écriture s'annule dans « Modifs ». Les commandes PowerShell demandent toujours.</p>
          <label class="droit">
            <input
              type="checkbox"
              checked={livrer}
              disabled={chat.enCours !== null}
              onchange={(e) => donner(sansDemander, e.currentTarget.checked)}
            />
            Livrer sur GitHub
          </label>
          <p class="aide">
            L'agent livreur crée une branche, ouvre la demande de fusion et la fusionne si les vérifications réussissent.
          </p>
          <p>Un <span class="code">MEMOIRE.md</span> à sa racine, s'il existe, est donné au modèle comme notes du projet.</p>
          <label class="verification">
            Vérification après écriture (commande PowerShell)
            <input
              value={verification ?? ''}
              placeholder="python -m unittest"
              spellcheck="false"
              onchange={async (e) => {
                const champ = e.currentTarget;
                await verifierAvec(champ.value.trim() || null);
                // Refusée, la commande ne doit pas rester affichée comme si elle était retenue : le champ reprend ce qui l'est.
                champ.value = verification ?? '';
              }}
            />
          </label>
        {:else}
          <p>Aucun : le modèle discute, sans toucher à tes fichiers.</p>
        {/if}
      </Panneau>
      <Panneau titre="Linux isolé">
        <p>
          {linux.etat?.installee
            ? 'Prêt : ses commandes y sont libres et sans réseau ; le réseau attend ton accord.'
            : 'Pas installé : voir « Réglages », onglet « Linux isolé ».'}
        </p>
        <p>
          Recherche web :
          {linux.etat?.recherche !== 'prete' ? 'pas installée' : linux.etat.proposerRecherche ? 'proposée' : 'coupée'}.
        </p>
      </Panneau>
      {#if navigateur?.propose}
        <Panneau titre="Navigateur piloté">
          <p>
            {navigateur.mainPrise
              ? 'Tu as la main : le modèle ne touche à rien et ne lit rien.'
              : navigateur.ouvert
                ? 'Ouvert. Le modèle agit dans sa fenêtre, sous tes yeux.'
                : 'Fermé : il s’ouvrira quand le modèle en aura besoin.'}
          </p>
          {#if navigateur.ouvert}
            <Bouton petit onclick={() => void main(!navigateur?.mainPrise)}>
              {navigateur.mainPrise ? 'Rendre la main' : 'Je prends la main'}
            </Bouton>
          {/if}
        </Panneau>
      {/if}
      <Panneau titre="Conversations">
        <p>Gardées sur ce PC, dans :</p>
        <p class="code">{identite ? `${identite.dossier}\\conversations` : '…'}</p>
      </Panneau>
    {:else if vue.onglet === 'plan'}
      <Panneau titre="Plan">
        {#if planDAbord}
          <p class="note">« Plan d'abord » : le modèle lit et propose, sans rien écrire ni exécuter.</p>
        {/if}
        {#if plan.length === 0}
          <p>Aucun plan : les étapes d'une tâche s'afficheront ici.</p>
        {:else}
          <ul>
            {#each plan as etape, i (i)}
              <li class:fait={etape.fait}><span aria-hidden="true">{etape.fait ? '✓' : '○'}</span> {etape.texte}</li>
            {/each}
          </ul>
        {/if}
        {#if planAValider(planDAbord, plan.length, chat.enCours !== null)}
          <p class="choix">
            <button type="button" class="action" onclick={validerPlan}>Valider le plan</button>
            <button type="button" class="action" onclick={refuserPlan}>Refuser</button>
          </p>
        {/if}
      </Panneau>
    {:else if vue.onglet === 'terminal'}
      {#if chat.id !== null}
        <Terminal conversation={chat.id} {signaler} />
      {:else}
        <Panneau titre="Terminal">
          <p>Crée une conversation : le terminal s'ouvrira dans son dossier de travail.</p>
        </Panneau>
      {/if}
    {:else if vue.onglet === 'fond'}
      <ArrierePlan {signaler} />
    {:else if vue.onglet === 'artefact'}
      {#if montre}
        {#if ici.length > 1}
          <select
            aria-label="Artefact montré"
            value={montre.numero}
            onchange={(e) => (vue.artefact = Number(e.currentTarget.value))}
          >
            {#each ici as a (a.numero)}
              <option value={a.numero}>{a.titre}</option>
            {/each}
          </select>
        {/if}
        <Cadre artefact={montre} />
        <div class="sous-cadre">
          <span>Isolée : ni tes fichiers, ni l'appli, ni requête réseau.</span>
          <Bouton genre="discret" petit onclick={() => void copier(montre.numero)}>Copier le code</Bouton>
        </div>
      {:else}
        <Panneau titre="Artefact">
          <p>Aucun dans cette conversation : demande une maquette, un schéma ou un petit outil.</p>
        </Panneau>
      {/if}
    {:else}
      <Panneau titre="Écritures de l'agent">
        {#if modifications.length === 0}
          <p>Rien d'écrit dans cette conversation.</p>
        {:else}
          <ul>
            {#each [...modifications].reverse() as m (m.numero)}
              <li class="modification">
                <span class="code" title={m.chemin}>{m.nom}</span>
                <span>{m.annulee ? 'annulée' : m.avant ? 'modifié' : 'créé'}</span>
                {#if !m.annulee}
                  <Bouton genre="discret" petit desactive={chat.enCours !== null} onclick={() => void annuler(m.numero)}>
                    Annuler
                  </Bouton>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </Panneau>
    {/if}
  </div>
</aside>

<style>
  .volet {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    min-height: 0;
    padding: 10px;
    border: 1px solid var(--ligne);
    background: var(--panneau);
  }

  /* Panneau étroit : des onglets plus serrés, pour qu'ils tiennent en deux rangées. Variante demandée au socle :
     ZedjeK/Aria-Modele#217. */
  .volet :global(.onglet span) {
    padding: 8px 9px 9px 7px;
  }

  .aide {
    color: var(--texte-2);
    font-size: 12px;
  }

  .droit {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .verification {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--texte-2);
    font-size: 12px;
  }

  .verification input {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font-family: var(--mono, monospace);
  }

  .sous-cadre {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    color: var(--texte-2);
    font-size: 12px;
  }

  .corps {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow-y: auto;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 14px;
    margin: 0;
  }

  dt {
    color: var(--texte-2);
  }

  dd {
    margin: 0;
    text-align: right;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0 0 6px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 3px 0;
  }

  li.fait {
    color: var(--texte-2);
  }

  .modification {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--ligne);
  }

  .modification .code {
    flex: 1;
    min-width: 0;
  }

  .code {
    color: var(--texte-2);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .note {
    color: var(--ambre);
    font-size: 13px;
  }

  .choix {
    display: flex;
    gap: 8px;
  }
</style>
