// Point d'entrée de l'interface d'Aria Pilote : le socle (aria-interface) charge les polices et le thème, puis montre
// la vue de la fenêtre : celle de l'appli (App.svelte) dans la fenêtre principale, la sienne dans les autres.
import { demarrer } from 'aria-interface';
import App from './App.svelte';
import './styles.css';

export default demarrer(App);
