// La liste des compétences, partagée par sa page et par la saisie.
import { listerCompetences, type Competence } from '../api';

export const competences = $state({ liste: [] as Competence[] });

export async function chargerCompetences(): Promise<void> {
  competences.liste = await listerCompetences();
}
