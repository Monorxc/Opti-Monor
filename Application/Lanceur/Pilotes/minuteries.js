// setTimeout : Chakra n'en a pas. Pilotes.cs appelle « avancer » jusqu'à la fin du tour.
const global = (0, eval)('this');
const prevues = new Map();
let numero = 0;
global.setTimeout = (suite, delai = 0, ...reste) => { prevues.set(++numero, { quand: Date.now() + Math.max(0, delai), suite, reste }); return numero; };
global.clearTimeout = (n) => { prevues.delete(n); };
global.console = { log() {}, warn() {}, error() {} };
global.process = { platform: 'win32', env: {} };
global.__dirname = '';
// Lance ce qui est dû. Rend l'attente jusqu'à la prochaine échéance, en millisecondes, ou -1 s'il n'y en a plus.
global.avancer = () => {
  const dus = [...prevues].filter(([, m]) => m.quand <= Date.now()).sort((a, b) => a[1].quand - b[1].quand);
  for (const [n, m] of dus) if (prevues.delete(n)) m.suite(...m.reste);
  return prevues.size ? Math.max(0, Math.min(...[...prevues.values()].map((m) => m.quand)) - Date.now()) : -1;
};
// Seulement Buffer.from(texte, 'hex').
global.Buffer = { from: (texte) => (String(texte).match(/../g) || []).map((h) => parseInt(h, 16)) };
