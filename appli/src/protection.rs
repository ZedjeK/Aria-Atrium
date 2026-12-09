//! Ce qui chiffre les secrets : DPAPI dans l'appli, une imitation dans les tests. Sous DPAPI, le socle exige que
//! l'identité de l'appli soit définie avant tout chiffrement (v2.5.0) ; or plusieurs tests lancés en parallèle retiennent
//! l'identité par défaut dès qu'ils touchent au socle, et il n'est alors plus possible de la définir. Le chiffrement
//! réel est testé par le socle, et vérifié sur l'exe.

#[cfg(not(test))]
pub use aria_coeur::secrets::Dpapi as Protection;

/// Un chiffrement qui ne protège rien : pour les tests seulement.
#[cfg(test)]
pub struct Protection;

#[cfg(test)]
impl aria_coeur::secrets::Protection for Protection {
    fn proteger(&self, clair: &[u8]) -> std::io::Result<Vec<u8>> {
        Ok(clair.iter().map(|o| o ^ 0x5a).collect())
    }

    fn deproteger(&self, chiffre: &[u8]) -> std::io::Result<Vec<u8>> {
        Ok(chiffre.iter().map(|o| o ^ 0x5a).collect())
    }
}
