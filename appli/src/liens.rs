//! Ouvrir une page dans le navigateur de l'utilisateur. Les appelants ne passent que des adresses écrites dans le code
//! (ou un nom de dépôt validé) : jamais une adresse venue de l'interface, d'un modèle ou d'une page.

/// Ouvre une adresse `https` dans le navigateur par défaut.
#[allow(unsafe_code)]
pub fn ouvrir(adresse: &str) -> Result<(), String> {
    if !adresse.starts_with("https://") {
        return Err("adresse refusée".to_owned());
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{PCWSTR, w};

        let page: Vec<u16> = adresse.encode_utf16().chain([0]).collect();
        // SAFETY : les chaînes finissent par un zéro et vivent pendant l'appel.
        let code = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(page.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // Au-delà de 32, c'est parti.
        if code.0 as isize <= 32 {
            return Err(format!("impossible d'ouvrir le navigateur : va sur {adresse}"));
        }
    }
    Ok(())
}
