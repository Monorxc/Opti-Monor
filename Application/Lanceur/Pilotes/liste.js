// Les pilotes de Battery Hub repris ici, dans son ordre à lui (drivers/index.js). Opti Monor ne fait que lire : ce qui suit est donc écarté.
//   barracuda-x, turtle-beach (récepteurs), GameSir            ouvrent un mode ou une session sur l'appareil
//   compx                                                      pareil : remplacé par compx.js, qui pose seulement la question
//   rapoo                                                      sans son « déverrouillage », que rien n'explique : ces souris sont seulement écoutées
//   bloody, cosmic-byte, rawm, darmoshark (deux récepteurs)    envoient des octets dont le sens n'est pas connu
//   corsair-nxp                                                sa deuxième façon de demander peut être comprise de travers
//   atk-serial, inzone-serial, kraken-serial                   prennent le port série, que le logiciel de la marque perd alors
//   mchose, playstation, generic                               sans lecture ici, déjà lu par Opti Monor, ou réglé à la main
const table = require('battery-hub/drivers/table');

const DOUTEUX = /^(KRUX Drox|PMO |ATK YOGO|Poly BT600|AJAZZ AK820 Pro|DARKRIM|Mouse on 1919|BEITONG)/;
for (const e of table.DEVICES) {
  delete e.wake;                                      // HECATE : un message aux lumières du récepteur pour le réveiller
  if (e.vendorId === 0x1b1c) delete e.fallbackSteps;  // Corsair : une forme de question faite pour d'autres modèles
}
const sauf = (pilote, refuse) => ({ ...pilote, matches: (d) => !refuse(d) && pilote.matches(d) });

const rapoo = require('battery-hub/drivers/rapoo');
const tabled = require('battery-hub/drivers/tabled');
const ECRITES = new Set([0x1413, 0x1414, 0x1417, 0x14a1, 0x14a9, 0x4613, 0x4614, 0x46a1]);   // celles qui recevraient le « déverrouillage »
const muette = (d) => (ECRITES.has(d.productId) ? { ...d, channels: d.channels.filter((c) => !(c.usagePage === 0xff00 && c.usage === 0x0e)) } : d);

module.exports = [
  require('battery-hub/drivers/bytech-8k'),
  require('battery-hub/drivers/kysona'),
  require('./compx'),
  require('battery-hub/drivers/mchose-mouse'),
  require('battery-hub/drivers/sinowealth'),
  require('battery-hub/drivers/beken'),
  require('battery-hub/drivers/bitmouse'),
  require('battery-hub/drivers/yjx'),
  require('battery-hub/drivers/cherry'),
  require('battery-hub/drivers/akko'),
  { ...rapoo, readBattery: (d) => rapoo.readBattery(muette(d)) },
  require('battery-hub/drivers/glorious-v2'),
  require('battery-hub/drivers/gearhub'),
  require('battery-hub/drivers/bytech'),
  require('battery-hub/drivers/msi-gm41'),
  sauf(require('battery-hub/drivers/darmoshark'), (d) => d.productId === 0xff30 || d.productId === 0xff31),
  require('battery-hub/drivers/zowie'),
  sauf(require('battery-hub/drivers/turtle-beach'), (d) => d.productId === 0x5004 || d.productId === 0x5012),
  require('battery-hub/drivers/atk-holtek'),
  require('battery-hub/drivers/rog-omni'),
  require('battery-hub/drivers/hs6209'),
  sauf(tabled, (d) => DOUTEUX.test((table.find(d) || { name: '' }).name)),
  require('battery-hub/drivers/audeze'),
  require('battery-hub/drivers/logitech-f2'),
  require('battery-hub/drivers/pulse3d'),
  require('battery-hub/drivers/razer'),
  require('battery-hub/drivers/inzone'),
  require('battery-hub/drivers/nintendo'),
  sauf(require('battery-hub/drivers/controllers'), (d) => d.vendorId === 0x3537),
  require('battery-hub/drivers/elecom'),
  require('battery-hub/drivers/hidpp'),
];
