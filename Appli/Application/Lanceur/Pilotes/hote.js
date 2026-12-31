// Fait tourner les pilotes de Battery Hub (github.com/battery-hub/battery-hub, licence MIT) dans Opti Monor.
// Leurs fichiers sont pris tels quels. Ce qu'ils attendent autour d'eux (node-hid, minuteries, petits scripts) est refait ici,
// au-dessus des quelques fonctions « natif » données par Pilotes.cs. Assembler.ps1 en fait un seul fichier : ..\Pilotes.js.
require('./minuteries');
const { groupDevices } = require('battery-hub/catalog');
const { expandReceivers } = require('battery-hub/drivers/lightspeed');
const table = require('battery-hub/drivers/table');

// Dans l'ordre de Battery Hub (drivers/index.js), sans ceux qu'Opti Monor lit déjà lui-même.
const pilotes = require('./liste');
const nommer = require('./nom-logitech');

const GENRES = { mouse: 'souris', keyboard: 'clavier', headset: 'casque', controller: 'manette' };
const DEVINER = [
  ['casque', /headset|headphone|earbud|buds|barracuda|blackshark|kraken|nari|arctis|cloud|maxwell|penrose|casque/i],
  ['clavier', /keyboard|clavier|keypad|tkl|\bk\d{2,3}\b/i],
  ['manette', /controller|gamepad|dualsense|xbox|joy-?con|8bitdo|manette/i],
  ['souris', /mouse|souris|mice|\bmx (master|anywhere)\b|\b(g|gpro) ?\d{3}\b|viper|deathadder|basilisk/i],
];
const DE_PILOTE = {
  mchose: 'casque', audeze: 'casque', 'barracuda-x': 'casque', 'logitech-f2': 'casque', pulse3d: 'casque', inzone: 'casque', 'turtle-beach': 'casque',
  kysona: 'souris', hs6209: 'souris', 'cosmic-byte': 'souris', beken: 'souris', 'mchose-mouse': 'souris', zowie: 'souris', 'msi-gm41': 'souris', nintendo: 'manette', controllers: 'manette', compx: 'clavier',
};
// « USB Receiver », « 2.4G Wireless Device »... ne disent pas de quel appareil il s'agit.
const VAGUE = /^(unknown device|usb[ -]?(device|receiver|dongle)?|(2[.,]4 ?g(hz)?|wireless|nano|gaming|mouse|dongle|receiver|device|dual mode|usb|rf|hid|composite|8k|4k|1k|\W)+)$/i;

function fiche(appareil, pilote) {
  const entree = pilote.id === 'tabled' ? table.find(appareil) : null;
  const nom = (!VAGUE.test(appareil.product) ? appareil.product : entree ? entree.name.replace(/ \(.*\)$/, '') : `${appareil.manufacturer} ${appareil.product}`).trim();
  const genre = GENRES[entree && entree.kind] || GENRES[appareil.deviceType]
    || (DEVINER.find(([, mots]) => mots.test(nom)) || DEVINER.find(([, mots]) => mots.test(entree ? entree.name : '')) || [])[0] || DE_PILOTE[pilote.id] || 'autre';
  return { nom, genre, pilote: pilote.id, modele: appareil.id };
}

let tour = { fini: true, lus: [], notes: [], reconnus: 0 };

async function lire(t, bruts) {
  const contenants = new Map(bruts.map((b) => [b.path, b.contenant || null]));
  const appareils = (await expandReceivers(groupDevices(bruts, (p) => contenants.get(p)), { fresh: false })).filter((a) => !a.expanded);
  // Ce qui passe par le même récepteur est lu l'un après l'autre ; le reste en même temps.
  const files = new Map();
  for (const appareil of appareils) {
    if (appareil.vendorId === 0x3285) continue;   // RIG et Nacon : déjà écartés par Pilotes.cs, mais jamais une fois de trop
    const pilote = pilotes.find((p) => p.matches(appareil));
    if (!pilote) continue;
    t.reconnus++;
    const cle = `${appareil.vendorId}:${appareil.productId}:${appareil.serialNumber}`;
    files.set(cle, [...(files.get(cle) || []), [appareil, pilote]]);
  }
  await Promise.all([...files.values()].map(async (file) => {
    for (const [appareil, pilote] of file) {
      const f = fiche(appareil, pilote);
      try {
        const r = await pilote.readBattery(appareil, null);
        if (r && r.capacity >= 0 && r.capacity <= 100) {
          const vrai = pilote.id === 'hidpp' && (VAGUE.test(appareil.product) || appareil.product === 'Logitech device') ? await nommer(appareil) : null;
          if (r.genre) f.genre = r.genre;
          if (vrai) { f.nom = vrai.nom; f.genre = vrai.genre || f.genre; }
          t.lus.push({ ...f, pourcent: Math.round(r.capacity), charge: r.charging === true });
        } else t.notes.push({ ...f, erreur: 'réponse sans niveau' });
      } catch (e) { t.notes.push({ ...f, erreur: String((e && e.message) || e) }); }   // éteint, en veille, ou pas de réponse
    }
  }));
}

module.exports = {
  commencer(texte) {
    const t = tour = { fini: false, lus: [], notes: [], reconnus: 0 };
    lire(t, JSON.parse(texte)).catch((e) => { t.erreur = String((e && e.stack) || e); }).then(() => { t.fini = true; });
  },
  resultat: () => JSON.stringify(tour),
  fini: () => tour.fini,
};
