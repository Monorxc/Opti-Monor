// Claviers à récepteur Compx (MCHOSE, AULA, VGN...). Battery Hub ouvre une session avant de demander le niveau ; ici, seule la question
// du niveau est posée. Quelques claviers ne répondront donc pas.
const { matches, parseFrame, frame } = require('battery-hub/drivers/compx');
const { exchange } = require('battery-hub/drivers/exchange');
const { readMouse } = require('battery-hub/drivers/kysona');

const canalDe = (a) => a.channels.find((c) => c.usagePage === 0xff02 && (c.usage === undefined || c.usage === 2));
const niveau = (r) => { const lu = parseFrame(r); return lu && !lu.ack ? lu : null; };

module.exports = {
  id: 'compx', matches,
  async readBattery(appareil) {
    let echec;
    for (const forme of [0x01, 0x00]) {
      try {
        const lu = await exchange(canalDe(appareil), frame(0x4a, forme), niveau, 1200);
        if (lu.offline) throw new Error('keyboard is off');
        return lu;
      } catch (e) { echec = e; if (/ is off$/.test(e.message)) throw e; }
    }
    if (appareil.vendorId === 0x3554) return { ...(await readMouse(appareil)), genre: 'souris' };   // ce récepteur sert aussi à des souris
    throw echec;
  },
};
