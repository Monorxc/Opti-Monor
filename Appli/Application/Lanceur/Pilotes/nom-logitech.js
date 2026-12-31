// Derrière un récepteur Logitech, Windows ne voit qu'un « USB Receiver ». L'appareil lui-même donne son nom et son genre
// quand on le lui demande : fonction 0x0005 de HID++, en lecture seule. Demandé une fois, puis retenu.
const { request, replyTo } = require('battery-hub/drivers/hidpp');
const { exchange } = require('battery-hub/drivers/exchange');

const LOGICIEL = 0x0d;   // notre numéro : les réponses faites aux autres logiciels ne sont pas pour nous
const GENRES = { 0: 'clavier', 2: 'clavier', 3: 'souris', 4: 'souris', 5: 'souris', 8: 'casque', 12: 'manette' };
const connus = new Map();

const canalDe = (a) => a.channels.find((c) => c.usagePage === 0xff00 && c.usage === 0x02) || a.channels.find((c) => c.usagePage === 0xff43 && (c.usage === 0x0202 || c.usage === 0x0302));

module.exports = async function nommer(appareil) {
  if (connus.has(appareil.id)) return connus.get(appareil.id);
  const canal = canalDe(appareil);
  const demander = (place, index, fonction, valeurs) => exchange(canal, request(place, index, fonction, valeurs, LOGICIEL), (r) => replyTo(r, place, index, fonction, LOGICIEL), 400);
  for (const place of appareil.receiver ? [appareil.receiver.slot] : [0xff, 1, 2, 3, 4, 5, 6]) {
    try {
      const [index] = await demander(place, 0, 0, [0x00, 0x05]);
      if (!index) continue;
      const [longueur] = await demander(place, index, 0, []);
      let nom = '';
      while (nom.length < longueur) {
        const morceau = String.fromCharCode(...(await demander(place, index, 1, [nom.length])).slice(0, longueur - nom.length)).replace(/\0.*$/, '');
        if (!morceau) break;
        nom += morceau;
      }
      const [genre] = await demander(place, index, 2, []);
      const lu = { nom: nom.trim(), genre: GENRES[genre] };
      if (lu.nom) { connus.set(appareil.id, lu); return lu; }
    } catch (e) { /* rien à cette place */ }
  }
  return null;
};
