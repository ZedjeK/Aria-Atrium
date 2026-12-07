// Fenêtre réduite : WebView2 continue de croire la page visible, et le fond animé du socle tourne dans le vide. Sa
// toile est alors retirée de l'affichage : il ne reste presque rien à calculer (contrat, « Sobriété »).
import { getCurrentWindow } from '@tauri-apps/api/window';

export async function suivreReduction(): Promise<() => void> {
  const fenetre = getCurrentWindow();
  const voir = async () => {
    document.documentElement.classList.toggle('reduite', await fenetre.isMinimized());
  };
  const arreter = await fenetre.onResized(() => void voir());
  await voir();
  return arreter;
}
