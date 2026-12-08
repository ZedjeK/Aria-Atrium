// Exécuté dans un monde à part de la page : ses scripts ne peuvent pas remplacer les fonctions utilisées ici.
// `action` : « lire », « cible » (par numéro), « preparer » (avant de taper) ou « choisir » (dans une liste).
((action, parametres) => {
  const SECRET = /pass|mot de passe|\bcvc\b|\bcvv\b|card|carte|iban|\bssn\b|secu|\bpin\b|code secret/i;
  const CHOSES =
    'a[href], button, input:not([type=hidden]), textarea, select, [role=button], [role=link], [role=checkbox], ' +
    '[role=menuitem], [role=tab], [contenteditable=true], summary';

  const court = (t, n = 100) => String(t ?? '').replace(/\s+/g, ' ').trim().slice(0, n);

  function visible(e) {
    const r = e.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return false;
    const s = getComputedStyle(e);
    return s.visibility !== 'hidden' && s.display !== 'none' && s.opacity !== '0';
  }

  function nom(e) {
    const etiquette = e.labels?.[0]?.innerText;
    const bouton = e.tagName === 'INPUT' && ['submit', 'button', 'reset'].includes(e.type) ? e.value : '';
    return court(
      e.getAttribute('aria-label') || etiquette || bouton || e.innerText || e.placeholder || e.title || e.name || e.alt,
    );
  }

  function decrire(e) {
    const balise = e.tagName.toLowerCase();
    const type = (e.getAttribute('type') || '').toLowerCase();
    const remplissage = (e.getAttribute('autocomplete') || '').toLowerCase();
    const secret =
      type === 'password' ||
      /^cc-|password|one-time-code/.test(remplissage) ||
      ((balise === 'input' || balise === 'textarea') && (SECRET.test(`${e.name} ${e.id} ${nom(e)}`) || /captcha/i.test(`${e.name} ${e.id}`)));
    // Un clic qui envoie un formulaire.
    const envoi =
      (balise === 'input' && (type === 'submit' || type === 'image')) ||
      (balise === 'button' && !!e.form && (type === '' || type === 'submit'));
    let genre = 'élément';
    if (balise === 'a' || e.getAttribute('role') === 'link') genre = 'lien';
    else if (balise === 'select') genre = 'liste';
    else if (type === 'checkbox' || type === 'radio' || e.getAttribute('role') === 'checkbox') genre = 'case';
    else if (balise === 'button' || ['submit', 'button', 'reset', 'image'].includes(type)) genre = 'bouton';
    else if (balise === 'textarea' || balise === 'input' || e.isContentEditable) genre = 'champ';
    const description = { genre, nom: nom(e), secret, envoi };
    if (genre === 'champ' && !secret) description.valeur = court(e.value ?? e.innerText, 200);
    if (genre === 'case') description.valeur = e.checked ? 'cochée' : 'vide';
    if (genre === 'liste') {
      description.valeur = court(e.selectedOptions?.[0]?.text);
      description.options = [...e.options].slice(0, 40).map((o) => court(o.text, 60));
    }
    return description;
  }

  // Une vérification humaine qui attend une réponse. La pastille « invisible » de certains sites n'en est pas une, et
  // une vérification déjà passée a rempli son champ de réponse.
  function verification() {
    const reponses = '[name="g-recaptcha-response"], [name="h-captcha-response"], [name="cf-turnstile-response"]';
    if ([...document.querySelectorAll(reponses)].some((c) => c.value)) return false;
    const affiche = (e) => {
      const r = e.getBoundingClientRect();
      return visible(e) && r.bottom > 0 && r.right > 0;
    };
    const cadre = [...document.querySelectorAll('iframe')].filter(affiche).some((f) => {
      const src = f.getAttribute('src') || '';
      if (/size=invisible/.test(src)) return false;
      return /recaptcha\/(api2|enterprise)\/(anchor|bframe)|hcaptcha\.com|challenges\.cloudflare\.com/.test(src);
    });
    const blocs =
      '.g-recaptcha:not([data-size="invisible"]), .h-captcha:not([data-size="invisible"]), .cf-turnstile, ' +
      '#challenge-form, #challenge-running, input[name*="captcha" i], img[src*="captcha" i]';
    return cadre || [...document.querySelectorAll(blocs)].some(affiche);
  }

  if (action === 'etat') {
    const captcha = verification();
    const saisies =
      'input:not([type=hidden]):not([type=submit]):not([type=button]):not([type=checkbox]):not([name*="captcha" i]), ' +
      'textarea:not([name*="captcha" i]):not([name$="-response"]), select';
    // Rien d'autre à remplir : la vérification barre la page.
    const barrage = captcha && ![...document.querySelectorAll(saisies)].some(visible);
    return { captcha, barrage, adresse: location.href };
  }

  const lui = () => document.querySelector(`[data-aria-n="${Number(parametres.element)}"]`);

  if (action === 'lire') {
    document.querySelectorAll('[data-aria-n]').forEach((e) => e.removeAttribute('data-aria-n'));
    const elements = [];
    for (const e of document.querySelectorAll(CHOSES)) {
      if (elements.length === 150) break;
      if (!visible(e) || e.disabled) continue;
      e.setAttribute('data-aria-n', String(elements.length + 1));
      elements.push({ n: elements.length + 1, ...decrire(e) });
    }
    return {
      adresse: location.href,
      titre: court(document.title, 200),
      texte: String(document.body?.innerText ?? '').replace(/\n{3,}/g, '\n\n').slice(0, 6000),
      elements,
      captcha: verification(),
    };
  }

  const e = lui();
  if (!e) return { absent: true };
  if (action === 'cible') {
    e.scrollIntoView({ block: 'center', inline: 'center' });
    const r = e.getBoundingClientRect();
    const x = r.left + r.width / 2;
    const y = r.top + r.height / 2;
    // Quelque chose de posé par-dessus recevrait le clic à sa place.
    const dessus = document.elementFromPoint(x, y);
    const couvert = !dessus || !(dessus === e || e.contains(dessus) || dessus.contains(e) || [...(e.labels ?? [])].some((l) => l.contains(dessus)));
    return { ...decrire(e), x, y, couvert, adresse: location.href };
  }
  if (action === 'preparer') {
    const description = decrire(e);
    if (!description.secret) {
      e.focus();
      if (typeof e.select === 'function') e.select();
      else if (e.isContentEditable) getSelection().selectAllChildren(e);
    }
    return { ...description, adresse: location.href };
  }
  if (action === 'choisir') {
    const voulu = String(parametres.option).trim().toLowerCase();
    const option = [...(e.options ?? [])].find((o) => o.text.trim().toLowerCase() === voulu || o.value.toLowerCase() === voulu);
    if (!option) return { absent: true };
    e.value = option.value;
    e.dispatchEvent(new Event('input', { bubbles: true }));
    e.dispatchEvent(new Event('change', { bubbles: true }));
    return { ...decrire(e), adresse: location.href };
  }
  return { absent: true };
})
