// Battery Hub passe par quatre petits scripts PowerShell pour ce que node-hid ne sait pas faire. Ici, c'est fait directement, sans rien lancer.
/* global natif */
const session = require('battery-hub/session');
const pause = (ms) => new Promise((suite) => { setTimeout(suite, ms); });
const deHexa = (h) => String.fromCharCode(...(h.match(/../g) || []).map((x) => parseInt(x, 16)));
const enHexa = (t) => Array.from(t, (c) => c.charCodeAt(0).toString(16).padStart(2, '0')).join('');

const SCRIPTS = {
  // Pose une question, puis redemande l'état plusieurs fois.
  async 'input-report.ps1'([chemin, question, taille, numero, attente = 2500]) {
    const lignes = [], complet = deHexa(question).padEnd(Number(taille), '\0');
    const f = await session.acquire(chemin);
    await session.write(chemin, f, Array.from(complet, (c) => c.charCodeAt(0)));
    for (const fin = Date.now() + Number(attente); Date.now() < fin;) {
      await pause(50);
      const r = natif.lireEntree(chemin, Number(numero), Number(taille));
      if (r && r.charCodeAt(1) > 0) lignes.push(enHexa(r));
    }
    return lignes.join('\n');
  },
  async 'output-report.ps1'([chemin, questions]) {
    let envoyes = 0;
    for (const q of questions.split(',')) { if (natif.ecrireSortie(chemin, deHexa(q))) envoyes++; await pause(60); }
    if (!envoyes) throw Object.assign(new Error('refus'), { code: 3 });
    return `sent ${envoyes}`;
  },
  async 'get-input-report.ps1'([chemin, numero, taille]) {
    const r = natif.lireEntree(chemin, Number(numero), Number(taille));
    if (r === undefined) throw Object.assign(new Error('refus'), { code: 3 });
    return enHexa(r);
  },
  async 'listen-input.ps1'([chemin, attente = 5500]) {
    const lignes = [], f = await session.acquire(chemin);
    for (const fin = Date.now() + Number(attente); Date.now() < fin;) {
      const r = await session.read(chemin, f, Math.max(1, fin - Date.now()));
      if (r.length) lignes.push(r.map((o) => o.toString(16).padStart(2, '0')).join(''));
    }
    return lignes.join('\n');
  },
};

module.exports = {
  execFile(programme, arguments_, options, suite) {
    const place = arguments_.indexOf('-File');
    const script = place < 0 ? null : SCRIPTS[String(arguments_[place + 1]).split(/[\\/]/).pop()];
    (script ? script(arguments_.slice(place + 2)) : Promise.reject(new Error('indisponible'))).then((texte) => suite(null, texte, ''), (e) => suite(e, '', ''));
  },
};
