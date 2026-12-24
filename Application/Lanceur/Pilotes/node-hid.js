// Ce que session.js attend de node-hid. Les octets passent en texte, un caractère par octet.
/* global natif */
const octets = (texte) => Array.from(texte, (c) => c.charCodeAt(0));
const texte = (liste) => String.fromCharCode(...liste);
const pause = (ms) => new Promise((suite) => { setTimeout(suite, ms); });

class HIDAsync {
  static async open(chemin) {
    const n = natif.ouvrir(chemin);
    if (n < 0) throw new Error(`cannot open device with path ${chemin}`);
    return Object.assign(new HIDAsync(), { n });
  }
  // Par petits coups, pour que deux lectures avancent ensemble.
  async read(attente = 0) {
    const fin = Date.now() + attente;
    for (;;) {
      const recu = natif.lire(this.n);
      if (recu === undefined) throw new Error('could not read from HID device');
      if (recu) return octets(recu);
      if (Date.now() >= fin) return [];
      await pause(4);
    }
  }
  async write(liste) { if (!natif.ecrire(this.n, texte(liste))) throw new Error('Cannot write to hid device'); return liste.length; }
  async getFeatureReport(numero, taille) {
    const recu = natif.lireFonction(this.n, numero, taille);
    if (recu === undefined) throw new Error('could not get feature report from device');
    return octets(recu);
  }
  async sendFeatureReport(liste) { if (!natif.ecrireFonction(this.n, texte(liste))) throw new Error('could not send feature report to device'); return liste.length; }
  async close() { natif.fermer(this.n); }
}

module.exports = { HIDAsync, devicesAsync: async () => [] };
