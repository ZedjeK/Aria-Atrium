<!-- Copie un texte dans le presse-papiers, et le dit un instant. -->
<script lang="ts">
  let { texte, nom }: { texte: string; nom: string } = $props();

  let fait = $state<'oui' | 'raté' | null>(null);
  let minuterie: ReturnType<typeof setTimeout> | undefined;

  async function copier() {
    try {
      await navigator.clipboard.writeText(texte);
      fait = 'oui';
    } catch {
      fait = 'raté';
    }
    clearTimeout(minuterie);
    minuterie = setTimeout(() => (fait = null), 1500);
  }

  $effect(() => () => clearTimeout(minuterie));
</script>

<button type="button" class="action" aria-label={`Copier ${nom}`} onclick={() => void copier()}>
  {fait === 'oui' ? 'Copié' : fait === 'raté' ? 'Copie impossible' : 'Copier'}
</button>
