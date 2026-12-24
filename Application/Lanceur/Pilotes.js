/*! Fichier assemblé par Pilotes\Assembler.ps1 : ne pas le modifier à la main.
Pilotes de batterie de Battery Hub, https://github.com/battery-hub/battery-hub

MIT License

Copyright (c) 2026 Battery Hub contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/
if (![].flat) Object.defineProperty(Array.prototype, "flat", { value() { return [].concat(...this); } });
if (![].flatMap) Object.defineProperty(Array.prototype, "flatMap", { value(f) { return [].concat(...this.map(f)); } });
var pilotes = (() => {
  var __defProp = Object.defineProperty;
  var __defProps = Object.defineProperties;
  var __getOwnPropDescs = Object.getOwnPropertyDescriptors;
  var __getOwnPropNames = Object.getOwnPropertyNames;
  var __getOwnPropSymbols = Object.getOwnPropertySymbols;
  var __hasOwnProp = Object.prototype.hasOwnProperty;
  var __propIsEnum = Object.prototype.propertyIsEnumerable;
  var __defNormalProp = (obj, key, value) => key in obj ? __defProp(obj, key, { enumerable: true, configurable: true, writable: true, value }) : obj[key] = value;
  var __spreadValues = (a, b) => {
    for (var prop in b || (b = {}))
      if (__hasOwnProp.call(b, prop))
        __defNormalProp(a, prop, b[prop]);
    if (__getOwnPropSymbols)
      for (var prop of __getOwnPropSymbols(b)) {
        if (__propIsEnum.call(b, prop))
          __defNormalProp(a, prop, b[prop]);
      }
    return a;
  };
  var __spreadProps = (a, b) => __defProps(a, __getOwnPropDescs(b));
  var __objRest = (source, exclude) => {
    var target = {};
    for (var prop in source)
      if (__hasOwnProp.call(source, prop) && exclude.indexOf(prop) < 0)
        target[prop] = source[prop];
    if (source != null && __getOwnPropSymbols)
      for (var prop of __getOwnPropSymbols(source)) {
        if (exclude.indexOf(prop) < 0 && __propIsEnum.call(source, prop))
          target[prop] = source[prop];
      }
    return target;
  };
  var __commonJS = (cb, mod) => function __require() {
    return mod || (0, cb[__getOwnPropNames(cb)[0]])((mod = { exports: {} }).exports, mod), mod.exports;
  };

  // Pilotes/minuteries.js
  var require_minuteries = __commonJS({
    "Pilotes/minuteries.js"() {
      var global = (0, eval)("this");
      var prevues = /* @__PURE__ */ new Map();
      var numero = 0;
      global.setTimeout = (suite, delai = 0, ...reste) => {
        prevues.set(++numero, { quand: Date.now() + Math.max(0, delai), suite, reste });
        return numero;
      };
      global.clearTimeout = (n) => {
        prevues.delete(n);
      };
      global.console = { log() {
      }, warn() {
      }, error() {
      } };
      global.process = { platform: "win32", env: {} };
      global.__dirname = "";
      global.avancer = () => {
        const dus = [...prevues].filter(([, m]) => m.quand <= Date.now()).sort((a, b) => a[1].quand - b[1].quand);
        for (const [n, m] of dus) if (prevues.delete(n)) m.suite(...m.reste);
        return prevues.size ? Math.max(0, Math.min(...[...prevues.values()].map((m) => m.quand)) - Date.now()) : -1;
      };
      global.Buffer = { from: (texte) => (String(texte).match(/../g) || []).map((h) => parseInt(h, 16)) };
    }
  });

  // Pilotes/node-hid.js
  var require_node_hid = __commonJS({
    "Pilotes/node-hid.js"(exports, module) {
      var octets = (texte2) => Array.from(texte2, (c) => c.charCodeAt(0));
      var texte = (liste) => String.fromCharCode(...liste);
      var pause = (ms) => new Promise((suite) => {
        setTimeout(suite, ms);
      });
      var HIDAsync = class _HIDAsync {
        static async open(chemin) {
          const n = natif.ouvrir(chemin);
          if (n < 0) throw new Error(`cannot open device with path ${chemin}`);
          return Object.assign(new _HIDAsync(), { n });
        }
        // Par petits coups, pour que deux lectures avancent ensemble.
        async read(attente = 0) {
          const fin = Date.now() + attente;
          for (; ; ) {
            const recu = natif.lire(this.n);
            if (recu === void 0) throw new Error("could not read from HID device");
            if (recu) return octets(recu);
            if (Date.now() >= fin) return [];
            await pause(4);
          }
        }
        async write(liste) {
          if (!natif.ecrire(this.n, texte(liste))) throw new Error("Cannot write to hid device");
          return liste.length;
        }
        async getFeatureReport(numero, taille) {
          const recu = natif.lireFonction(this.n, numero, taille);
          if (recu === void 0) throw new Error("could not get feature report from device");
          return octets(recu);
        }
        async sendFeatureReport(liste) {
          if (!natif.ecrireFonction(this.n, texte(liste))) throw new Error("could not send feature report to device");
          return liste.length;
        }
        async close() {
          natif.fermer(this.n);
        }
      };
      module.exports = { HIDAsync, devicesAsync: async () => [] };
    }
  });

  // battery-hub/drivers/razer-devices.js
  var require_razer_devices = __commonJS({
    "battery-hub/drivers/razer-devices.js"(exports, module) {
      module.exports = [
        [31, 255, "naga epic"],
        [36, 255, "mamba 2012 wired"],
        [37, 255, "mamba 2012 wireless"],
        [50, 255, "ouroboros"],
        [62, 255, "naga epic chroma"],
        [63, 255, "naga epic chroma dock"],
        [68, 255, "mamba wired"],
        [69, 255, "mamba wireless"],
        [89, 63, "lancehead wired"],
        [90, 63, "lancehead wireless"],
        [98, 31, "atheris receiver"],
        [111, 63, "lancehead wireless receiver"],
        [112, 63, "lancehead wireless wired"],
        [114, 63, "mamba wireless receiver"],
        [115, 63, "mamba wireless wired"],
        [119, 31, "pro click receiver"],
        [122, 255, "viper ultimate wired"],
        [123, 255, "viper ultimate wireless"],
        [124, 63, "deathadder v2 pro wired"],
        [125, 63, "deathadder v2 pro wireless"],
        [128, 31, "pro click wired"],
        [131, 255, "basilisk x hyperspeed"],
        [134, 31, "basilisk ultimate wired"],
        [136, 31, "basilisk ultimate receiver"],
        [143, 31, "naga pro wired"],
        [144, 31, "naga pro wireless"],
        [148, 31, "orochi v2 receiver"],
        [149, 31, "orochi v2 bluetooth"],
        [154, 31, "pro click mini receiver"],
        [156, 31, "deathadder v2 x hyperspeed"],
        [158, 31, "viper mini se wired"],
        [159, 31, "viper mini se wireless"],
        // Mouse Dock Pro (issue #336): the docked mouse answers through it, tid 0x1F on interface 0 (owner's
        // hidapi probe with a Basilisk V3 Pro; openrazer PR #2817). Confirmed in Battery Hub by its owner (2.0.12).
        [164, 31, "mouse dock pro"],
        [165, 31, "viper v2 pro wired"],
        [166, 31, "viper v2 pro wireless"],
        [167, 31, "naga v2 pro wired"],
        [168, 31, "naga v2 pro wireless"],
        [170, 31, "basilisk v3 pro wired"],
        [171, 31, "basilisk v3 pro wireless"],
        [175, 31, "cobra pro wired"],
        [176, 31, "cobra pro wireless"],
        [179, 31, "hyperpolling wireless dongle"],
        [180, 31, "naga v2 hyperspeed receiver"],
        [182, 31, "deathadder v3 pro wired"],
        [183, 31, "deathadder v3 pro wireless"],
        [184, 31, "viper v3 hyperspeed"],
        [185, 31, "basilisk v3 x hyperspeed"],
        [190, 31, "deathadder v4 pro wired"],
        [191, 31, "deathadder v4 pro wireless"],
        [192, 31, "viper v3 pro wired"],
        [193, 31, "viper v3 pro wireless"],
        [194, 31, "deathadder v3 pro wired alt"],
        [195, 31, "deathadder v3 pro wireless alt"],
        [196, 31, "deathadder v3 hyperspeed wired"],
        [197, 31, "deathadder v3 hyperspeed wireless"],
        [199, 31, "pro click v2 vertical edition wired"],
        [200, 31, "pro click v2 vertical edition wireless"],
        [204, 31, "basilisk v3 pro 35k wired"],
        [205, 31, "basilisk v3 pro 35k wireless"],
        [208, 31, "pro click v2 wired"],
        [209, 31, "pro click v2 wireless"],
        [211, 31, "basilisk mobile wired"],
        [212, 31, "basilisk mobile receiver"],
        [214, 31, "basilisk v3 pro 35k phantom green edition wired"],
        [215, 31, "basilisk v3 pro 35k phantom green edition wireless"],
        [218, 31, "cobra hyperspeed wired"],
        [219, 31, "cobra hyperspeed wireless"],
        [222, 31, "viper v3 pro se wired"],
        [223, 31, "viper v3 pro se wireless"],
        [224, 31, "orochi v2 (2026) receiver"],
        // OpenRazer master (PR #2893)
        // From open OpenRazer PRs, each tested on the mouse by its author: Basilisk V4 Pro (#2975; HaloBattery
        // #514, 53 % = Synapse), Basilisk V4 HyperSpeed (#2959), Naga V3 Pro (#2904).
        [226, 31, "basilisk v4 pro wired"],
        [227, 31, "basilisk v4 pro receiver"],
        [231, 31, "naga v3 pro wired"],
        [232, 31, "naga v3 pro hyperspeed"],
        [234, 31, "basilisk v4 hyperspeed receiver"],
        [235, 31, "basilisk v4 hyperspeed wired"],
        // Not in OpenRazer yet (issue #56); the transaction id follows the Viper V3 Pro.
        [229, 31, "viper v4 pro wired"],
        [230, 31, "viper v4 pro wireless"],
        [600, 31, "blackwidow v3 mini hyperspeed wired"],
        [602, 63, "blackwidow v3 pro wired"],
        // OpenRazer's charge level uses 0x3f for this one only
        [604, 159, "blackwidow v3 pro wireless"],
        [625, 159, "blackwidow v3 mini hyperspeed wireless"],
        [656, 159, "deathstalker v2 pro wireless"],
        [658, 31, "deathstalker v2 pro wired"],
        [662, 159, "deathstalker v2 pro tkl wireless"],
        [664, 31, "deathstalker v2 pro tkl wired"],
        [697, 31, "blackwidow v4 mini hyperspeed wired"],
        [698, 159, "blackwidow v4 mini hyperspeed wireless"],
        [717, 31, "joro"],
        [722, 159, "blackwidow v4 low profile tenkeyless hyperspeed wireless"],
        [724, 31, "blackwidow v4 low profile tenkeyless hyperspeed wired"],
        [725, 159, "blackwidow v4 tenkeyless hyperspeed wireless"],
        [727, 31, "blackwidow v4 tenkeyless hyperspeed wired"]
      ];
    }
  });

  // battery-hub/session.js
  var require_session = __commonJS({
    "battery-hub/session.js"(exports, module) {
      var HID = require_node_hid();
      var MAX_QUEUED_FRAMES = 64;
      var sessions = /* @__PURE__ */ new Map();
      var pending = /* @__PURE__ */ new Set();
      function acquire(path) {
        let opening = sessions.get(path);
        if (!opening) {
          opening = HID.HIDAsync.open(path);
          sessions.set(path, opening);
          opening.catch(() => {
            if (sessions.get(path) === opening) sessions.delete(path);
          });
        }
        return opening;
      }
      async function read(path, dev, timeoutMs) {
        try {
          const frame = Array.from(await dev.read(timeoutMs));
          if (frame.length === 0) pending.add(path);
          else pending.delete(path);
          return frame;
        } catch (e) {
          pending.delete(path);
          sessions.delete(path);
          dev.close().catch(() => {
          });
          throw e;
        }
      }
      async function readQueued(path, dev) {
        const frames = [];
        while (frames.length < MAX_QUEUED_FRAMES) {
          const frame = await read(path, dev, 0);
          if (frame.length === 0) break;
          frames.push(frame);
        }
        return frames;
      }
      function drop(path, dev) {
        sessions.delete(path);
        if (!pending.has(path)) dev.close().catch(() => {
        });
      }
      async function write(path, dev, bytes) {
        try {
          await dev.write(bytes);
        } catch (e) {
          drop(path, dev);
          throw e;
        }
      }
      async function getFeatureReport(path, dev, reportId, length) {
        try {
          return Array.from(await dev.getFeatureReport(reportId, length));
        } catch (e) {
          drop(path, dev);
          throw e;
        }
      }
      async function sendFeatureReport(path, dev, bytes) {
        try {
          return await dev.sendFeatureReport(bytes);
        } catch (e) {
          drop(path, dev);
          throw e;
        }
      }
      var locks = /* @__PURE__ */ new Map();
      function serialize(key, fn) {
        const run = (locks.get(key) || Promise.resolve()).then(fn, fn);
        const tail = run.catch(() => {
        });
        locks.set(key, tail);
        tail.then(() => {
          if (locks.get(key) === tail) locks.delete(key);
        });
        return run;
      }
      module.exports = { acquire, read, readQueued, write, getFeatureReport, sendFeatureReport, serialize };
    }
  });

  // Pilotes/child_process.js
  var require_child_process = __commonJS({
    "Pilotes/child_process.js"(exports, module) {
      var session = require_session();
      var pause = (ms) => new Promise((suite) => {
        setTimeout(suite, ms);
      });
      var deHexa = (h) => String.fromCharCode(...(h.match(/../g) || []).map((x) => parseInt(x, 16)));
      var enHexa = (t) => Array.from(t, (c) => c.charCodeAt(0).toString(16).padStart(2, "0")).join("");
      var SCRIPTS = {
        // Pose une question, puis redemande l'état plusieurs fois.
        async "input-report.ps1"([chemin, question, taille, numero, attente = 2500]) {
          const lignes = [], complet = deHexa(question).padEnd(Number(taille), "\0");
          const f = await session.acquire(chemin);
          await session.write(chemin, f, Array.from(complet, (c) => c.charCodeAt(0)));
          for (const fin = Date.now() + Number(attente); Date.now() < fin; ) {
            await pause(50);
            const r = natif.lireEntree(chemin, Number(numero), Number(taille));
            if (r && r.charCodeAt(1) > 0) lignes.push(enHexa(r));
          }
          return lignes.join("\n");
        },
        async "output-report.ps1"([chemin, questions]) {
          let envoyes = 0;
          for (const q of questions.split(",")) {
            if (natif.ecrireSortie(chemin, deHexa(q))) envoyes++;
            await pause(60);
          }
          if (!envoyes) throw Object.assign(new Error("refus"), { code: 3 });
          return `sent ${envoyes}`;
        },
        async "get-input-report.ps1"([chemin, numero, taille]) {
          const r = natif.lireEntree(chemin, Number(numero), Number(taille));
          if (r === void 0) throw Object.assign(new Error("refus"), { code: 3 });
          return enHexa(r);
        },
        async "listen-input.ps1"([chemin, attente = 5500]) {
          const lignes = [], f = await session.acquire(chemin);
          for (const fin = Date.now() + Number(attente); Date.now() < fin; ) {
            const r = await session.read(chemin, f, Math.max(1, fin - Date.now()));
            if (r.length) lignes.push(r.map((o) => o.toString(16).padStart(2, "0")).join(""));
          }
          return lignes.join("\n");
        }
      };
      module.exports = {
        execFile(programme, arguments_, options, suite) {
          const place = arguments_.indexOf("-File");
          const script = place < 0 ? null : SCRIPTS[String(arguments_[place + 1]).split(/[\\/]/).pop()];
          (script ? script(arguments_.slice(place + 2)) : Promise.reject(new Error("indisponible"))).then((texte) => suite(null, texte, ""), (e) => suite(e, "", ""));
        }
      };
    }
  });

  // battery-hub/catalog.js
  var require_catalog = __commonJS({
    "battery-hub/catalog.js"(exports, module) {
      var HID = require_node_hid();
      var RAZER_DEVICES = require_razer_devices();
      function fallbackName(info) {
        const razer = info.vendorId === 5426 && RAZER_DEVICES.find(([pid]) => pid === info.productId);
        if (!razer) return "Unknown device";
        return `Razer ${razer[2].replace(/\b\w/g, (c) => c.toUpperCase())}`;
      }
      var ENUM_HID = "HKLM\\SYSTEM\\CurrentControlSet\\Enum\\HID";
      var containers = /* @__PURE__ */ new Map();
      function instanceOfPath(path) {
        const parts = String(path || "").split("#");
        if (parts.length < 3 || !/hid$/i.test(parts[0])) return null;
        return `HID\\${parts[1]}\\${parts[2]}`.toUpperCase();
      }
      function parseContainers(text) {
        const byInstance = /* @__PURE__ */ new Map();
        let instance = null;
        for (const line of String(text || "").split(/\r?\n/)) {
          const key = /\\Enum\\(HID\\.+)$/i.exec(line.trim());
          if (key) {
            instance = key[1].toUpperCase();
            continue;
          }
          const value = /^\s+ContainerID\s+REG_SZ\s+\{?([0-9a-f-]+)\}?\s*$/i.exec(line);
          if (value && instance) byInstance.set(instance, value[1].toLowerCase());
        }
        return byInstance;
      }
      function queryContainers() {
        return new Promise((resolve) => {
          if (process.platform !== "win32") return resolve(/* @__PURE__ */ new Map());
          require_child_process().execFile(
            "reg",
            ["query", ENUM_HID, "/s", "/v", "ContainerID"],
            { windowsHide: true, timeout: 5e3, maxBuffer: 8 * 1024 * 1024 },
            (err, stdout) => resolve(parseContainers(stdout))
          );
        });
      }
      async function containersOf(paths) {
        if (paths.some((p) => !containers.has(p))) {
          const byInstance = await queryContainers();
          for (const p of paths) {
            if (!containers.has(p)) containers.set(p, byInstance.get(instanceOfPath(p)) || null);
          }
        }
        return containers;
      }
      function keyOf(info, containerOf, withSerial = /* @__PURE__ */ new Set()) {
        const base = `${info.vendorId}:${info.productId}:`;
        if (info.serialNumber) return base + info.serialNumber;
        if (withSerial.has(base)) return base;
        const container = containerOf(info.path);
        return container ? `${base}~${container.replace(/-/g, "").slice(0, 12)}` : base;
      }
      async function listLogicalDevices() {
        const raw = await HID.devicesAsync();
        const known = await containersOf(raw.filter((info) => !info.serialNumber).map((info) => info.path));
        return groupDevices(raw, (path) => known.get(path) || null);
      }
      function groupDevices(raw, containerOf) {
        const groups = /* @__PURE__ */ new Map();
        const withSerial = new Set(raw.filter((info) => info.serialNumber).map((info) => `${info.vendorId}:${info.productId}:`));
        for (const info of raw) {
          const key = keyOf(info, containerOf, withSerial);
          if (!groups.has(key)) {
            groups.set(key, {
              id: key,
              vendorId: info.vendorId,
              productId: info.productId,
              product: ((info.product || "").trim() || fallbackName(info)).replace(/_/g, " "),
              manufacturer: info.manufacturer || "",
              serialNumber: info.serialNumber || "",
              channels: []
            });
          }
          groups.get(key).channels.push({
            path: info.path,
            usagePage: info.usagePage,
            usage: info.usage,
            interface: info.interface
          });
        }
        shareSerialless(groups);
        return Array.from(groups.values());
      }
      function shareSerialless(groups) {
        const all = Array.from(groups.values());
        for (const bare of all.filter((g) => !g.serialNumber)) {
          const named = all.filter((g) => g !== bare && g.serialNumber && g.vendorId === bare.vendorId && g.productId === bare.productId);
          if (named.length !== 1) continue;
          const [into] = named;
          const has = (c) => into.channels.some((o) => o.path === c.path || o.usagePage === c.usagePage && o.usage === c.usage && o.interface === c.interface);
          for (const c of bare.channels) if (!has(c)) into.channels.push(__spreadValues({}, c));
        }
      }
      function findChannel(logicalDevice, usagePage, usage) {
        const onPage = logicalDevice.channels.filter((c) => c.usagePage === usagePage);
        return onPage.find((c) => c.usage === usage) || onPage[0];
      }
      module.exports = { fallbackName, listLogicalDevices, groupDevices, parseContainers, instanceOfPath, findChannel, shareSerialless };
    }
  });

  // battery-hub/drivers/lightspeed.js
  var require_lightspeed = __commonJS({
    "battery-hub/drivers/lightspeed.js"(exports, module) {
      var session = require_session();
      var LOGITECH = 1133;
      var BOLT = 50504;
      var RECEIVER_PIDS = [50503, BOLT];
      var SINGLE_RECEIVER_PIDS = [50489, 50495, 50499];
      var isSingleReceiver = (device) => device.vendorId === LOGITECH && SINGLE_RECEIVER_PIDS.includes(device.productId);
      var KINDS = { 1: "Logitech keyboard", 2: "Logitech mouse" };
      var DEVICE_TYPES = { 1: "keyboard", 2: "mouse" };
      var hasChannel = (device, usage) => device.channels.some((c) => c.usagePage === 65280 && c.usage === usage);
      function isTarget(device) {
        return device.vendorId === LOGITECH && RECEIVER_PIDS.includes(device.productId) && hasChannel(device, 1) && hasChannel(device, 2);
      }
      var WINDOWS_COLLECTION = /&col[0-9a-f]+#([^#]+)&[0-9a-f]{4}#/i;
      var interfaceOf = (path) => {
        const m = WINDOWS_COLLECTION.exec(String(path));
        return m ? m[1].toLowerCase() : "";
      };
      function receiversOf(device) {
        const longs = device.channels.filter((c) => c.usagePage === 65280 && c.usage === 2);
        if (longs.length < 2) return [{ receiver: device, key: device.id }];
        const groups = /* @__PURE__ */ new Map();
        for (const c of device.channels) {
          const k = interfaceOf(c.path);
          if (!groups.has(k)) groups.set(k, []);
          groups.get(k).push(c);
        }
        const parts = [...groups.entries()].map(([k, channels]) => ({ receiver: __spreadProps(__spreadValues({}, device), { channels }), key: `${device.id}|${k}` })).filter(({ receiver }) => isTarget(receiver));
        return parts.length ? parts : [{ receiver: device, key: device.id }];
      }
      function parsePairing(params) {
        const wpid = params[3] << 8 | params[4];
        if (!wpid) return null;
        return { wpid, kind: params[7] };
      }
      function parseBoltPairing(params) {
        if (params.length < 4) return null;
        const wpid = params[3] << 8 | params[2];
        if (!wpid) return null;
        return { wpid, kind: params[1] & 15 };
      }
      function parseBoltName(params) {
        const length = Math.min(14, params[2] || 0);
        if (!length || params.length < 3 + length) return null;
        return String.fromCharCode(...params.slice(3, 3 + length)).replace(/\0+$/, "") || null;
      }
      function parseName(params) {
        const length = params[1];
        if (!length || params.length < 2 + length) return null;
        return String.fromCharCode(...params.slice(2, 2 + length));
      }
      var wpidHex = (wpid) => wpid.toString(16).padStart(4, "0");
      function childOf(parent, { slot, wpid, kind, name }) {
        const _a = parent, { expanded } = _a, base = __objRest(_a, ["expanded"]);
        const child = __spreadProps(__spreadValues({}, base), {
          id: `${parent.id}:${wpidHex(wpid)}`,
          product: name || KINDS[kind] || "Logitech device",
          receiver: { slot, wpid, kind }
        });
        if (DEVICE_TYPES[kind]) child.deviceType = DEVICE_TYPES[kind];
        return child;
      }
      var locks = /* @__PURE__ */ new Map();
      function serialize(key, fn) {
        const run = (locks.get(key) || Promise.resolve()).then(fn, fn);
        const tail = run.catch(() => {
        });
        locks.set(key, tail);
        tail.then(() => {
          if (locks.get(key) === tail) locks.delete(key);
        });
        return run;
      }
      var SLOTS = [1, 2, 3, 4, 5, 6];
      var PAIRING = 32;
      var NAME = 64;
      var REGISTER_ERROR = /^register error/;
      var TIMEOUT = /^timeout/;
      var UNIFYING_LAYOUT = { pairing: (slot) => [PAIRING + slot - 1], name: (slot) => [NAME + slot - 1], parsePairing, parseName };
      var BOLT_LAYOUT = { pairing: (slot) => [80 + slot], name: (slot) => [96 + slot, 1], parsePairing: parseBoltPairing, parseName: parseBoltName };
      var layoutOf = (device) => device.productId === BOLT ? BOLT_LAYOUT : UNIFYING_LAYOUT;
      async function scanReceiver(ask, layout = UNIFYING_LAYOUT) {
        let answered = false;
        const devices = [];
        const timedOut = [];
        for (const slot of SLOTS) {
          let pairing;
          try {
            pairing = layout.parsePairing(await ask(...layout.pairing(slot)));
            answered = true;
          } catch (e) {
            if (REGISTER_ERROR.test(e.message)) answered = true;
            else if (TIMEOUT.test(e.message)) timedOut.push(slot);
            else return { answered: false, devices: [], timedOut: [] };
            continue;
          }
          if (!pairing) continue;
          let name = null;
          try {
            name = layout.parseName(await ask(...layout.name(slot)));
          } catch (_) {
          }
          devices.push(__spreadProps(__spreadValues({ slot }, pairing), { name }));
        }
        return { answered, devices, timedOut };
      }
      var cache = /* @__PURE__ */ new Map();
      var SHORT = 16;
      var LONG = 17;
      var RECEIVER_INDEX = 255;
      var GET_LONG_REGISTER = 131;
      var PAIRING_REGISTER = 181;
      var ERROR = 143;
      var REPLY_MS = 400;
      var READ_SLICE_MS = 50;
      var request = (sub, p1 = 0) => [SHORT, RECEIVER_INDEX, GET_LONG_REGISTER, PAIRING_REGISTER, sub, p1, 0];
      function replyTo(frame, sub) {
        if (frame.length < 6 || frame[1] !== RECEIVER_INDEX) return null;
        if (frame[0] === SHORT && frame[2] === ERROR && frame[3] === GET_LONG_REGISTER && frame[4] === PAIRING_REGISTER) {
          throw new Error(`register error ${frame[5]}`);
        }
        if (frame[0] !== LONG || frame[2] !== GET_LONG_REGISTER || frame[3] !== PAIRING_REGISTER || frame[4] !== sub) return null;
        return frame.slice(4);
      }
      var channelOf = (device, usage) => device.channels.find((c) => c.usagePage === 65280 && c.usage === usage);
      function realAsk(parent) {
        const short = channelOf(parent, 1);
        const long = channelOf(parent, 2);
        return async (sub, p1 = 0) => {
          const ends = [[short.path, await session.acquire(short.path)], [long.path, await session.acquire(long.path)]];
          for (const [path, dev] of ends) await session.readQueued(path, dev);
          await session.write(short.path, ends[0][1], request(sub, p1));
          const deadline = Date.now() + REPLY_MS;
          while (Date.now() < deadline) {
            for (const [path, dev] of ends) {
              const frame = await session.read(path, dev, READ_SLICE_MS);
              if (!frame.length) continue;
              const params = replyTo(frame, sub);
              if (params) return params;
            }
          }
          throw new Error("timeout waiting for register reply");
        };
      }
      async function expandReceivers(devices, { fresh = false, ask = realAsk } = {}) {
        const present = new Set(devices.filter(isTarget).flatMap((d) => receiversOf(d).map((r) => r.key)));
        for (const key of cache.keys()) {
          if (!present.has(key)) cache.delete(key);
        }
        const out = [];
        for (const device of devices) {
          if (!isTarget(device)) {
            out.push(device);
            continue;
          }
          const children = [];
          for (const { receiver, key } of receiversOf(device)) {
            if (fresh || !cache.has(key)) {
              const scan = await serialize(channelOf(receiver, 2).path, () => scanReceiver(ask(receiver), layoutOf(receiver))).catch(() => ({ answered: false }));
              if (scan.answered) {
                const kept = (cache.get(key) || []).filter((d) => scan.timedOut.includes(d.slot) && !scan.devices.some((f) => f.wpid === d.wpid));
                const found = [...scan.devices, ...kept].sort((a, b) => a.slot - b.slot);
                if (found.length) cache.set(key, found);
                else cache.delete(key);
              }
            }
            for (const f of cache.get(key) || []) {
              const child = childOf(receiver, f);
              if (!children.some((c) => c.id === child.id)) children.push(child);
            }
          }
          if (!children.length) {
            out.push(device);
            continue;
          }
          out.push(__spreadProps(__spreadValues({}, device), { expanded: true }), ...children);
        }
        return out;
      }
      function _reset() {
        cache.clear();
        locks.clear();
      }
      module.exports = {
        RECEIVER_PIDS,
        SINGLE_RECEIVER_PIDS,
        isSingleReceiver,
        isTarget,
        parsePairing,
        parseName,
        parseBoltPairing,
        parseBoltName,
        childOf,
        receiversOf,
        serialize,
        scanReceiver,
        expandReceivers,
        request,
        replyTo,
        _reset
      };
    }
  });

  // battery-hub/drivers/exchange.js
  var require_exchange = __commonJS({
    "battery-hub/drivers/exchange.js"(exports, module) {
      var session = require_session();
      var READ_SLICE_MS = 100;
      function pad(bytes, length) {
        return bytes.concat(new Array(Math.max(0, length - bytes.length)).fill(0));
      }
      async function exchange(channel, request, accept, timeoutMs = 1500) {
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        await session.write(channel.path, dev, request);
        const deadline = Date.now() + timeoutMs;
        while (Date.now() < deadline) {
          const frame = await session.read(channel.path, dev, READ_SLICE_MS);
          if (frame.length === 0) continue;
          const result = accept(frame);
          if (result !== null && result !== void 0) return result;
        }
        throw new Error("timeout waiting for battery response");
      }
      function scale(value, min, max) {
        return Math.round(Math.min(100, Math.max(0, (value - min) * 100 / (max - min))));
      }
      function fromVoltage(mv, points) {
        if (mv >= points[0][0]) return points[0][1];
        for (let i = 1; i < points.length; i++) {
          const [v, p] = points[i];
          if (mv >= v) {
            const [hiV, hiP] = points[i - 1];
            return Math.round(p + (mv - v) * (hiP - p) / (hiV - v));
          }
        }
        return 0;
      }
      module.exports = { exchange, pad, scale, fromVoltage };
    }
  });

  // battery-hub/drivers/table.js
  var require_table = __commonJS({
    "battery-hub/drivers/table.js"(exports, module) {
      var { pad, scale, fromVoltage } = require_exchange();
      var OFFLINE = { offline: true };
      var redragonPower = (f) => f[0] !== 5 || f[1] !== 144 || f[2] !== 16 && f[2] !== 17 || f[3] < 1 || f[3] > 100 ? null : { capacity: f[3], charging: f[2] === 16 && f[3] < 100 };
      var evisionPower = (rid) => ({
        request: pad([rid, 1, 0, 26], 64),
        parse: (f) => f.length < 10 || f[1] !== 1 || f[2] !== 0 ? null : f[8] === 0 ? OFFLINE : { capacity: Math.min(f[8], 100), charging: f[9] > 0 }
      });
      var ajazzInfoRequest = (addr, last) => [0, 170, 16, 24, addr & 255, addr >> 8, 0, last ? 1 : 0, 0];
      var STATUS_REQUEST = [0, 176];
      var SONIX_INFO_STEPS = [
        {
          request: ajazzInfoRequest(0, false),
          parse: (f) => f.length > 26 && f[0] === 85 && f[1] === 16 && f[3] === 0 && f[4] === 0 && f[25] >= 1 && f[25] <= 100 ? { capacity: f[25], charging: f[26] === 1 } : null
        },
        // the second packet, as AJAZZ's driver asks for it too; nothing in it is needed
        { request: ajazzInfoRequest(24, true), parse: (f) => f[0] === 85 && f[1] === 16 && f[3] === 24 ? {} : null }
      ];
      var clampPercent = (v) => Math.min(100, Math.max(0, v));
      var MC_HEADSET_BATTERY = {
        request: pad([85, 170, 1, 0, 1, 0, 1, 11, 0], 64),
        parse(f) {
          if (f.length < 10 || f[0] !== 85 || f[1] !== 170 || f[5] !== 0) return null;
          const reply = f[6] === 1 && f[7] === 11;
          const pushed = f[6] === 4 && f[7] === 34;
          if (!reply && !pushed) return null;
          if (f[8] === 0) return OFFLINE;
          return { capacity: clampPercent(f[9] & 127), charging: !!(f[9] & 128) };
        }
      };
      function aj179Battery(f) {
        return f.length < 15 || f[0] !== 16 || f[13] < 1 || f[13] > 100 ? null : { capacity: f[13], charging: (f[12] & 1) === 1 };
      }
      function ajazzMkbms(f) {
        const o = f[1] === 85 && f[3] === 128 ? 1 : f[0] === 85 && f[2] === 128 ? 0 : -1;
        if (o < 0 || f.length < o + 40) return null;
        if (f[o + 3] === 255 && f[o + 4] === 255 && f[o + 5] === 255) return OFFLINE;
        if (f[o + 3] !== 32) return null;
        const flags = f[o + 4];
        const plugged = (flags & 128) !== 0;
        const full = plugged && (flags & 64) !== 0;
        const level = full ? 100 : f[o + 5];
        return level >= 1 && level <= 100 ? { capacity: level, charging: plugged && !full } : null;
      }
      function asusMouse(f) {
        const o = f[0] === 3 ? 1 : 0;
        if (f[o] === 255 && f[o + 1] === 170) return OFFLINE;
        if (f.length < 10 + o || f[o] !== 18 || f[o + 1] !== 7) return null;
        const charging = f[o + 9] !== 0;
        if (f[o + 4] > 100 || f[o + 4] === 0 && !charging) return OFFLINE;
        return { capacity: f[o + 4], charging };
      }
      function asusMouseQuarters(f) {
        const r = asusMouse(f);
        if (!r || r === OFFLINE) return r;
        return r.capacity > 4 ? null : __spreadProps(__spreadValues({}, r), { capacity: r.capacity * 25 });
      }
      var STEELSERIES = 4152;
      var NOVA_CHANNEL = { usagePage: 65472, usage: 1, interface: 3 };
      var NOVA_DISCRETE_LEVELS = /* @__PURE__ */ new Set([8706, 8710, 8714, 8762, 8826, 8868]);
      function novaWireless(f) {
        if (f.length < 5) return null;
        if (f[1] === 2) return OFFLINE;
        return { capacity: clampPercent(f[3]), charging: f[4] === 1 };
      }
      function nova7(f, productId) {
        if (f.length < 4) return null;
        if (f[3] === 0) return OFFLINE;
        const capacity = NOVA_DISCRETE_LEVELS.has(productId) ? scale(f[2], 0, 4) : clampPercent(f[2]);
        return { capacity, charging: f[3] === 1 || f[3] === 2 };
      }
      var LOGITECH = 1133;
      var LOGITECH_CHANNEL = { usagePage: 65347, usage: 514 };
      var curve = (mv, pct) => mv.map((v, i) => [v, pct[i]]);
      var G533_CURVE = curve([4200, 3850, 3790, 3750, 3680, 3330], [100, 50, 30, 20, 5, 0]);
      var G535_CURVE = curve([4175, 3817, 3766, 3730, 3664, 3310], [100, 50, 30, 20, 5, 0]);
      var G633_CURVE = curve([4100, 3950, 3850, 3750, 3650, 3500, 3450, 3300], [100, 80, 60, 40, 20, 10, 5, 0]);
      var G733_CURVES = {
        2814: [[3871, 100], [3850, 95], [3836, 90], [3825, 85], [3814, 80], [3805, 75], [3797, 70], [3790, 65], [3783, 60], [3777, 55], [3768, 50], [3755, 45], [3745, 40], [3736, 35], [3725, 30], [3709, 25], [3688, 20], [3683, 15], [3678, 10], [3626, 5], [3460, 0]],
        2741: [[4175, 100], [4127, 95], [4086, 90], [4054, 85], [4001, 80], [3968, 75], [3944, 70], [3914, 65], [3875, 60], [3840, 55], [3818, 50], [3800, 45], [3783, 40], [3771, 35], [3759, 30], [3744, 25], [3725, 20], [3695, 15], [3675, 10], [3630, 5], [3341, 0]],
        2847: [[4107, 100], [4063, 95], [4024, 90], [3978, 85], [3961, 80], [3934, 75], [3902, 70], [3860, 65], [3837, 60], [3819, 55], [3804, 50], [3791, 45], [3780, 40], [3769, 35], [3752, 30], [3734, 25], [3719, 20], [3693, 15], [3681, 10], [3640, 5], [3309, 0]]
      };
      var GPRO_CURVE = curve([4150, 3830, 3780, 3740, 3670, 3320], [100, 50, 30, 20, 5, 0]);
      var PRO_X_WIRELESS_CURVE = [[4102, 100], [4046, 95], [3993, 90], [3950, 85], [3916, 80], [3877, 75], [3838, 70], [3809, 65], [3789, 60], [3772, 55], [3759, 50], [3747, 45], [3736, 40], [3722, 35], [3707, 30], [3687, 25], [3661, 20], [3644, 15], [3549, 10], [3427, 5], [3293, 0]];
      function hidppVoltageStep(command, points) {
        return {
          request: pad([17, 255, ...command], 20),
          parse(f) {
            if (f.length < 7 || f[0] !== 17) return null;
            if (f[2] === 255) return f[3] === command[0] && f[4] === command[1] ? OFFLINE : null;
            if (f[2] !== command[0] || f[3] !== command[1]) return null;
            const mv = f[4] << 8 | f[5];
            if (mv < points[points.length - 1][0]) return OFFLINE;
            return { capacity: fromVoltage(mv, points), charging: f[6] === 3, voltageMv: mv };
          }
        };
      }
      var HP = 1008;
      var KINGSTON = 2385;
      var CLOUD_FLIGHT_CHARGING_MV = 4107;
      var CLOUD_FLIGHT_CURVE = curve([3975, 3900, 3800, 3700, 3648, 0], [100, 80, 50, 25, 8, 0]);
      function cloud2Step(command, parse, length = 52) {
        return {
          request: pad([6, 255, 187, command, 0], length),
          parse(f) {
            if (f.length < 8 || f[0] !== 6 || f[1] !== 255 || f[2] !== 187 || f[3] !== command) return null;
            return parse(f);
          }
        };
      }
      var BRAGI_RECEIVER = 8;
      var BRAGI_HEADSET = 9;
      var BRAGI_GET = 2;
      function bragiStep(prefix, target, property, parse) {
        const unnumbered = prefix.length > 0;
        return {
          request: pad([...prefix, 2, target, BRAGI_GET, property, 0], unnumbered ? 65 : 64),
          parse(f) {
            if (f.length < 6 || f[0] !== 1 || f[2] !== BRAGI_GET) return null;
            if (f[1] !== (target === BRAGI_HEADSET ? 1 : 0)) return f[3] === 5 ? OFFLINE : null;
            if (f[3] === 5) return OFFLINE;
            return f[3] === 0 ? parse(f[4] | f[5] << 8) : null;
          }
        };
      }
      var bragiBattery = (value) => value >= 1 && value <= 1e3 ? { capacity: clampPercent(Math.round(value / 10)) } : null;
      function olhStep(target, property, parse) {
        const source = target - 8;
        return {
          request: pad([0, target, BRAGI_GET, property], 65),
          parse(f) {
            if (f.length < 5 || f[0] !== source || f[1] !== BRAGI_GET) return null;
            if (f[2] === 5) return OFFLINE;
            return f[2] === 0 ? parse(f[3] | f[4] << 8) : null;
          }
        };
      }
      function alphaStep(command, parse) {
        return {
          request: pad([33, 187, command], 31),
          parse(f, productId, sofar) {
            if (f.length < 4 || f[0] !== 33 || f[1] !== 187 || f[2] !== command) return null;
            return parse(f, sofar || {});
          }
        };
      }
      function aeroxBattery(f) {
        if (f.length < 2) return null;
        const level = ((f[1] & 127) - 1) * 5;
        if (level < 0 || level > 100) return OFFLINE;
        return { capacity: level, charging: !!(f[1] & 128) };
      }
      function razerHeadsetRequest(command, domain = 128) {
        const r = pad([2, 0, 96, 0, 0, 0, 4, 0, 0, domain, command], 64);
        r[62] = r.slice(0, 62).reduce((x, b) => x ^ b, 0);
        return r;
      }
      function blackSharkV3Battery() {
        return {
          request: razerHeadsetRequest(33),
          parse: (f) => f.length < 14 || f[0] !== 2 || f[1] !== 2 || f[2] !== 96 || f[9] !== 128 || f[10] !== 33 || f[11] !== 1 && f[11] !== 2 || f[12] !== 1 ? null : f[13] === 0 || f[13] > 100 ? OFFLINE : { capacity: f[13] }
        };
      }
      function razerMediaTek(domain) {
        return {
          request: razerHeadsetRequest(33, domain),
          parse: (f) => f.length < 14 || f[0] !== 2 || (f[2] & 224) !== 96 || f[9] !== domain && f[9] !== 128 || f[10] !== 33 || f[11] !== 1 && f[11] !== 2 || f[12] !== 1 ? null : f[13] === 0 || f[13] > 100 ? OFFLINE : { capacity: f[13] }
        };
      }
      function avneraStep(request, parse, { wait = 50, tries = 5 } = {}) {
        return { via: "feature", request: pad(request, 64), reportId: 255, length: 64, wait, tries, parse };
      }
      var LI_ION = curve([4150, 4e3, 3900, 3800, 3700, 3600, 3500, 3320], [100, 85, 70, 55, 35, 20, 8, 0]);
      function gskyBattery(f) {
        const o = f[0] === 5 ? 0 : f[1] === 5 ? 1 : -1;
        if (o < 0 || f.length < o + 9 || f[o + 1] !== 161 || f[o + 2] !== 1 || f[o + 3] !== 10 || f[o + 5] !== 139) return null;
        const level = f[o + 8];
        return level >= 1 && level <= 100 ? { capacity: level } : null;
      }
      function maonoBattery(f) {
        const i = f[0] === 196 ? 0 : (f[0] === 75 || f[0] === 0) && f[1] === 196 ? 1 : -1;
        if (i < 0 || f.length < i + 9) return null;
        const length = f[i + 1] | f[i + 2] << 8;
        if (length < 11 || f[i + 3] !== 0 || f[i + 4] !== 3 && f[i + 4] !== 4) return null;
        let reading = null;
        for (let k = i + 5; k + 3 < Math.min(f.length, i + length); k += 4) {
          const id = f[k] | f[k + 1] << 8;
          if (id === 66) reading = __spreadValues(__spreadValues({}, reading), f[k + 2] >= 1 && f[k + 2] <= 100 ? { capacity: f[k + 2] } : OFFLINE);
          if (id === 73 && reading) reading.charging = f[k + 2] === 1;
        }
        return reading;
      }
      var GENESIS_STEPS = [[4200, 100], [4100, 90], [4e3, 80], [3900, 70], [3800, 60], [3700, 50], [3500, 40], [3400, 30], [3200, 20]];
      function genesisZircon(f) {
        if (f.length < 7 || f[3] !== 72) return null;
        if (!f[4] && !f[5] && !f[6]) return OFFLINE;
        const mv = Math.floor((f[5] << 8 | f[4]) * 990 / 240);
        const hit = GENESIS_STEPS.find(([v]) => mv >= v);
        return { capacity: hit ? hit[1] : 10, charging: f[6] !== 0 };
      }
      function smxBonobo(f) {
        if (f.length < 6 || f[2] !== 250 || f[3] !== 72) return null;
        const raw = f[5] << 8 | f[4];
        if (!raw) return null;
        return { capacity: Math.min(100, Math.max(0, Math.round(100 * (raw - 750) / 235))) };
      }
      var FINALMOUSE_CURVE = curve([4380, 4170, 3880, 3740, 3660, 3620, 3e3], [100, 75, 50, 25, 10, 5, 0]);
      function finalmouseBattery(f, productId, reading) {
        if (f.length < 5 || f[0] !== 5 || f[1] !== f[3] + 2) return null;
        const cmd = f[2] & 127, len = f[3];
        const charging = reading && typeof reading._charging === "boolean" ? reading._charging : null;
        const fromMv = (mv) => mv < 2500 || mv > 4600 ? null : { capacity: fromVoltage(mv, FINALMOUSE_CURVE), charging, voltageMv: mv };
        if (cmd === 36 && len >= 1) return f[4] === 0 ? OFFLINE : null;
        if (cmd === 37 && len >= 1) {
          if (reading) reading._charging = f[4] === 1;
          return null;
        }
        if (cmd === 38 && len >= 1) {
          if (f[4] <= 100) return { capacity: f[4], charging };
          return len >= 3 ? fromMv(f[5] | f[6] << 8) : null;
        }
        if (cmd === 5 && len >= 2) return fromMv(f[4] | f[5] << 8);
        return null;
      }
      function melgeekBattery(f) {
        const o = [1, 0].find((i) => f[i] === 16 && f[i + 1] === 96 || f[i] === 240 && f[i + 1] === 176);
        if (o === void 0 || f.length < o + 11) return null;
        const level = f[o + 10];
        if (level < 1 || level > 100) return null;
        const long = f[o + 2] > 19 && f.length >= o + 17;
        const current = long ? f[o + 15] | f[o + 16] << 8 : 0;
        return { capacity: level, charging: f[o + 9] === 8 || current > 0 && current < 32768 };
      }
      var LOGITECH_CENTURION = { usagePage: 65440, usage: 1, interface: 3 };
      function eposCrc(bytes) {
        let c = 255;
        for (const b of bytes) {
          c ^= b;
          for (let i = 0; i < 8; i++) c = c & 128 ? (c << 1 ^ 7) & 255 : c << 1 & 255;
        }
        return c;
      }
      var EPOS_BATTERY_BODY = [18, 0, 3, 0];
      function eposBattery(f) {
        if (f.length < 19 || f[0] !== 1 || f[1] !== 235 || f[2] !== 254) return null;
        const length = f[9] | f[10] << 8;
        if (length < 4 || 13 + length > f.length || f[13] !== 18 || f[14] !== 0 || f[15] !== 3 || f[16] !== 0) return null;
        if (f[5] === 5 && f[6] === 48) return OFFLINE;
        if (length < 6 || f[7] !== 4 || eposCrc(f.slice(13, 13 + length)) !== f[11] || f[17] > 100) return null;
        return { capacity: f[17] };
      }
      var JABRA_SEQ = 90;
      function jabraStep(dst) {
        return {
          request: pad([5, dst, 0, JABRA_SEQ, 70, 18, 2], 64),
          parse(f) {
            if (f.length < 9 || f[0] !== 5 || f[4] >> 6 !== 3 || f[3] !== JABRA_SEQ) return null;
            if (f[5] === 254) return [243, 244, 245].includes(f[6]) ? OFFLINE : null;
            return f[8] >= 1 && f[8] <= 100 ? { capacity: f[8], charging: !!(f[7] & 1) } : null;
          }
        };
      }
      var nuphyFuncRequest = (off) => [0, 85, 5, 0, 1 + (off & 255) + (off >> 8) & 255, 1, off & 255, off >> 8, 0];
      var nuphyOffset = (reading) => (reading && reading._nuphyMode || 0) * 64 + 32;
      function dareuTgBattery(f) {
        const g = f.length === 65 || f.length > 0 && (f[0] === 10 || (f[0] & 15) === 0) ? f.slice(1) : f;
        if (g.length < 9 || (g[0] & 15) !== 2 || g[2] !== 7 || g[3] !== 128) return null;
        if (g[7] > 100 || g[8] > 100) return null;
        const charging = g[6] === 1 || g[6] === 2;
        if (g[7] === 0) return charging ? { charging } : OFFLINE;
        return { capacity: g[7], charging };
      }
      var akkoData = (f) => f.length > 0 && f[0] === 0 ? f.slice(1) : f;
      var akkoMode = (f) => {
        const g = akkoData(f);
        return g.length >= 2 && g[0] === 170 && g[1] === 85 ? {} : null;
      };
      function akkoBattery(f) {
        const g = akkoData(f);
        if (g.length < 3 || g[0] !== 1) return null;
        if (g[2] !== 0) return OFFLINE;
        return g[1] >= 1 && g[1] <= 100 ? { capacity: g[1], charging: false } : null;
      }
      function cetraOpenLevel(f) {
        if (f.length < 8 || f[0] !== 204) return null;
        if (f[1] === 255 && f[2] === 170) return OFFLINE;
        if (f[1] !== 18 || f[2] !== 18) return null;
        const buds = [f[5], f[6]].filter((v) => v >= 1 && v <= 100);
        return buds.length ? { capacity: Math.min(...buds) } : OFFLINE;
      }
      var atkEvisionReply = (f, code) => f.length >= 10 && f[0] === 170 && f[5] === code && f[6] === 0;
      var atkEvisionStart = (f) => !atkEvisionReply(f, 1) ? null : f[2] === 255 ? OFFLINE : {};
      function atkEvisionPower(f) {
        if (!atkEvisionReply(f, 2)) return null;
        if (f[2] === 255) return OFFLINE;
        const charging = f[9] === 2;
        if (f[8] === 0 && !charging) return OFFLINE;
        return f[8] === 0 ? { charging } : { capacity: Math.min(f[8], 100), charging };
      }
      var pmoReply = (f, cmd) => f.length >= 9 && f[0] === 170 && f[1] === cmd && f[7] === 85;
      var PMO_STEPS = [
        { request: pad([0, 170, 16, 0, 0, 0], 33), parse: (f) => pmoReply(f, 16) ? {} : null },
        {
          request: pad([0, 170, 48, 0, 0, 24], 33),
          parse: (f) => !pmoReply(f, 48) || f[8] < 1 ? null : { capacity: Math.min(f[8], 100), charging: f.length > 9 && f[9] > 0 }
        },
        { request: pad([0, 170, 17, 0, 0, 0], 33), noReply: true, wait: 30, parse: () => null }
      ];
      var nuphyRefused = (f, cmd, productId) => productId === 9760 && f.length >= 3 && f[0] === 170 && f[1] === cmd && f[2] === 255;
      var NUPHY_NO_LEVEL = "keyboard gives no battery level over its 2.4 GHz dongle";
      function nuphyBattery(f, off = 32, productId) {
        if (nuphyRefused(f, 5, productId)) throw new Error(NUPHY_NO_LEVEL);
        if (f.length < 9 || f[0] !== 170 || f[1] !== 5 || f[2] !== 0 || f[4] !== 1 || f[5] !== (off & 255) || f[6] !== off >> 8 || f[7] !== 0) return null;
        let sum = 0;
        for (let i = 4; i < f.length; i++) sum += f[i];
        if ((sum & 255) !== f[3]) return null;
        const level = f[8] & 127;
        return level >= 1 && level <= 100 ? { capacity: level, charging: (f[8] & 128) !== 0 } : null;
      }
      var qhwSeq = 0;
      function qhwRequest() {
        const f = [77, 1, 3, 0, 4, 9, 0, qhwSeq = qhwSeq + 1 & 255];
        return [...f, f.slice(2).reduce((x, b) => x ^ b, 0)];
      }
      function hecateBattery(f, report) {
        if (f.length < 8 || f[0] !== report || f[1] !== 53 || f[2] !== 187 || f[3] < 3 || f[4] !== 0) return null;
        if (report === 208 && f[5] !== 1) return OFFLINE;
        const level = f[6] % 101;
        if (level < 1) return null;
        return f[3] >= 4 ? { capacity: level, charging: f[7] % 3 === 1 } : { capacity: level };
      }
      function hecate(name, productIds, report, query, wake, extra = {}) {
        return __spreadProps(__spreadValues({
          // one family, so the headset on its cable joins its receiver's or base's card
          name,
          family: "HECATE G5 Max",
          kind: "headset",
          vendorId: 13755,
          productIds
        }, extra), {
          channel: [{ path: query }, { usagePage: 65282, usage: 2 }],
          steps: [{ request: [report, 53, 187, 1, 0], parse: (f) => hecateBattery(f, report) }],
          wake: { channel: { path: wake }, request: [237, 1], waitMs: 200 }
        });
      }
      function napeLinked(f) {
        if (f.length < 17 || f[0] !== 178) return null;
        return [2, 7, 12].some((o) => (f[o + 3] << 8 | f[o + 2]) === 1088 && f[o + 4] === 1) ? {} : null;
      }
      function hyperxCoreStep() {
        return avneraStep([255, 7, 0, 253, 4, 12, 241, 2, 1, 4, 240, 12], (f) => {
          if (f.length < 13 || f[0] !== 255 || f[1] !== 18 || f[3] !== 254) return null;
          const mv = f[11] | f[12] << 8;
          if (mv < MV_MIN || mv > MV_MAX) return mv === 0 ? OFFLINE : null;
          return { capacity: fromVoltage(mv, CLOUD_FLIGHT_CURVE), charging: f[9] === 5, voltageMv: mv };
        }, { wait: 20, tries: 8 });
      }
      var RAW81_WINDOW = /* @__PURE__ */ new Set([90, 91, 92, 97]);
      function crc16Ccitt(bytes) {
        let crc = 65535;
        for (const b of bytes) {
          crc ^= b << 8;
          for (let i = 0; i < 8; i += 1) crc = crc & 32768 ? (crc << 1 ^ 4129) & 65535 : crc << 1 & 65535;
        }
        return crc;
      }
      function raw81Packet(session, sequence, command) {
        const body = command.slice(1).concat(new Array(25).fill(0)).slice(0, 25);
        let mask = 0;
        while (RAW81_WINDOW.has(mask) || body.some((b) => RAW81_WINDOW.has(b ^ mask))) mask += 1;
        const header = [198, session, sequence >> 8, sequence & 255];
        const tail = [mask, ...body.map((b) => b ^ mask)];
        const crc = crc16Ccitt(header.concat(tail));
        return header.concat([crc >> 8, crc & 255], tail);
      }
      function raw81Request() {
        const clean = (bytes) => !bytes.some((b) => RAW81_WINDOW.has(b));
        for (let tries = 0; tries < 4096; tries += 1) {
          const session = 1 + Math.floor(Math.random() * 255);
          const sequence = Math.floor(Math.random() * 65536);
          if (session === 129 || !clean([session, sequence >> 8, sequence & 255])) continue;
          const packet = raw81Packet(session, sequence, [7, 19, 2]);
          if (clean(packet) && !RAW81_WINDOW.has(129 + packet.reduce((a, b) => a + b, 0) & 255)) return packet;
        }
        return null;
      }
      function raw81Battery(f) {
        if (f.length < 31 || f[0] !== 7 || f[1] !== 19 || f[2] !== 2) return null;
        if (f[6] & 8) return null;
        const permille = f[24] | f[25] << 8;
        const capacity = permille <= 1e3 ? Math.floor((permille + 5) / 10) : f[5] <= 100 ? f[5] : null;
        if (capacity === null) return null;
        const mv = f[26] | f[27] << 8;
        return __spreadValues({ capacity, charging: f[30] === 2 }, mv > 0 && mv < 65535 ? { voltageMv: mv } : {});
      }
      function mchoseStatus(f) {
        if (f.length < 4 || f[0] !== 85) return null;
        if (f[1] === 10) return OFFLINE;
        if (f[1] !== 101) return null;
        if (f[3] === 26) return OFFLINE;
        if (f[3] < 2 || f[3] > 4) return null;
        return { capacity: clampPercent(f[2]), charging: f[3] === 3 };
      }
      function slipstreamV2(endpoint) {
        return (f) => {
          if (f.length < 7 || f[0] !== endpoint || f[2] !== 1 || f[3] !== 2) return null;
          if (f[4] !== 0) return OFFLINE;
          return bragiBattery(f[5] | f[6] << 8);
        };
      }
      function blackSharkV3x(command, parse) {
        const request = pad([7, 0, 3, 0, 0, 0, 2, 7, command], 64);
        request[62] = request.slice(3, 61).reduce((x, b) => x ^ b, 0);
        return {
          via: "feature",
          request,
          reportId: 7,
          length: 64,
          wait: 50,
          tries: 4,
          parse(f) {
            if (f.length < 63 || f[0] !== 7 || f[1] !== 2 || f[2] !== 3 || f[7] !== 7 || f[8] !== command) return null;
            if (f[62] !== f.slice(3, 61).reduce((x, b) => x ^ b, 0)) return null;
            return parse(f[10]);
          }
        };
      }
      var MV_MIN = 2500;
      var MV_MAX = 4500;
      function strixGo(f) {
        if (f.length < 13 || f[0] !== 255) return null;
        if (f[1] === 0) return OFFLINE;
        if (f[1] !== 27) return null;
        const charging = f[9] === 10;
        const raw = f[11] | f[12] << 8;
        if (raw < MV_MIN || raw > MV_MAX) return raw === 0 ? OFFLINE : null;
        const mv = raw - (charging ? 160 : 0);
        const capacity = mv >= 4100 ? 100 : mv >= 3800 ? 75 : mv >= 3700 ? 50 : mv >= 3500 ? 25 : 10;
        return { capacity, charging, voltageMv: mv };
      }
      function hyperxAlpha2Steps() {
        return [
          { request: pad([82, 1], 64), parse: (f) => f.length < 3 || f[0] !== 83 || f[1] !== 1 ? null : f[2] ? {} : OFFLINE },
          { request: pad([80, 2], 64), parse: (f) => f.length < 4 || f[0] !== 81 || f[1] !== 2 || f[2] < 1 || f[2] > 100 ? null : { capacity: f[2], charging: f[3] === 1 } }
        ];
      }
      function asusKeyboard(f, levelAt) {
        if (f[0] === 255 && f[1] === 170 || f[0] === 18 && f[5] === 255 && f[6] === 170) return OFFLINE;
        if (f.length < Math.max(9, levelAt + 1) || f[0] !== 18 || f[1] !== 1) return null;
        if (f[levelAt] < 1 || f[levelAt] > 100) return null;
        return { capacity: f[levelAt], charging: f[8] === 1 };
      }
      function lofreeFrame(command) {
        const f = new Array(17).fill(0);
        f[0] = 8;
        f[1] = command;
        f[5] = 128;
        f[16] = 85 - f.reduce((a, b) => a + b, 0) & 255;
        return f;
      }
      function lofreeSteps() {
        return [
          { request: lofreeFrame(3), parse: (f) => f.length < 7 || f[0] !== 8 || f[1] !== 3 ? null : f[6] === 1 ? {} : OFFLINE },
          { request: lofreeFrame(4), parse: (f) => f.length < 8 || f[0] !== 8 || f[1] !== 4 || f[6] < 1 || f[6] > 100 ? null : { capacity: f[6], charging: !!f[7] } }
        ];
      }
      function nordicRequest(type, last) {
        return pad([0, type, 0, 129, 1], 64).concat([last]);
      }
      function nordicBattery(f) {
        if (f.length < 64 || (f[0] & 63) !== 1 || f[3] !== 1) return null;
        if ((f.slice(0, 64).reduce((a, b) => a + b, 0) & 255) !== 161) return null;
        const level = f[6] === 21 && f[7] === 25 ? f[11] : f[6];
        return level >= 1 && level <= 100 ? { capacity: level } : null;
      }
      function aerox3Gen2(opcode) {
        return (f) => f.length < 3 || f[0] !== opcode || f[2] === 255 || f[2] > 100 ? null : f[2] === 0 ? OFFLINE : { capacity: f[2], charging: f[1] === 1 };
      }
      function vaxeeStep(command, parse) {
        return {
          via: "feature",
          request: pad([14, 165, command, 1, 1], 64),
          reportId: 14,
          length: 64,
          wait: 100,
          tries: 3,
          parse: (f) => f.length < 6 || f[0] !== 14 || f[1] !== 165 || f[2] !== command ? null : parse(f[5])
        };
      }
      function ninjutsoStep(command, parse) {
        return {
          via: "feature",
          request: pad([6, command, 0, 0, 1], 16),
          reportId: 6,
          length: 16,
          wait: 30,
          tries: 4,
          parse: (f) => f.length < 9 || f[0] !== 6 || f[1] !== command ? null : parse(f[8])
        };
      }
      var NINJUTSO_CHANNELS = [{ usagePage: 65281 }, { usagePage: 65280 }, { usagePage: 65282 }];
      var NINJUTSO_STEPS = [
        ninjutsoStep(18, (v) => v >= 1 && v <= 100 ? { capacity: v } : null),
        ninjutsoStep(17, (v) => ({ charging: v !== 0 }))
        // NinjaForce: any non-zero value is charging
      ];
      var NINJUTSO_ONLINE = ninjutsoStep(19, (v) => v === 1 ? {} : OFFLINE);
      var deluxSeq = 0;
      function deluxRequest() {
        deluxSeq = deluxSeq + 1 & 255;
        return pad([12, 1, 32, 0, deluxSeq], 33);
      }
      var yxtSeq = 0;
      function yxtRequest() {
        yxtSeq = yxtSeq % 255 + 1;
        return pad([6, 0, 0, 129, yxtSeq, 0, 0, 0, 3], 41);
      }
      function yxtBattery(f) {
        if (f.length < 12 || f[0] !== 6 || f[3] !== 129 || f[5] !== 0 || f[8] === 0) return null;
        if (!f[9] && !f[10] && !f[11]) return null;
        if (!f[9]) return OFFLINE;
        const capacity = f[10] & 127;
        return capacity < 1 || capacity > 100 ? null : { capacity, charging: (f[10] & 128) !== 0 };
      }
      var YXT_STEPS = [{ via: "feature", request: yxtRequest, reportId: 6, length: 41, wait: 120, tries: 5, parse: yxtBattery }];
      var YXT_MICE = [
        [16544, 16545, "Fantech KANATA WIRELESS WG9RD"],
        [16384, 16385, "YXT M100"],
        [16386, 16387, "YXT M120"],
        [16512, 16513, "YXT M200"],
        [16528, 16529, "YXT M210"],
        [16546, 16547, "YXT M320"],
        [16560, 16561, "YXT M400"],
        [16576, 16577, "YXT M450"]
      ];
      var ASUS_MICE = [
        [6682, 6680, "ROG Chakram X", 0],
        // The first ROG Chakram (G-Helper Chakram.cs, #437): receiver 18e5, cable 18e3; level in quarters.
        [6373, 6371, "ROG Chakram", 0, false, true],
        [6527, 6525, "ROG Gladius III Wireless", 0],
        [null, 6768, "ROG Gladius III AimPoint", 0],
        [6924, 6922, "ROG Gladius III AimPoint EVA-02", 0],
        [6804, 6802, "ROG Harpe Ace Aim Lab Edition", 0],
        [null, 7015, "ROG Harpe Ace Extreme", 0],
        [null, 7011, "ROG Harpe Ace Mini", 0, true],
        [null, 7273, "ROG Harpe II Ace", 0, true],
        [null, 6934, "ROG Keris II Ace", 0],
        [null, 7180, "ROG Keris II Origin", 0, true],
        [null, 7500, "ROG Keris II Origin", 0, true],
        [6760, 6758, "ROG Keris Wireless AimPoint", 0],
        [6692, null, "ASUS MD200", 2],
        [7379, 7381, "ProArt MD301", 3],
        [6521, 6519, "ROG Spatha X", 0],
        [6644, null, "TUF Gaming M4 Wireless", 0],
        [6797, null, "TX Gaming Mouse", 0],
        [6901, 6899, "TX Gaming Mouse Mini", 0],
        [7255, 7254, "TUF Gaming Mini Miku Edition", 0]
      ];
      function asusMice() {
        const entries = [];
        for (const [wireless, cable, name, iface, short, quarters] of ASUS_MICE) {
          const channel = [{ usagePage: 65281, interface: iface }, { interface: iface }];
          const parse = quarters ? asusMouseQuarters : asusMouse;
          if (wireless) entries.push({ name: `ASUS ${name}`, kind: "mouse", vendorId: 2821, productIds: [wireless], channel, steps: [{ request: pad([0, 18, 7], 65), parse }] });
          const family = wireless || name === "ROG Gladius III AimPoint" ? void 0 : name === "ROG Harpe II Ace" ? "ASUS ROG Harpe II Ace" : "ASUS ROG OMNI receiver";
          if (cable) entries.push({ name: `ASUS ${name} (cable)`, family, kind: "mouse", wired: true, vendorId: 2821, productIds: [cable], channel, steps: [{ request: pad([0, 18, 7], short ? 64 : 65), parse }] });
        }
        entries.push({
          name: "ASUS ROG Strix Impact II Wireless",
          kind: "mouse",
          vendorId: 2821,
          productIds: [6473],
          channel: [{ usagePage: 65281, interface: 0 }, { interface: 0 }],
          steps: [{ request: pad([0, 18, 7], 65), parse: asusMouseQuarters }]
        });
        entries.push({ name: "ASUS ROG Harpe II Ace (receiver)", family: "ASUS ROG Harpe II Ace", kind: "mouse", vendorId: 2821, productIds: [6864], channel: { usagePage: 65281 }, steps: [{ request: pad([3, 18, 7], 64), parse: asusMouse }] });
        entries.push({
          name: "ASUS ROG Raikiri II",
          kind: "controller",
          vendorId: 2821,
          productIds: [7314],
          channel: { usagePage: 65283, usage: 1 },
          steps: [{
            request: pad([176, 18, 4], 64),
            parse: (f) => {
              if (f.length >= 3 && f[0] === 176 && f[1] === 255 && f[2] === 170) return OFFLINE;
              if (f.length < 11 || f[0] !== 176 || f[1] !== 18 || f[2] !== 4 || f[5] < 1 || f[5] > 100) return null;
              return { capacity: f[5], charging: f[10] === 1 };
            }
          }]
        });
        return entries;
      }
      function vgnKing() {
        return {
          request: pad([32, 17, 0, 40, 1, 0, 1, 0, 8], 64),
          parse: (f) => f.length < 18 || f[0] !== 32 || f[8] !== 8 || f[17] < 1 || f[17] > 100 ? null : { capacity: f[17] }
        };
      }
      function evgaX20Battery(device) {
        return {
          via: "feature",
          request: pad([0, 0, 0, device, 2, 0, 131], 65),
          reportId: 0,
          length: 65,
          wait: 20,
          tries: 10,
          parse: (f) => f.length < 9 ? null : f[1] === 164 ? OFFLINE : f[1] !== 161 || f[8] < 1 || f[8] > 100 ? null : { capacity: f[8], charging: f[7] === 1 }
        };
      }
      function pulsarFusion2(register, parse) {
        const request = new Array(65).fill(0);
        request[2] = 8;
        request[3] = register;
        request[4] = 1;
        const sum = request.slice(1, 63).reduce((a, b) => a + b, 0);
        request[63] = sum & 255;
        request[64] = sum >> 8;
        return {
          via: "feature",
          request,
          reportId: 0,
          length: 65,
          wait: 20,
          tries: 50,
          // Status 05 with the request echoed is the dongle with no mouse (pulsar-mouse-linux _transact).
          parse: (f) => f.length < 8 || f[2] !== 8 || f[3] !== register ? null : f[1] === 5 ? OFFLINE : f[1] !== 1 ? null : parse(f[7])
        };
      }
      var DEVICES = [
        // Headsets
        {
          name: "SteelSeries Arctis 1",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [4787, 4790, 4821, 4823],
          channel: { usagePage: 65347, usage: 514, interface: 3 },
          steps: [{ request: [6, 18], parse: (f) => f.length < 4 ? null : f[2] === 1 ? OFFLINE : { capacity: clampPercent(f[3]) } }]
        },
        {
          name: "SteelSeries Arctis 7",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [4690, 4704, 4736, 4781],
          channel: { usagePage: 65347, usage: 514, interface: 5 },
          steps: [{ request: [6, 24], parse: (f) => f.length < 3 ? null : { capacity: clampPercent(f[2]) } }]
        },
        {
          name: "SteelSeries Arctis 7+",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [8718, 8722, 8726, 8758],
          channel: NOVA_CHANNEL,
          steps: [{
            request: STATUS_REQUEST,
            parse: (f) => f.length < 4 ? null : f[1] === 1 ? OFFLINE : { capacity: scale(f[2], 0, 4), charging: f[3] === 1 }
          }]
        },
        {
          name: "SteelSeries Arctis 9",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [4802, 4804],
          channel: { interface: 0 },
          steps: [{
            request: [0, 32],
            parse: (f) => f.length < 5 ? null : f[4] === 255 ? OFFLINE : { capacity: scale(f[3], 100, 154), charging: f[4] === 1 }
          }]
        },
        {
          // 2255 and 2264 are Nova 5X revisions in Arctis-Sound-Manager's nova_5.yaml (not seen by anyone here yet).
          name: "SteelSeries Arctis Nova 3P/5",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [8809, 8813, 8754, 8787, 8789, 8804],
          channel: NOVA_CHANNEL,
          steps: [{ request: STATUS_REQUEST, parse: novaWireless }]
        },
        {
          name: "SteelSeries Arctis Nova 7",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [8706, 8710, 8762, 8792, 8826, 8830, 8862, 8865, 8868, 8869, 8873, 8877, 8714, 8871, 8856],
          channel: NOVA_CHANNEL,
          steps: [{ request: STATUS_REQUEST, parse: nova7 }]
        },
        {
          // Issue #313: "Cannot write". On interface 4 the base station has two vendor collections: 0xFFC0/0x0001
          // takes output report 6 and 0xFF00/0x0001 only report 7 (rigstats SteelSeriesBaseStation.cs, read on
          // hardware with GG's level; Wireless-Device-Battery-Monitor #805), so 06 B0 goes to 0xFFC0 only, short,
          // and hidapi pads it. The reply starts 06 B0: byte 6 the level 0-8, byte 15 01 off / 02 charging on the
          // cable (HeadsetControl, Linux-Arctis-Manager). 225d is a later revision. Not confirmed on hardware here.
          name: "SteelSeries Arctis Nova Pro Wireless",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [4832, 4837, 8797],
          channel: [{ interface: 4, usagePage: 65472, usage: 1 }, { interface: 4, usagePage: 65472 }],
          steps: [{
            request: [6, 176],
            parse: (f) => f.length < 16 || f[0] !== 6 || f[1] !== 176 ? null : f[15] === 1 ? OFFLINE : f[6] > 8 ? null : { capacity: scale(f[6], 0, 8), charging: f[15] === 2 }
          }]
        },
        {
          name: "HyperX Cloud Alpha Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [2445],
          steps: [
            alphaStep(3, (f) => f[3] === 1 ? OFFLINE : {}),
            alphaStep(12, (f) => ({ charging: f[3] === 1 })),
            // A level of 0 is not a reading: a headset that flat can't answer. HeadsetControl skips the
            // level while charging; with the headset off the dongle answers 0 too.
            alphaStep(11, (f, sofar) => f[3] > 0 ? { capacity: clampPercent(f[3]) } : sofar.charging ? {} : OFFLINE)
          ]
        },
        {
          // 1749 is the Cloud Flight for PlayStation (franco314/hyperx-battery, on Windows; HyperHeadset #30).
          name: "HyperX Cloud Flight",
          kind: "headset",
          vendorId: KINGSTON,
          productIds: [5828, 5923, 5961],
          steps: [{
            request: pad([33, 255, 5], 20),
            parse(f) {
              if (f.length !== 15 && f.length !== 20) return null;
              const mv = f[3] << 8 | f[4];
              return { capacity: fromVoltage(mv, CLOUD_FLIGHT_CURVE), charging: mv > CLOUD_FLIGHT_CHARGING_MV, voltageMv: mv };
            }
          }]
        },
        {
          // The Cloud Flight under HP's vendor id (HyperHeadset #30: an owner's lsusb; the same code path there).
          name: "HyperX Cloud Flight (HP)",
          kind: "headset",
          vendorId: HP,
          productIds: [3728],
          steps: [{
            request: pad([33, 255, 5], 20),
            parse(f) {
              if (f.length !== 15 && f.length !== 20) return null;
              const mv = f[3] << 8 | f[4];
              return { capacity: fromVoltage(mv, CLOUD_FLIGHT_CURVE), charging: mv > CLOUD_FLIGHT_CHARGING_MV, voltageMv: mv };
            }
          }]
        },
        {
          // Issue #180. From windows-taskbar-battery PR #2 (tested on Windows against NGENUITY's level)
          // and nogenuity's classic.rs, which send the same bytes: report 06 with BB 02 at bytes 14-15;
          // the answer (report 0x0b, as the #180 scan saw on ff13) echoes BB 02 at bytes 2-3, level at 7.
          // 1718 is the Kingston-era Cloud II Wireless on the same protocol (HaloBattery #192, HeadsetControl
          // PR #519); 0b92 is only in HyperHeadset's list.
          name: "HyperX Cloud Flight S",
          kind: "headset",
          vendorId: KINGSTON,
          productIds: [5866, 5867, 5912, 2962],
          channel: { usagePage: 65299, usage: 1 },
          steps: [{
            request: pad([6, 0, 2, 0, 154, 0, 0, 104, 74, 142, 10, 0, 0, 0, 187, 2], 62),
            parse: (f) => f.length < 8 || f[0] === 10 || f[2] !== 187 || f[3] !== 2 ? null : f[7] === 0 || f[7] > 100 ? OFFLINE : { capacity: f[7] }
          }]
        },
        {
          // From auto94's HyperX-Cloud-2-Battery-Monitor (MainForm.cpp, tested on the Core on Windows):
          // write 66 89, the reply carries the level at byte 4 (issues #117, #145). The Cloud III answers
          // on 0xFF13/0x0001; for the Core that project takes the collection with the highest usage.
          name: "HyperX Cloud III Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [1463, 3229, 4044],
          // 0fcc: other receiver (HaloBattery, HyperBatteryMonitor)
          channel: { usagePage: 65299, usage: 1 },
          steps: [{ request: pad([102, 137], 52), parse: (f) => f.length < 5 || f[0] !== 102 || f[1] !== 137 ? null : f[4] > 100 ? OFFLINE : { capacity: f[4] } }]
        },
        {
          // 0795 is the id it has while charging (HaloBattery #155, answers too); 069f is only in HyperHeadset.
          name: "HyperX Cloud II Core Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [2453, 1941, 1695],
          steps: [{ request: pad([102, 137], 52), parse: (f) => f.length < 5 || f[0] !== 102 || f[1] !== 137 ? null : f[4] > 100 ? OFFLINE : { capacity: f[4] } }]
        },
        {
          // Same project: 0c 02 03 01 00 06 on collection 0x01C0/0x0001, level at byte 6, 0xff while off
          // (issue #33).
          name: "HyperX Cloud III S Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [1726, 716],
          // 02cc: HaloBattery #106, 89 % = NGENUITY
          channel: { usagePage: 448, usage: 1 },
          steps: [{ request: pad([12, 2, 3, 1, 0, 6], 52), parse: (f) => f.length < 7 || f[0] !== 12 || f[5] !== 6 ? null : f[6] > 100 ? OFFLINE : { capacity: f[6] } }]
        },
        {
          name: "HyperX Cloud II Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [1686],
          channel: { usagePage: 65424, usage: 771, interface: 0 },
          steps: [
            cloud2Step(2, (f) => ({ capacity: clampPercent(f[7]) })),
            cloud2Step(3, (f) => ({ charging: f[4] === 1 }))
          ]
        },
        {
          // The HP-era Cloud II Wireless dongle 03f0:018b (issue #87): its 0xFF90/0x0303 collection is not on
          // interface 0 either, so the entry above never matched it (the owner's 2.0.11 scan said "Driver:
          // none"), and its reports are 20 bytes, as the scan's 06 FF BB frames show. HyperHeadset
          // (cloud_ii_wireless_dts.rs) lists 018B and asks 06 FF BB 02 in 20 bytes, level at byte 7. The
          // scan's frames were the headset's own mute and link messages, with no level. Not confirmed yet.
          name: "HyperX Cloud II Wireless (HP)",
          kind: "headset",
          vendorId: HP,
          productIds: [395],
          channel: { usagePage: 65424, usage: 771 },
          steps: [
            cloud2Step(2, (f) => ({ capacity: clampPercent(f[7]) }), 20),
            cloud2Step(3, (f) => ({ charging: f[4] === 1 }), 20)
          ]
        },
        {
          // HyperX Cloud Flight 2 Wireless 03f0:0ac1 (issue #150). NGENUITY can't be read, so this follows two
          // projects that read it on the headset: HyperBatteryMonitor (CloudFlight2Device.cs) asks 50 02 on
          // 0xFF90/0xFF00 and gets 51 02 <percent> <1 = on its cable>; vigil-watt (hyperx-cf2.md, measured
          // against NGENUITY 3.1.0) saw the same 51 02 answer and FB 13 00 <percent> pushed at every 1 % step.
          // The owner's scan caught the FB 0A link pushes on that collection. The two disagree on what FB 0A 00
          // means, so it isn't used. The request is sent short: Windows pads it to the collection's length.
          // Not confirmed yet.
          name: "HyperX Cloud Flight 2 Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [2753],
          channel: { usagePage: 65424, usage: 65280 },
          steps: [{
            request: [80, 2],
            parse(f) {
              if (f.length >= 4 && f[0] === 81 && f[1] === 2 && f[2] >= 1 && f[2] <= 100) return { capacity: f[2], charging: f[3] === 1 };
              if (f.length >= 4 && f[0] === 251 && f[1] === 19 && f[3] >= 1 && f[3] <= 100) return { capacity: f[3] };
              return null;
            }
          }]
        },
        {
          // Read like the Cloud II Wireless (auto94's HyperX-Cloud-2-Battery-Monitor, HyperHeadset), but its
          // 0xFF90/0x0303 collection is not on interface 0, so the Cloud II entry never matched it (issue #206).
          // HyperHeadset probes every interface on Windows for the same reason.
          // Its reports are 20 bytes long (the scan in #206 and HyperHeadset's packets), not 52.
          name: "HyperX Cloud Stinger 2 Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [3475],
          channel: { usagePage: 65424, usage: 771 },
          steps: [
            cloud2Step(2, (f) => ({ capacity: clampPercent(f[7]) }), 20),
            cloud2Step(3, (f) => ({ charging: f[4] === 1 }), 20)
          ]
        },
        {
          // Woken the way HeadsetControl does it without switching to software mode (which pops in the
          // headset): the receiver's firmware and a heartbeat, then a heartbeat to the headset.
          // On Windows (issue #514; HeadsetControl #657, #521) MI_04 FF42:0001 takes a 64-byte output report with
          // id 0x02 and FF42:0002 has none: the 65-byte 00 02 .. write those projects send works on Linux only
          // (the kernel drops the 00), so it is framed like the Virtuoso SE (issue #99, on hardware).
          name: "Corsair Void Wireless v2, HS80 MAX, Virtuoso MAX",
          family: "Corsair Void Wireless v2",
          kind: "headset",
          vendorId: 6940,
          // 2a03, 2a0f, 2a0c, 2a05, 2a12: Xbox and second ids of the same family in OpenLinkHub's devices.go.
          productIds: [10760, 2711, 10754, 10755, 10767, 10764, 10757, 10770],
          channel: { usagePage: 65346, usage: 1 },
          steps: [
            bragiStep([], BRAGI_RECEIVER, 19, () => ({})),
            bragiStep([], BRAGI_RECEIVER, 18, () => ({})),
            bragiStep([], BRAGI_HEADSET, 18, () => ({})),
            bragiStep([], BRAGI_HEADSET, 15, bragiBattery)
          ]
        },
        {
          // Slipstream receivers (issue #46) relay to the mouse or keyboard behind them (target 0x09). With
          // several paired, this reads the first one only. 1b7f (Dark Core RGB Pro SE) and 1ba6 were checked
          // on hardware by HaloBattery; 1b81, 1b66, 1b65, 2b00 and 1b94 are the same dongles in ckb-next and
          // OpenLinkHub's tables.
          name: "Corsair Slipstream receiver",
          family: "Corsair wireless mice",
          kind: "mouse",
          vendorId: 6940,
          productIds: [7132, 7039, 7078, 7041, 7014, 7013, 11008, 7060],
          channel: { usagePage: 65346 },
          steps: [olhStep(BRAGI_HEADSET, 15, bragiBattery)],
          fallbackSteps: [
            bragiStep([0], BRAGI_RECEIVER, 18, () => ({})),
            bragiStep([0], BRAGI_HEADSET, 15, bragiBattery)
          ]
        },
        {
          // The K65 PLUS Wireless dongle (HaloBattery #154, on hardware: 01 02 00 e8 03 = 100 %).
          name: "Corsair K65 PLUS Wireless (dongle)",
          family: "Corsair wireless keyboards",
          kind: "keyboard",
          vendorId: 6940,
          productIds: [11015],
          channel: { usagePage: 65346, usage: 1 },
          // the 0x0002 notice channel is never written
          steps: [olhStep(BRAGI_HEADSET, 15, bragiBattery)]
        },
        {
          // Corsair wireless mice on their cable answer for themselves (target 0x08): OpenLinkHub's *WU
          // packages (m75WU and others). 1bb5 (M65 RGB Ultra Wireless) is checked on hardware by
          // HaloBattery #411; the others are the same packages in OpenLinkHub and ckb-next.
          name: "Corsair wireless mice (cable)",
          family: "Corsair wireless mice",
          kind: "mouse",
          wired: true,
          vendorId: 6940,
          productIds: [7093, 7126, 7040, 7038, 6988, 7006, 7096, 7131, 11042, 7153, 11016, 7154, 7090, 11058, 11054, 7064],
          channel: { usagePage: 65346, usage: 1 },
          steps: [olhStep(BRAGI_RECEIVER, 15, bragiBattery)],
          fallbackSteps: [bragiStep([0], BRAGI_RECEIVER, 15, bragiBattery)]
        },
        {
          // NIGHTSWORD v2 on its cable: OpenLinkHub nightswordv2WU sends the SABRE v3 PRO cable's Slipstream
          // V2 frame (512-byte reports there; hidapi pads the 65-byte write). Level in tenths at bytes 5-6.
          name: "Corsair NIGHTSWORD v2 (cable)",
          family: "Corsair wireless mice",
          kind: "mouse",
          wired: true,
          vendorId: 6940,
          productIds: [11036],
          channel: { usagePage: 65346, usage: 1 },
          steps: [{ request: pad([0, 0, 1, 1, 2, 15], 65), parse: slipstreamV2(0) }]
        },
        {
          // Corsair wireless keyboards on their cable (OpenLinkHub k70coretklWU, k100airWU, k70pmWU and
          // the K65 PLUS and MAKR 75 packages): target 0x08. The VANGUARD 96 and 99 AIR speak Slipstream V2
          // with a reply layout OpenLinkHub doesn't spell out, so they wait for a capture.
          name: "Corsair wireless keyboards (cable)",
          family: "Corsair wireless keyboards",
          kind: "keyboard",
          wired: true,
          vendorId: 6940,
          productIds: [11010, 11024, 11025, 11043, 7083, 7094, 11012],
          channel: { usagePage: 65346, usage: 1 },
          steps: [olhStep(BRAGI_RECEIVER, 15, bragiBattery)],
          fallbackSteps: [bragiStep([0], BRAGI_RECEIVER, 15, bragiBattery)]
        },
        {
          // 0x0a40 is a Virtuoso SE receiver HeadsetControl doesn't list yet (issue #99); its scan shows
          // the same Bragi replies.
          name: "Corsair Virtuoso SE and XT",
          family: "Corsair HS80 RGB, Virtuoso XT",
          kind: "headset",
          vendorId: 6940,
          // 0a6b: the HS80 RGB Wireless receiver (HaloBattery, from ST1CKEL/HS80_Control); 0a3f: the Virtuoso
          // SE on its USB cable (OpenLinkHub virtuosoSEWU), which, like 0a3d, answers on 0x09
          // (HeadsetControl corsair_virtuoso_xt resolveTarget).
          productIds: [2622, 2621, 2624, 2660, 2667, 2623],
          channel: { usagePage: 65346, usage: 1 },
          steps: [bragiStep([], BRAGI_HEADSET, 15, bragiBattery)]
        },
        {
          name: "Corsair Void and Virtuoso",
          kind: "headset",
          vendorId: 6940,
          productIds: [6940, 6951, 2580, 2582, 2583, 2589, 2586, 6954, 6947, 6953, 2645, 2641, 2642, 2616, 2639, 2603, 2677, 2646],
          channel: { usagePage: 65477, usage: 1, interface: 3 },
          steps: [{
            request: [201, 100],
            parse(f) {
              if (f.length < 5 || f[0] !== 100) return null;
              if (f[4] === 0) return OFFLINE;
              return { capacity: clampPercent(f[2] & 127), charging: f[4] === 4 || f[4] === 5 };
            }
          }]
        },
        {
          name: "MCHOSE X9",
          kind: "headset",
          vendorId: 14391,
          productIds: [24645],
          channel: { usagePage: 65424, usage: 1 },
          steps: [{
            request: pad([85, 101, 1], 64),
            parse: mchoseStatus
          }]
        },
        {
          // MCHOSE V9 Turbo (3837:600d, issue #442): the V9 Turbo+'s M HUB read (55 65 01 on FF90). The
          // owner's scan has 55 65 32 02 at 50 % and 55 65 00 1a asleep; Wireless-Device-Battery-Monitor
          // (mchose_x9.rs, via HaloBattery #193/#215) reads 600D the same way, 60 % as M HUB showed. M HUB
          // itself was not reachable to re-read. Not confirmed on hardware here.
          name: "MCHOSE V9 Turbo",
          kind: "headset",
          vendorId: 14391,
          productIds: [24589],
          channel: { usagePage: 65424, usage: 1 },
          steps: [{ request: pad([85, 101, 1], 64), parse: mchoseStatus }]
        },
        {
          // Misiom Aries Pro (Actions, 39a5:3d21, issue #532): O HUB 1.2.2's ariesProBattery.js opens the
          // FF90/0001 collection, writes 55 70 in 64 bytes and takes the first 64-byte answer that starts
          // 55 70: byte 2 is the level, over 100 is refused. It has no charging or off state. Only this
          // request goes to FF90; FF82 is never touched. Not confirmed on hardware yet.
          name: "Misiom Aries Pro",
          kind: "headset",
          vendorId: 14757,
          productIds: [15649],
          channel: { usagePage: 65424, usage: 1 },
          steps: [{
            request: pad([85, 112], 64),
            parse: (f) => f.length < 3 || f[0] !== 85 || f[1] !== 112 || f[2] < 1 || f[2] > 100 ? null : { capacity: f[2] }
          }]
        },
        {
          // AULA A700 (C-Media dongle, issues #519, #520): AULA Hub 2.3.39's C-Media Xear Service
          // (CmXearService.exe, battery.rs) writes report 55 65 01 to the headset and reads 55 65 <level>
          // <status>: 2 on battery, 3 charging, 4 full (AULA's UI counts both as charging), 1A
          // disconnected. The owner's scan has 55 65 50 02 (80 %, as the generic reader showed) and
          // 55 65 00 1a, sent by the headset on its own. AULA's own lists name the A700 001f; AULA Hub
          // matches it by name, so 0001 counts only with the name. Not confirmed on hardware yet.
          name: "AULA A700",
          kind: "headset",
          vendorId: 14502,
          productIds: [1, 31],
          product: /A700/i,
          channel: { usagePage: 65424, usage: 1 },
          steps: [{
            request: pad([85, 101, 1], 64),
            parse: (f) => {
              const reading = mchoseStatus(f);
              return reading && reading !== OFFLINE && f[3] === 4 ? __spreadProps(__spreadValues({}, reading), { charging: true }) : reading;
            }
          }]
        },
        {
          // MCHOSE's "MC" headset protocol (MC_HEADSET_BATTERY above; issue #229).
          name: "MCHOSE V9 Pro 2",
          kind: "headset",
          vendorId: 14391,
          productIds: [24593],
          channel: { usagePage: 65287, usage: 546 },
          steps: [MC_HEADSET_BATTERY]
        },
        {
          // MCHOSE R9 (3837:6013, issue #386): M HUB lists it next to the V9 Pro 2 as an MC-protocol
          // headset (MC_HEADSET_MODEL_KEYS, report 0x55, READ_BATTERY 0x0B, battery push 04 22). Its owner's
          // scan has both: 01 0B 01 4B and 04 22 01 4B (75 %, the headset at about 80 %), and 04 22 00 FF
          // while asleep.
          name: "MCHOSE R9",
          kind: "headset",
          vendorId: 14391,
          productIds: [24595],
          channel: { usagePage: 65287, usage: 546 },
          steps: [MC_HEADSET_BATTERY]
        },
        {
          // HeadsetControl logitech_astro_a50_gen4 (issue #35): one reply per request, 02 STATUS LEN
          // PAYLOAD, status 0x02 = ok with payload. The base keeps the last level after the headset is
          // off, so the link (0x54, bit 1) is asked first. Battery 0x7c: bit 7 charging, the rest percent.
          // The replies don't say which request they answer, and a late link reply (02 02 01 02) read as the
          // battery showed 2 % now and then (issue #266), so a battery of 3 % or less isn't taken.
          name: "Astro A50 Gen 4",
          kind: "headset",
          vendorId: 39046,
          productIds: [44],
          channel: { usagePage: 65330, usage: 116 },
          steps: [
            { request: pad([2, 84, 0], 64), parse: (f) => f.length < 4 || f[0] !== 2 || f[1] !== 2 ? null : f[3] & 2 ? {} : OFFLINE },
            { request: pad([2, 124, 0], 64), parse: (f) => f.length < 4 || f[0] !== 2 || f[1] !== 2 || (f[3] & 127) <= 3 ? null : { capacity: clampPercent(f[3] & 127), charging: !!(f[3] & 128) } }
          ]
        },
        {
          // HeadsetControl logitech_astro_a50 (Gen 5 base, issue #53): 02 0c LEN 00 CMD HANDLE ...;
          // battery is CMD 0x06, reply byte 6 = percent, byte 8 = docked/charging. Matched on CMD.
          name: "Astro A50 Gen 5",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2844],
          channel: { usagePage: 65330 },
          steps: [{
            request: pad([2, 12, 3, 0, 6, 12], 64),
            parse: (f) => f.length < 9 || f[0] !== 2 || f[1] !== 12 || f[4] !== 6 ? null : { capacity: clampPercent(f[6]), charging: f[8] !== 0 }
          }]
        },
        {
          // MCHOSE keyboards on the 3837:3033 2.4G receiver (G75 V2, G87 V2, K87S, K99 V3; issue #50).
          // From MCHOSE's own web driver (M HUB, mchose.com.cn, the CZ SDK "glw" family): an unnumbered
          // 64-byte report on the collection with no usage, 55 <command> 00 <sum of the next four> <size>
          // <offset lo hi> 00. Command 5 reads the func config (getFuncConfig, offset 64 x profile): its
          // byte 32 (40 in the reply, which starts aa 05) is rf_battery in the low 7 bits and isCharging in
          // the top bit (getFuncConfigStructByData). Command 4, asked before 2026-12-01, is the base info,
          // which holds no battery. Profile 0 is read, as Wireless-Device-Battery-Monitor does (checked there
          // on a G75 V2 on this receiver). Not confirmed on hardware here.
          name: "MCHOSE G75 V2, G87 V2, K87S, K99 V3 (2.4G)",
          kind: "keyboard",
          vendorId: 14391,
          productIds: [12339],
          channel: { usagePage: 1, usage: null },
          steps: [{
            request: pad([0, 85, 5, 0, 56, 56, 0, 0, 0], 65),
            parse: (f) => f.length < 41 || f[0] !== 170 || f[1] !== 5 || f[5] !== 0 || f[6] !== 0 ? null : (f[40] & 127) === 0 ? null : { capacity: clampPercent(f[40] & 127), charging: !!(f[40] & 128) }
          }]
        },
        {
          // ASUS ROG Claymore II (issue #212), as G-Helper reads it (seerge/g-helper, ClaymoreII.cs; an owner's
          // log in its issue #5482): unnumbered output 12 01 on interface 1 (0xFF00/0x0001). The reply,
          // without the report id, is 12 01 .. .. .. <percent> .. .. <charging>; FF AA means asleep.
          // Only 12 01 is sent: G-Helper's other commands on this keyboard change its settings.
          // The same 12 01 reads ROG keyboards G-Helper lists with a battery (AsusKeyboard.cs, Models/Azoth.cs,
          // StrixScopeII.cs, StrixScopeRX.cs); HaloBattery confirmed it on an Azoth and an Azoth X: Azoth 1a83 /
          // its dongle 1a85, Azoth X 1c24 / 1c25, Azoth Extreme 1b3f and SE 1cef, Strix Scope II 96 Wireless
          // 1aae, Scope II 96 RX 1b78, Scope RX TKL Wireless 1a07.
          name: "ASUS ROG Claymore II, Azoth, Strix Scope",
          kind: "keyboard",
          vendorId: 2821,
          productIds: [6507, 6787, 6789, 7204, 7205, 6975, 7407, 6830, 7032, 6663],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{ request: pad([0, 18, 1], 65), parse: (f) => asusKeyboard(f, 5) }]
        },
        {
          // The Falchion family puts the level at byte 10 (byte 5 is a 0-10 gauge there): Falchion 193c / its
          // dongle 193e, Falchion RX LP 1b04 (HaloBattery checked it on hardware).
          name: "ASUS ROG Falchion",
          kind: "keyboard",
          vendorId: 2821,
          productIds: [6460, 6462, 6916],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{ request: pad([0, 18, 1], 65), parse: (f) => asusKeyboard(f, 10) }]
        },
        {
          // Lofree Flow Lite84 on its Compx receiver (HaloBattery lofree.py, from Lofree's own Control HUB;
          // #165 and #557 on hardware). The VXE frame with the keyboard flag 0x80 at byte 5, summing to 0x55:
          // 08 03 .. 80 .. CA asks if it is on (byte 6 = 1), 08 04 .. 80 .. C9 for the level (6) and charging (7).
          // Its receiver is 3554:fa0a, or Apple's 05ac:024f, both named "2.4G Wireless Receiver".
          name: "Lofree Flow Lite84",
          kind: "keyboard",
          vendorId: 13652,
          productIds: [64010],
          product: /^2\.4G Wireless Receiver$/i,
          channel: { usagePage: 65282, usage: 2 },
          steps: lofreeSteps()
        },
        {
          name: "Lofree Flow Lite84",
          kind: "keyboard",
          vendorId: 1452,
          productIds: [591],
          product: /^2\.4G Wireless Receiver$/i,
          channel: { usagePage: 65282, usage: 2 },
          steps: lofreeSteps()
        },
        {
          // Alienware Pro Wireless Gaming Keyboard receiver (HaloBattery alienware.py, a USBPcap of Alienware
          // Command Center; on hardware: 92 %, charging followed the cable): feature report 0E A1, answered
          // as input 0E A1 <level> <state>, state 0x04 = charging. The channel also pushes other 0E frames.
          name: "Alienware Pro Wireless Keyboard",
          kind: "keyboard",
          vendorId: 16700,
          productIds: [8477],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{
            via: "feature-input",
            request: pad([0, 14, 161], 65),
            parse(f) {
              const o = f[0] === 0 ? 1 : 0;
              if (f.length < o + 4 || f[o] !== 14 || f[o + 1] !== 161 || f[o + 2] < 1 || f[o + 2] > 100) return null;
              return { capacity: f[o + 2], charging: f[o + 3] === 4 };
            }
          }]
        },
        {
          // Red Square Alumix TKL (HaloBattery redsquare.py, from conf.red-square.org; tested by its #460
          // reporter): report 7, settings READ (0x8B), the battery after sleep time and debounce. No charging.
          name: "Red Square Alumix TKL",
          kind: "keyboard",
          vendorId: 13357,
          productIds: [58385],
          product: /RSQ[ _]20055/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: pad([7, 5, 1, 1, 10, 7, 139], 33),
            parse: (f) => f.length < 10 || f[0] !== 7 || f[1] !== 5 || f[2] !== 161 || f[6] !== 139 || f[9] < 1 || f[9] > 100 ? null : { capacity: f[9] }
          }]
        },
        {
          // GANSS GS3075T on a SONiX 0c45:fefe receiver (HaloBattery gs3075t.py, level and charge measured by
          // its #379 reporter): AA 10 18 after the zero report id; the reply 55 10 18 has the level at byte 25
          // and 0x01 / 0x02 at 26 on the cable (full / charging). hidapi may keep the zero, so both offsets.
          name: "GANSS GS3075T",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [65278],
          product: /GS3075T/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: pad([0, 170, 16, 24], 33),
            parse(f) {
              const o = f[0] === 0 && f[1] === 85 ? 1 : 0;
              if (f.length < o + 27 || f[o] !== 85 || f[o + 1] !== 16 || f[o + 2] !== 24) return null;
              const level = f[o + 25];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[o + 26] === 1 || f[o + 26] === 2 } : null;
            }
          }]
        },
        {
          // ASUS ROG mice (see asusMouse): the Gladius III AimPoint (issue #118) takes 12 07 unnumbered,
          // the ROG OMNI receiver (issues #86, #424) has its own driver, rog-omni.js.
          name: "ASUS ROG Gladius III AimPoint",
          kind: "mouse",
          vendorId: 2821,
          productIds: [6770],
          channel: { usagePage: 65281 },
          steps: [{ request: pad([0, 18, 7], 65), parse: asusMouse }]
        },
        {
          // HUAWEI 星跃鼠标 GT 竞技版 CD28-S on its NearLink receiver 12d1:10db (issue #319), as HUAWEI GoPlay 13.0.5.185
          // reads it (HidReadDevicePowerInfo; read 2026-12-10): output report 5 (4 off the receiver) on 0xFFB3/1,
          // 05 <sum lo hi of bytes 3-63> 1A 06; the answer repeats 1A at byte 3, FF or FE at byte 7 is an error,
          // AA at byte 3 means no data. Level at byte 8, state at byte 9 (1 on power, 2 full). The ATK NearLink
          // power info, framed Huawei's way. Not confirmed on hardware.
          name: "HUAWEI CD28-S (NearLink receiver)",
          kind: "mouse",
          vendorId: 4817,
          productIds: [4315],
          channel: { usagePage: 65459, usage: 1 },
          steps: [{
            request: pad([5, 32, 0, 26, 6], 64),
            timeoutMs: 2e3,
            parse: (f) => f.length < 10 || f[0] !== 5 || f[3] !== 26 || f[7] === 255 || f[7] === 254 ? null : f[8] === 0 ? OFFLINE : { capacity: Math.min(f[8], 100), charging: f[9] > 0 }
          }]
        },
        {
          // MSI VERSA 300 Elite Wireless (issue #154): the battery query MSI's GM31 answers (0F 20) on
          // 0xFF0D/0x00B0. Reply 0F 20 ..., byte 14: bit 7 charging, the rest the percent. MSI Center's
          // 41 80 is never sent.
          name: "MSI VERSA 300 Elite Wireless",
          kind: "mouse",
          vendorId: 3504,
          productIds: [40482],
          channel: { usagePage: 65293, usage: 176 },
          steps: [{
            request: pad([0, 15, 32], 65),
            parse(f) {
              if (f.length < 15 || f[0] !== 15 || f[1] !== 32 || (f[14] & 127) > 100) return null;
              if (f[14] === 0) return OFFLINE;
              return { capacity: f[14] & 127, charging: !!(f[14] & 128) };
            }
          }]
        },
        {
          // Waizowl OGM 8K receiver (issue #169): the Nordic framing of Darmoshark's N5, whose frames all sum
          // to 0xA1; the frame the scan caught, 1f 00 81 01, does too. 41 00 81 01 asks for the base info;
          // the level is at byte 6, or at 11 when bytes 6-7 are 15 19.
          // 1915:0723 is the Darmoshark N5 receiver, the same frames (HaloBattery #430, 63 %).
          // 0725 is the Darmoshark M5 Pro's "MOJI 8K NRF Dongle" (issue #483): Darmoshark's own web driver (darmoshark.cc,
          // read 2026-12-13) lists it and reads it with this same getPower frame.
          name: "Waizowl OGM 8K",
          kind: "mouse",
          vendorId: 6421,
          productIds: [1832, 1827, 1829],
          channel: { usagePage: 65290, usage: 1 },
          steps: [{
            request: [0, 65, 0, 129, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 222],
            parse(f) {
              if (f.length < 64 || (f[0] & 63) !== 1 || f[3] !== 1) return null;
              if ((f.slice(0, 64).reduce((a, b) => a + b, 0) & 255) !== 161) return null;
              const level = f[6] === 21 && f[7] === 25 ? f[11] : f[6];
              return level >= 1 && level <= 100 ? { capacity: level } : null;
            }
          }]
        },
        {
          // Corsair Void Wireless v2 on its cable (1b1c:2a09, issue #106): wired Bragi devices answer as
          // the receiver target (OpenLinkHub, hs80rgbWU).
          name: "Corsair Void Wireless v2 (cable)",
          family: "Corsair Void Wireless v2",
          kind: "headset",
          wired: true,
          vendorId: 6940,
          productIds: [10761],
          channel: { usagePage: 65346, usage: 1 },
          // framed for Windows like the receivers (issue #514)
          steps: [bragiStep([], BRAGI_RECEIVER, 15, bragiBattery)]
        },
        {
          // The AULA F108 Pro's dongle uses Apple's vendor id (05ac:024f, issue #81), so it is matched on
          // its name. As AULA's own F108 Pro driver reads it (DeviceDriver.exe from AULA_F108Pro_Driver_1.0.0.1,
          // read 2026-12-01; its config: "2.4G TYPE-A" 05AC:024F MI_03, "F108Pro Dongle"): on the command
          // collection with 33-byte reports, at most every 15 s, 00 20 01 and zeros with the sum of the bytes
          // at byte 32 (0x21), 33 bytes written; the answer must start 20 01 00; byte 3 is the level (0 no
          // reading, above 100 counts as 100). No charging state, and no reading on the cable. HaloBattery
          // (aula_f108.py) got 00 20 01 00 21 back when the keyboard showed 33 %.
          name: "AULA F108 Pro (dongle)",
          kind: "keyboard",
          vendorId: 1452,
          productIds: [591],
          product: /F108\s*Pro/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: [0, 32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 33],
            parse: (f) => f.length >= 4 && f[0] === 32 && f[1] === 1 && f[2] === 0 && f[3] >= 1 ? { capacity: Math.min(f[3], 100) } : null
          }]
        },
        {
          // AULA S75 Pro on its 2.4G dongle (05ac:024f, product "2.4G Dongle"; issue #81): AULA's S75Pro driver
          // (DeviceDriver.exe Beta 1.0.0.2, config 05AC:024F MI_03, battery cmd 0x20; decompiled by open-aula,
          // not read here) sends the same 20 01 as the F108 Pro; aula-s75-macos tested it on a real S75 Pro,
          // AulaToolkit and aula-s75-pro-linux agree: reply 20 01 00 <percent>, no charging flag. The owner's
          // scan: its FF60 collection answered the zero ping with zeros; 0f 01 fe 0e on FF59 is a fixed answer
          // (same on a HATOR Rockfall 3 at 50 %), not battery. Matched on the exact name: Keychron and MCHOSE
          // also use 05ac:024f. Not confirmed on hardware yet.
          name: "AULA S75 Pro (dongle)",
          kind: "keyboard",
          vendorId: 1452,
          productIds: [591],
          product: /^2\.4G Dongle$/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: [0, 32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 33],
            parse: (f) => f.length >= 4 && f[0] === 32 && f[1] === 1 && f[2] === 0 && f[3] >= 1 ? { capacity: Math.min(f[3], 100) } : null
          }]
        },
        {
          // GANSS GS3104T-PRO on its 2.4G dongle (05ac:024f, product "GS3104T-PRO 2.4G", issue #497), matched on its
          // name: the id is shared with AULA, AJAZZ, Lofree, Keychron and MCHOSE. GANSS's own web driver
          // (ganss.driveall.cn, read 2026-12-14) lists this exact name and reads GET_DEVICE_INFO (AA 10 18) on the FF60
          // collection: level info[17] (byte 25 of the 55 10 reply), charging info[18]. vigil-watt captured the F108
          // Pro query on a real GS3104T-Pro (00 20 01 .. 21 -> 20 01 00 61 .. = 97 %) and X-Battery reads it the same
          // way, so that is asked first and AA 10 when it gets no answer. The reporter's FF60 answered the scan's zero
          // ping with 55 00, the driveall reply header. Not confirmed on hardware yet.
          name: "GANSS GS3104T-PRO (2.4G dongle)",
          kind: "keyboard",
          vendorId: 1452,
          productIds: [591],
          product: /GS3104T/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: [0, 32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 33],
            parse: (f) => f.length >= 4 && f[0] === 32 && f[1] === 1 && f[2] === 0 && f[3] >= 1 && f[3] <= 100 ? { capacity: f[3] } : null
          }],
          fallbackSteps: [{
            request: pad([0, 170, 16, 24], 33),
            parse(f) {
              const o = f[0] === 0 && f[1] === 85 ? 1 : 0;
              if (f.length < o + 27 || f[o] !== 85 || f[o + 1] !== 16 || f[o + 3] !== 0 || f[o + 4] !== 0) return null;
              const level = f[o + 25];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[o + 26] === 1 } : null;
            }
          }]
        },
        {
          // AULA and EWEADN keyboards on their SONiX 2.4G receiver 0c45:fefe (the scans of issues #109 and #160
          // were taken on the cable, 0c45:8006 / 800a), as AulaToolkit and vigil-watt read them (checked on an
          // X87): output report 0, 20 01 and a last byte that sums the 31 before it; reply 20 01 00 <percent>.
          // AULA's own web hub (aula.driveall.cn, re-checked 2026-12-01) reads the fefe dongles it lists (its HE
          // boards) with GET_DEVICE_INFO instead: AA 10 18 on this collection, the level at byte 25 of the
          // 55 10 reply; that is tried when 20 01 gets no answer (same parse as the GANSS GS3075T entry).
          name: "AULA, EWEADN keyboards (SONiX 2.4G receiver)",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [65278],
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: [0, 32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 33],
            parse: (f) => f.length >= 4 && f[0] === 32 && f[1] === 1 && f[2] === 0 && f[3] >= 1 && f[3] <= 100 ? { capacity: f[3] } : null
          }],
          fallbackSteps: [{
            request: pad([0, 170, 16, 24], 33),
            parse(f) {
              const o = f[0] === 0 && f[1] === 85 ? 1 : 0;
              if (f.length < o + 27 || f[o] !== 85 || f[o + 1] !== 16 || f[o + 3] !== 0 || f[o + 4] !== 0) return null;
              const level = f[o + 25];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[o + 26] === 1 || f[o + 26] === 2 } : null;
            }
          }]
        },
        {
          // AJAZZ AK820 Pro on its 2.4G dongle 0c45:fdfd (issues #307, #314). AJAZZ's own AK820 Pro driver
          // (DeviceDriver.exe, "AJAZZ AK820Pro" Beta 1.0.0.5, read 2026-12-01) opens VID_0C45&PID_FDFD&MI_03 and,
          // at most every 15 s, builds 00 20 01 in a 65-byte buffer; it uses byte 3 of the answer as the level
          // (0 no reading, above 100 counts as 100) and shows no charging state. The routine that sends it (the
          // same code as in AULA's F108 Pro driver, from the same maker; checked in both) puts the sum of the bytes
          // at byte 32, writes 33 bytes and takes only an answer that starts 20 01 00, as Battery Hub 2.0.10 did.
          // On interface 3, the FF60 collection first. On the units seen so far the dongle answers 20 01 00 with
          // level 0, also to AJAZZ's own app (two owners' USB captures, Wireless-Device-Battery-Monitor #774 and
          // #883), which then shows a bars icon, as the keyboard's own screen does. 2.0.11 read byte 3 of the
          // answer to the app's other request (02, its handshake) as 4 bars from one capture at full battery;
          // two owners then saw 100 % while the keyboard showed 3 and 4 of its 5 bars (#314: Bluetooth said
          // 60 %; #334), so that byte is not the level and the bars were dropped. The card says the dongle
          // gives no level (#314, #333, #334) rather than that the keyboard doesn't answer.
          // An AK820 Pro running jdlien's Jackrabbit QMK firmware (github.com/jdlien/ak820-pro) does answer, over
          // the same dongle, a RAW81 v2 packet carrying HC_CONN 07 13 02; its owner tested this on real hardware
          // (#307: 51 %, 3888 mV). That is tried first, briefly; a stock keyboard doesn't answer it and gets the
          // stock request below, as before.
          name: "AJAZZ AK820 Pro (2.4G dongle)",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [65021],
          channel: [{ interface: 3, usagePage: 65376 }, { interface: 3 }],
          steps: [{ request: () => {
            const p = raw81Request();
            return p ? [0, ...p] : null;
          }, parse: raw81Battery, timeoutMs: 400 }],
          fallbackSteps: [{
            request: [0, 32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 33],
            parse(f) {
              if (f.length < 4 || f[0] !== 32 || f[1] !== 1 || f[2] !== 0) return null;
              if (f[3] === 0) throw new Error("keyboard gives no battery level over its 2.4 GHz dongle");
              return { capacity: Math.min(f[3], 100) };
            }
          }]
        },
        {
          // VGN V98Pro V4 keyboards on their 2.4G dongles 391d:2a03 (8K), 2a04 (issue #331), TIMI 2a0a. VGN HUB
          // (drive.vgnlab.com.cn) lists them as "bykeyboard" on 0xFF60/0x61 and reads them with its BY Tech SDK
          // (vendor-bytech, obfuscated): getBatteryStatus, command 0x87, as MyFinder decoded it from that SDK
          // (myfinder-device-battery vgn_v4_keyboard.py; facts only): report 9, 64 bytes, 87 00 00 01 00 00,
          // the last byte 255 minus the sum of the bytes before it (report id included); the answer echoes 87 00
          // .. 01 00, then a length, the level and a flags byte (high nibble set = charging). The owner's scan
          // showed report 9 on this collection with an FE frame, the SDK's own notice. Asked directly here;
          // some dongles may want the SDK's 8K framing (0x66 packets) instead. Not confirmed on hardware.
          name: "VGN V98Pro V4 (2.4G dongle)",
          kind: "keyboard",
          vendorId: 14621,
          productIds: [10755, 10756, 10762],
          channel: { usagePage: 65376, usage: 97 },
          steps: [{
            request: (() => {
              const r = pad([9, 135, 0, 0, 1, 0, 0], 64);
              r[63] = 255 - r.slice(0, 63).reduce((a, b) => a + b, 0) % 256;
              return r;
            })(),
            parse(f) {
              const o = f[0] === 9 ? 1 : 0;
              if (f.length < o + 8 || f[o] !== 135 || f[o + 1] !== 0 || f[o + 3] !== 1 || f[o + 4] !== 0) return null;
              if (f[o + 5] < 2 || f[o + 5] > 56 || f[o + 6] < 1 || f[o + 6] > 100) return null;
              return { capacity: f[o + 6], charging: (f[o + 7] & 240) !== 0 };
            }
          }]
        },
        {
          // AJAZZ AF82 on its 2.4G dongle (05ac:024f, product "2.4G", maker DaKai; issue #81): as AJAZZ's own
          // web driver reads it (ajazz.mkbms.cn, the AF82 page of a-jazz.com links it): it opens the 0x00C0/1
          // collection (or 0xFF00/0x0E) and writes with the report id of that collection's first output report.
          // That id isn't in the owner's scan, so the ids are tried until Windows takes one. Not confirmed on
          // hardware.
          name: "AJAZZ AF82 (2.4G dongle)",
          kind: "keyboard",
          vendorId: 1452,
          productIds: [591],
          product: /^2\.4G$/i,
          channel: [{ usagePage: 192, usage: 1 }, { usagePage: 65280, usage: 14 }],
          steps: [{ request: [0, 85, 170, 128], reportIds: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], parse: ajazzMkbms }]
        },
        {
          // AULA MINI60 HE on its cable (0c45:8032, issue #316; AJAZZ's driveall hub lists this id for AULA):
          // the same GET_DEVICE_INFO as the 0c45:fefc entry below, in one 48-byte packet on the 64-byte reports
          // of 0xFF68, as MyFinder reads the AK980 PRO on its cable (0c45:8039, same collections; confirmed on
          // hardware in its #966): level info[17] (byte 25), charging info[18] == 1. Never the 0xFF67 collection
          // (the lighting and firmware channel). A model without a battery answers 0 and shows nothing. Not
          // confirmed on hardware.
          name: "AULA MINI60 HE",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [32818],
          product: /MINI\s*60\s*HE/i,
          channel: { usagePage: 65384 },
          steps: [{
            request: pad([0, 170, 16, 48, 0, 0, 0, 1, 0], 65),
            parse: (f) => f.length > 26 && f[0] === 85 && f[1] === 16 && f[3] === 0 && f[4] === 0 && f[25] >= 1 && f[25] <= 100 ? { capacity: f[25], charging: f[26] === 1 } : null
          }]
        },
        {
          // AJAZZ AK820 MAX, AULA F87 Pro V2C and other keyboards on the SONiX receiver 0c45:fefc (issue #287), read
          // as AJAZZ's own driver does (ajazz.driveall.cn, its GET_DEVICE_INFO in the layout-classic bundle; it
          // lists 0c45:fefc for the AK820 MAX): the 48-byte device info in two 24-byte packets on the 33-byte
          // reports of 0xFF80/0x0001, request AA 10 18 <addr lo> <addr hi> 00 <last packet> 00, reply
          // 55 10 <len> <addr lo> <addr hi> .. with the info from byte 8: the level is info[17] (byte 25) and
          // charging is info[18] == 1 (byte 26), as its screens show them. The AK820 MAX's scan (#287) shows the
          // protocol on that collection: the dongle's 55 FC 04 "2.4G disconnected" notice. HaloBattery and
          // Wireless-Device-Battery-Monitor read the same byte but sent 00 for the length. Not yet confirmed on
          // hardware.
          name: "AJAZZ AK820 MAX, AULA F87 Pro (SONiX 2.4G receiver)",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [65276],
          channel: { usagePage: 65408, usage: 1 },
          steps: SONIX_INFO_STEPS
        },
        {
          // Weikav NUT75, NUT65 V2 and MOX65 on the SONiX receiver 0c45:fef9 (issue #364): Weikav's own web
          // driver (weikav.driveall.cn, layout-classic bundle, read 2026-12-04) lists fef9 for these three and
          // reads them with the same GET_DEVICE_INFO (batteryLevel info[17], chargeStatus info[18]). It opens
          // any of the pages FF68, FF80, FF60, FF00, FF01, FF1B; #364's receiver has FF60, where its scan caught
          // the 55 FC 04 "2.4G disconnected" notice. Not confirmed on hardware.
          name: "Weikav NUT75, NUT65 V2, MOX65 (SONiX 2.4G receiver)",
          kind: "keyboard",
          vendorId: 3141,
          productIds: [65273],
          channel: [{ usagePage: 65408, usage: 1 }, { usagePage: 65376 }],
          steps: SONIX_INFO_STEPS
        },
        {
          // NuPhy keyboards as NuPhy IO reads them (its web app, drive.nuphy.io, re-checked 2026-12-01), on the
          // collection with no usage (unnumbered 64-byte reports): 55 <cmd> 00 <sum> <len> <off lo> <off hi> 00,
          // the sum the low byte of bytes 4-63; replies start AA <cmd>, data from byte 8. GetBase (04, 16 bytes)
          // gives the current mode at byte 8; the battery is one byte of GetFunc (05) at mode x 64 + 32
          // (getBatteryState): percent in bits 0-6, charging in bit 7. When GetBase gets no answer, offset 0x20
          // (mode 0) is read, as TaskbarVitals nuphy.cpp does (checked on a WH80 on its cable 19f5:a011). NuPhy IO
          // drives the WH80's dongle 8f01 as the keyboard itself (issue #300); the U1 dongle 2620 (#291) it opens
          // only to update its firmware, and it shows a battery only for the WH80. On a real Air75 V3 ISO Dongle
          // (2620; PR #450, issue #448) GetBase and GetFunc were refused (AA <cmd> FF, no data), so that answer says
          // the dongle gives no level, as for the AK820 Pro. Not checked with the Node, Kick75 or Halo Lite on 2620.
          // Dongles not yet confirmed.
          // The Node 75 and Node 100 on their cables (1030-103c, every layout NuPhy IO lists, read 2026-12-04;
          // issue #291) are keyboards to NuPhy IO, read the same way. Not yet confirmed.
          name: "NuPhy keyboards (NuPhy IO)",
          kind: "keyboard",
          vendorId: 6645,
          productIds: [40977, 36609, 9760, 4144, 4145, 4146, 4147, 4148, 4149, 4150, 4151, 4152, 4154, 4155, 4156],
          channel: { usagePage: 1, usage: null },
          steps: [
            {
              request: [0, 85, 4, 0, 16, 16, 0, 0, 0],
              parse(f, p) {
                if (nuphyRefused(f, 4, p)) throw new Error(NUPHY_NO_LEVEL);
                return f.length < 9 || f[0] !== 170 || f[1] !== 4 || f[5] !== 0 || f[6] !== 0 ? null : { _nuphyMode: f[8] <= 7 ? f[8] : 0 };
              }
            },
            { request: (reading) => nuphyFuncRequest(nuphyOffset(reading)), parse: (f, p, reading) => nuphyBattery(f, nuphyOffset(reading), p) }
          ],
          // The runner calls parse(frame, productId, reading): the offset is fixed here, not taken from it (PR #450).
          fallbackSteps: [{ request: nuphyFuncRequest(32), parse: (f, p) => nuphyBattery(f, 32, p) }]
        },
        {
          // AJAZZ AJ200 / AJ200P "NL AI" mice on their receivers (vendor 0x363c, issue #293), from OpenMouse
          // mouse-protocol (docs/ajazz-aj200p.md, checked on the ED1C receiver) as Wireless-Device-Battery-Monitor
          // documents it (ajazz_aj200p.rs): report 0B, 0B 13 reads identity and battery; the reply 0A or 0B, 13,
          // <length>, 00 = ok, then the payload: [13] charging, [14] level, [16] 1 = on the receiver. The same
          // 0B 13 as ATK's Hechi mice below.
          name: "AJAZZ AJ200 (NL AI)",
          kind: "mouse",
          vendorId: 13884,
          productIds: [60672, 60677, 60680, 60682, 60684, 60700, 60702, 60710, 64520, 64522, 64524, 64540, 64542, 64550],
          channel: { usagePage: 65440, usage: 2 },
          steps: [{
            request: [11, 19, 0],
            parse: (f) => f.length < 21 || f[0] !== 10 && f[0] !== 11 || f[1] !== 19 || f[2] < 18 || f[3] !== 0 || f[18] < 1 || f[18] > 100 ? null : { capacity: f[18], charging: f[17] === 1 && f[20] !== 1 }
          }]
        },
        {
          // AJAZZ AJ179 V2 on its 2.4G receiver 249A:5C2F (XCTECH "Wireless-Receiver"; issues #105, #112,
          // #351), from thumb2086's PR #353, checked on a real mouse. Only MI_02 takes the 32-byte output
          // report, so the entry names the interface. Report 0x10 asks for the battery; the reply echoes it:
          //   10 00 01 0B 4E 36 32 34 84 01 11 01 00 5F 01 00 .. 00 E1
          // byte 13 = percent (seen 13 to 100), byte 12 bit 0 = charging. With the mouse off the receiver can
          // still answer from its cached frame. AJAZZ's own driver only writes settings and never reads it.
          // The output report has no report id, so on Windows the request goes out as report 0 + 32 bytes
          // (issues #405, #112: a VALKYRIE VK M3, model "M220" in bytes 4-7, answered only that way, 67 %
          // six times in a row); the first byte as report 0x10 got no answer there. That old framing stays as
          // the fallback.
          name: "AJAZZ AJ179 V2",
          kind: "mouse",
          vendorId: 9370,
          productIds: [23599],
          channel: { interface: 2 },
          steps: [{ request: pad([0, 16], 33), parse: aj179Battery }],
          fallbackSteps: [{ request: pad([16], 32), parse: aj179Battery }]
        },
        {
          // The AJ179 V2 on its cable while it charges (issue #548: the owner saw an "AJAZZ AJ179" appear then).
          // AJAZZ's config.xml (as Ajazzy lists it) gives the AJ179 V2 (N624) the cable ids 248A:5C2E, 5D2E and
          // 5E2E (also in thumb2086's PR #353; #105 was one on 5D2E), with the same 0x10 request on MI_02 as the
          // receiver; Ajazzy reads an AJ179 V2 MAX this way over its cable. Not confirmed on an AJ179 V2 cable.
          name: "AJAZZ AJ179 V2 (cable)",
          kind: "mouse",
          vendorId: 9354,
          productIds: [23598, 23854, 24110],
          wired: true,
          channel: { interface: 2 },
          steps: [{ request: pad([0, 16], 33), parse: aj179Battery }],
          fallbackSteps: [{ request: pad([16], 32), parse: aj179Battery }]
        },
        {
          // Keychron Nape Pro trackball (ZMK) on the Link-KM receiver 3434:d026 or its own cable 0440, from
          // nvalis/nape_pro (docs/protocol-reference.md, checked on a real d026), KeychronNapeBatteryWidget and
          // NapeBar: on the raw HID collection 0xFF60/0x61 (32-byte reports), B2 asks the receiver for its three
          // slots (at bytes 2, 7, 12: vid and pid big-endian, then 1 = linked; the Nape Pro is pid 4004), and
          // A7 31, passed to the trackball, answers A7 31 <level> <charging>. A7 31 is only sent once a Nape Pro
          // is linked. d027 (issue #292) is a keyboard-and-mouse receiver like the Link-KM, so it is asked too.
          name: "Keychron Nape Pro",
          kind: "mouse",
          vendorId: 13364,
          productIds: [53286, 53287, 1088],
          channel: { usagePage: 65376, usage: 97 },
          steps: [
            { request: [0, 178], parse: (f, productId) => productId === 1088 ? {} : napeLinked(f) },
            { request: [0, 167, 49], parse: (f) => f.length < 4 || f[0] !== 167 || f[1] !== 49 || f[2] < 1 || f[2] > 100 ? null : { capacity: f[2], charging: f[3] === 1 } }
          ]
        },
        {
          // GameSir Nova 2 Lite on its receiver (3537:1098) or cable (100f), as GameSir's own app reads it (GameSir
          // Connect 1.17.7, model T4N2, sapjoyuniapis.dll SAPJoyUniDevice_GetDeviceInfo; read 2026-12-01): 01 01 on
          // the 0xFF7A collection (64-byte reports, no report id); the first answer that isn't an F4 frame (the
          // controller's state) is the device info: bytes 0-5 the receiver's address, byte 18 the level, FF while
          // charging (no level then). Issue #284. 1040 ("XBOX 360 For Windows", the GameSir Nova Lite) was taken
          // from other projects, isn't in GameSir's app, and didn't answer this on two owners' Nova Lite (issues
          // #428, #438), so it is left out.
          name: "GameSir Nova 2 Lite",
          kind: "controller",
          vendorId: 13623,
          productIds: [4248, 4111],
          channel: { usagePage: 65402 },
          steps: [{
            request: [0, 1, 1],
            parse: (f) => f.length < 19 || f[0] === 244 ? null : f[18] === 255 ? { charging: true } : f[18] >= 1 ? { capacity: Math.min(f[18], 100), charging: false } : null
          }]
        },
        {
          // GameSir Super Nova on its receiver 3537:103E ("Controller (GameSir-Dongle)", issue #430). Its vendor
          // collection 0xFFA0/0x0001 takes output report 07 (32 bytes) and answers on input report 06 (64 bytes):
          //   request 07 03 0A 01      reply 06 <len> 0A 01 .. byte 13 = percent, FF = charging (no level then)
          // From Wireless-Device-Battery-Monitor gamesir_sapjoy.rs (taken from GameSir's own client, confirmed on a
          // NovaPro there) and myfinder-device-battery gamesir.py (same bytes, 103E named "GameSir Super Nova").
          // GameSir Connect itself was only read for the Nova 2 Lite (T4N2). The report 06 frames that come by
          // themselves (the controller's state, as in the owner's scan) don't echo 0A 01 and are not taken.
          name: "GameSir Super Nova",
          kind: "controller",
          vendorId: 13623,
          productIds: [4158],
          channel: { usagePage: 65440, usage: 1 },
          steps: [{
            request: pad([7, 3, 10, 1], 32),
            parse: (f) => f.length < 15 || f[0] !== 6 || f[2] !== 10 || f[3] !== 1 ? null : f[13] === 255 ? { charging: true } : f[13] >= 1 ? { capacity: Math.min(f[13], 100), charging: false } : null
          }]
        },
        {
          // BEITONG BTP-KP70A on its XInput dongle 20bc:5130 (issue #458), as BEITONG's own iControl 1.0.6 reads
          // it (kp70.js, read 2026-12-12): the 0x00FF/0x0003 collection, 64-byte reports, report 2. Its base-info
          // request is header 0x15 (command 5, sub 1); the answer 02 15 <level> .. <charge state, low nibble,
          // 1 = charging>. The owner's scan caught one by itself: 02 15 54 00 .. = 84 %, while Windows' coarse
          // Xbox reading said full. The bytes iControl's native module appends to the request weren't read, so
          // the dongle's own 02 15 reports are taken too. Not confirmed on hardware.
          name: "BEITONG BTP-KP70A",
          kind: "controller",
          vendorId: 8380,
          productIds: [20784],
          channel: { usagePage: 255, usage: 3 },
          steps: [{
            request: pad([2, 21], 64),
            timeoutMs: 2e3,
            parse: (f) => f.length < 5 || f[0] !== 2 || f[1] !== 21 || f[2] < 1 || f[2] > 100 ? null : { capacity: f[2], charging: (f[4] & 15) === 1 }
          }]
        },
        {
          // MCHOSE K87 V3 / G87 V3 on the 2.4G receiver 3837:1015 (issue #305), as MCHOSE's own M HUB reads it
          // (CZ SDK QhwSDK.getBattery, command 2308 = 0x0904, filter 0xFF80/0x0001; re-checked 2026-12-01; also
          // Wireless-Device-Battery-Monitor mchose_qhw.rs): 4D 01 03 00 04 09 00 <seq> <xor of bytes 2-7>; the
          // reply 4D 01 03 02 04 09 00 <seq> <state> <level> has state 0 on battery, 1 charging, 2 full.
          name: "MCHOSE K87 V3, G87 V3 (2.4G)",
          kind: "keyboard",
          vendorId: 14391,
          productIds: [4117],
          channel: { usagePage: 65408, usage: 1 },
          steps: [{
            request: () => qhwRequest(),
            parse: (f) => f.length < 10 || f[0] !== 77 || f[1] !== 1 || f[2] !== 3 || f[3] !== 2 || f[4] !== 4 || f[5] !== 9 || f[8] > 2 || f[9] < 1 || f[9] > 100 ? null : { capacity: f[9], charging: f[8] === 1 }
          }]
        },
        // HECATE G5 Max headset (issue #310), as HECATE's own app reads it (HECATE 1.2.0, Connecter_G5Max and its
        // device files 005_g5max, 024_g5maxdock, 030_g5max_v2; read 2026-12-01): D0 35 BB 01 00 on the receiver,
        // E0 35 BB 01 00 on the cable (also Wireless-Device-Battery-Monitor #386, captured from the app and checked
        // on the headset). A receiver that was just plugged in stays silent until it gets ED 01 on its LED
        // collection; the app sends that when the headset appears, then asks 200 ms later. Here it is sent only
        // when nothing answers, at most every 5 minutes (sent on every poll it made the audio crackle, #929).
        // The receiver a00b; the dock edition's base a228 and the G5 MAX v2's receiver a23f (not yet confirmed).
        hecate("HECATE G5 Max", [40971], 208, /mi_03&col03/i, /mi_03&col04/i),
        hecate("HECATE G5 Max (dock base)", [41512], 208, /mi_04&col03/i, /mi_04&col04/i),
        hecate("HECATE G5 MAX v2", [41535], 208, /mi_04&col03/i, /mi_04&col04/i),
        // On the cable: the G5 Max a211, the dock edition's headset a229 and the G5 MAX v2 a23e.
        hecate("HECATE G5 Max (cable)", [41489, 41513, 41534], 224, /mi_03&col02/i, /mi_03&col03/i, { wired: true }),
        // HECATE G3 Max (issue #453): Edifier's HECATE 1.2.0 and 5.1.3 drive the g3max and g3maxdock device files
        // with the G5 Max code (Connecter_G5Max), on these collections: the dock base a22b and the receiver
        // a226 (asked on col03, woken on col04); on the cable a22a and a225 (col02 / col03). Read 2026-12-10.
        // Not confirmed on hardware.
        hecate("HECATE G3 Max", [41515, 41510], 208, /mi_03&col03/i, /mi_03&col04/i, { family: "HECATE G3 Max" }),
        hecate("HECATE G3 Max (cable)", [41514, 41509], 224, /mi_03&col02/i, /mi_03&col03/i, { family: "HECATE G3 Max", wired: true }),
        {
          // ATK NearLink mice and dongles (issue #129), as ATK's own hub reads them (hub.atk.pro 3.2.34,
          // EVISION controller, class qr extends Aee; read 2026-12-01): every id on collection 0xFFB2/1;
          // <request code lo hi> 1a = power info; the reply starts with the same request code, data from
          // byte 7 holds the level (capped at 100), then charging. The report id is 4 unless the hub's list
          // marks the id as a dongle or NearLink link (init: isWireless -> reportId 5): 108c, the 8K NearLink
          // dongle, gets 5; the X1 NearLink 108b, A9 Ultimate NearLink 11b5 and F1 NearLink 1156 (listed as
          // wired8K) and the other 8K dongle 1179 (listed with no link type) get 4. Each falls back to the
          // other id when Windows refuses the report or nothing answers. Not confirmed on hardware.
          name: "ATK X1 NearLink",
          kind: "mouse",
          vendorId: 14139,
          productIds: [4236],
          channel: [{ usagePage: 65458 }, { usagePage: 65457 }],
          steps: [evisionPower(5)],
          fallbackSteps: [evisionPower(4)],
          fallbackOnRefusal: true
        },
        {
          name: "ATK X1 NearLink",
          kind: "mouse",
          vendorId: 14139,
          productIds: [4235, 4473, 4533, 4438],
          channel: [{ usagePage: 65458 }, { usagePage: 65457 }],
          steps: [evisionPower(4)],
          fallbackSteps: [evisionPower(5)],
          fallbackOnRefusal: true
        },
        {
          // EWEADN's 2.4 GHz receiver 056d:c077 for the DK87, DK68, DK75 and T75 keyboards (issue #350), as
          // EWEADN's own web hub reads it (hub.eweadn.cn/zhwx/web, read 2026-12-03): command getPoorNum 1F as
          // output report 6 of 32 bytes, framed <cmd> <offset lo hi> <length - 7> <16-bit sum lo hi> 00:
          // 1F 00 00 19 38 00 00. The reply starts 1F 00; data byte 7 is the level, 8 the state (0 on
          // battery, 1 charging, 2 full), 9 = 1 a low-battery warning. The hub opens the interface holding
          // 0xFF87 and 0xFF88 without saying which carries report 6, so both are tried. Not confirmed on hardware.
          name: "EWEADN DK87 / DK68 / DK75 / T75 (2.4 GHz receiver)",
          kind: "keyboard",
          vendorId: 1389,
          productIds: [49271],
          channel: [{ usagePage: 65415 }, { usagePage: 65416 }],
          steps: [{
            request: pad([6, 31, 0, 0, 25, 56, 0, 0], 33),
            parse: (f) => {
              const o = f[0] === 6 && f[1] === 31 ? 1 : f[0] === 31 ? 0 : -1;
              if (o < 0 || f[o + 1] !== 0 || f.length < o + 10) return null;
              const level = f[o + 7];
              const state = f[o + 8];
              if (state === 2) return { capacity: 100, charging: false };
              return level >= 1 && level <= 100 ? { capacity: level, charging: state === 1 } : null;
            }
          }]
        },
        {
          // Icefall PRO G375 on I-CHIP's 379a:0921 (issue #297), read as I-CHIP's own SDK (@ichipcn/hid-sdk 1.0.11,
          // readBattery) reads it: the same report 6 framing as EWEADN's above, command 1F, read 2 bytes:
          // 1F 00 00 02 <16-bit sum 21 00> 00, on 0xFF87/0x0020. The answer's data is <percent> <charging>, after
          // the result byte 55 (ok). The owner's scan already holds it: 06 1f 00 00 0a e3 00 55 64 01 at 100 %.
          // Full counts as not charging, as elsewhere. Not confirmed on hardware below 100 % yet.
          name: "Icefall PRO G375 (I-CHIP)",
          kind: "keyboard",
          vendorId: 14234,
          productIds: [2337],
          channel: { usagePage: 65415, usage: 32 },
          steps: [{
            request: pad([6, 31, 0, 0, 2, 33, 0, 0], 64),
            parse: (f) => {
              const o = f[0] === 6 && f[1] === 31 ? 1 : f[0] === 31 ? 0 : -1;
              if (o < 0 || f.length < o + 9 || f[o + 6] !== 85) return null;
              const level = f[o + 7];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[o + 8] !== 0 && level < 100 } : null;
            }
          }]
        },
        // AJAZZ NearLink mice: the AJ159 NL P (dongle 6425, cable 6d25) and AJ159 NL (dongle 6426, cable 6d26,
        // issue #345). Ids from AJAZZ's own driver config; frames from alfaisaldev's AJ159 NL P reader,
        // measured on the mouse against AJAZZ's app. Output report 6 on 0xFFB2: 06 <class> <length> 00 00
        // <type> <value>. Class 05 is the read-only info block the app reads at start: the reply's value
        // starts at byte 6, with the product id at bytes 7-8 (zero while the mouse sleeps) and the level at 13.
        // The mouse also pushes 06 fa 03 00 00 03 <level> <charge> every ~30 s (#345's scan: 32 = 50 %);
        // charge 1 means charging, but only the mouse's cable says it truly. Other classes change settings:
        // never sent. The AJ179 NL P (dongle 642e, cable 6d2e, issue #62) is listed in the same AJAZZ driver
        // config on the same interface, with only its pictures and buttons different, so it is read the same way.
        // Not confirmed on hardware.
        ...[[[25637, 25638, 25646], false], [[27941, 27942, 27950], true]].map(([productIds, wired]) => ({
          name: wired ? "AJAZZ AJ159 NearLink (cable)" : "AJAZZ AJ159 NearLink",
          family: "AJAZZ AJ159 NearLink",
          kind: "mouse",
          vendorId: 30568,
          productIds,
          wired,
          channel: { usagePage: 65458 },
          steps: [{
            request: pad([6, 5, 1, 0, 0, 0], 64),
            parse: (f) => {
              if (f.length >= 8 && f[0] === 6 && f[1] === 250 && f[2] === 3 && f[5] === 3) {
                return f[6] >= 1 && f[6] <= 100 ? { capacity: f[6], charging: wired && f[7] === 1 } : null;
              }
              if (f.length < 14 || f[0] !== 6 || f[1] !== 5) return null;
              if (f[7] === 0 && f[8] === 0) return null;
              return f[13] >= 1 && f[13] <= 100 ? { capacity: f[13] } : null;
            }
          }]
        })),
        ...[
          [13364, "Keychron Ultra-Link 8K", [53288]],
          [13869, "SKN Ultra-Link 8K", [53288]],
          // Keychron's Wireless Link-KM 362d:d107 (Type A, issue #342) / d108 (Type C): the Launcher always uses this
          // 8K mouse protocol when 0xFFC1/0x0001 is there (read 2026-12-13). Not confirmed on hardware.
          [13869, "Keychron Link-KM", [53511, 53512]],
          // VGN's "vgn-kc2" mice read the same b3 06 (its web driver; vendor driver decoded): cables and receivers.
          [14621, "VGN (Keychron platform)", [4156, 4157, 4165, 4131, 4132, 4162, 4163, 4133, 4134, 6709, 6710, 6718, 6688, 6689, 6715, 6716, 6690, 6691]]
        ].map(([vendorId, name, productIds]) => ({
          // Keychron's 8K receiver, also sold under Keychron's SKN brand (issue #164). From the Linux
          // keychron-battery-dkms module and HaloBattery issue #373, checked there on a real M6 8K:
          // output report b3 06 on 0xFFC1, the reply b4 06 ... holds level | 0x80 (charging) at byte 20.
          // Windows refuses it as a feature report. Keyboards behind the receiver may not answer.
          name,
          kind: "mouse",
          vendorId,
          productIds,
          channel: { usagePage: 65473, usage: 1 },
          steps: [{
            request: pad([179, 6], 64),
            // Keychron Launcher also takes the receiver's pushed status, b6 e2 <mode> <linked> <charging> <level>
            // (its "monitor-base" frame; #164's scan: b6 e2 01 01 00 55 = 85 %, the owner's level)
            parse: (f) => f.length >= 6 && f[0] === 182 && f[1] === 226 ? f[3] !== 1 ? null : f[5] >= 1 && f[5] <= 100 ? { capacity: f[5], charging: f[4] !== 0 } : null : f.length < 21 || f[0] !== 180 || f[1] !== 6 ? null : (f[20] & 127) === 0 || (f[20] & 127) > 100 ? OFFLINE : { capacity: f[20] & 127, charging: f[20] >= 128 }
          }]
        })),
        {
          // Razer BlackShark V3 and V3 Pro, cable and dongle (issue #21). openrazer PR 2794 (from Synapse
          // captures), secbird (checked on a V3 Pro, both PIDs) and Joule (checked on a V3) agree:
          // output report 2 on 0xFF14, 64 bytes, XOR of bytes 0-61 in byte 62:
          //   02 00 60 00 00 00 04 00 00 80 21 00 00 ... <xor>    class 0x21 = battery
          //   reply 02 02 60 00 00 00 05 00 00 80 21 01 01 <level> (01 = reply, 02 = the headset's own push)
          // 0xff means the radio link isn't up. Asking every ~2 s is reported to drop the link; our poll
          // is a minute by default and never under 10 s.
          name: "Razer BlackShark V3",
          kind: "headset",
          vendorId: 5426,
          productIds: [1398, 1399, 1401, 1402],
          channel: { usagePage: 65300, usage: 1 },
          steps: [blackSharkV3Battery()]
        },
        {
          // Razer BlackShark V3 for PlayStation, "BlackShark V3 PS HID" 1532:101E (issue #516). Synapse 4's own
          // module for 101E registers rzDeviceType AudioValkyrie, the BlackShark V3's class, with 101E as its own
          // dongle (OpenSynapse's audit of the Synapse bundles; RazerValkyrieHeadsetProtocol: 21 00 00 with
          // byte 9 = 0x80, reply 21 01 01 <level>). The owner's scan caught Synapse's own EQ read in the same
          // framing on FF14 report 2 (02 02 60 .. 0f 00 00 80 15 01 0b .., XOR in byte 62). 101F (its cable) is
          // left out: there byte 9 is 0x00. Not confirmed on hardware.
          name: "Razer BlackShark V3 for PlayStation",
          kind: "headset",
          vendorId: 5426,
          productIds: [4126],
          channel: { usagePage: 65300, usage: 1 },
          steps: [blackSharkV3Battery()]
        },
        {
          // The X9's protocol behind a C-Media dongle (HeadsetControl mchose_v9_pro, issue #43).
          // 291d:385d is C-Media's generic dongle id, also on the GamePro Skadi (#318) and the Secret Gear SX2
          // Ultra (#488), which don't answer this; MCHOSE's M HUB itself takes only the "V9 PRO", "G9 PRO" and
          // "S9 PRO" names (the S9 PRO, issue #583: M HUB main-CFtD5eBZ.js, read 2026-12-21, same BLK profile).
          // Headset firmware 0024 / dongle 0012 answers 55 65 <level> 00 on battery: an owner's probe on real
          // hardware (#43) got 55 65 28 00 at 40 %, as M HUB showed. So state 0 counts as on battery here.
          name: "MCHOSE V9 PRO",
          kind: "headset",
          vendorId: 10525,
          productIds: [14429],
          product: /\b[VGS]9\s*PRO\b/i,
          channel: { usagePage: 65424 },
          steps: [{
            request: pad([85, 101, 1], 64),
            parse: (f) => mchoseStatus(f) || (f.length >= 4 && f[0] === 85 && f[1] === 101 && f[3] === 0 && f[2] >= 1 && f[2] <= 100 ? { capacity: f[2], charging: false } : null)
          }]
        },
        {
          // ENDORFY Viro Wireless on its 2.4G receiver 3738:00ee (issue #401), as ENDORFY's own Viro Studio 1.0.0.4
          // reads it (C-Media's CmHidra SDK; read 2026-12-10): it writes 55 65 01 (64 bytes) to the collection with
          // report 0x55 ("Set Battery HID") and takes 55 65 <level> <state> back, state 3 = charging, 0x1A = no
          // level yet. The same C-Media message as the MCHOSE V9 PRO. Viro Studio's own driver files name 0072
          // (the black Viro Wireless, issue #474) and 00F0 as the same device (read 2026-12-12). Not confirmed on
          // hardware.
          name: "ENDORFY Viro Wireless",
          kind: "headset",
          vendorId: 14136,
          productIds: [238, 114, 240],
          channel: { usagePage: 65299, usage: 1 },
          steps: [{ request: pad([85, 101, 1], 64), parse: mchoseStatus }]
        },
        {
          name: "Logitech G633, G933",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2652, 2697, 2651, 2695],
          channel: LOGITECH_CHANNEL,
          steps: [hidppVoltageStep([8, 10], G633_CURVE)]
        },
        ...Object.entries(G733_CURVES).map(([pid, points]) => ({
          name: "Logitech G733",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [Number(pid)],
          channel: LOGITECH_CHANNEL,
          steps: [hidppVoltageStep([8, 10], points)]
        })),
        {
          name: "Logitech G533",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2662],
          channel: __spreadProps(__spreadValues({}, LOGITECH_CHANNEL), { interface: 3 }),
          steps: [hidppVoltageStep([7, 1], G533_CURVE)]
        },
        {
          name: "Logitech G535",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2756],
          // HeadsetControl writes to the media-key collection, which Windows refused on one PC (issue
          // #143, "Cannot write to hid device"); the HID++ long collection comes first.
          channel: [LOGITECH_CHANNEL, { usagePage: 12, usage: 1, interface: 3 }],
          steps: [hidppVoltageStep([5, 13], G535_CURVE)]
        },
        {
          name: "Logitech G PRO",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2727, 2730, 2811, 2812],
          channel: LOGITECH_CHANNEL,
          steps: [hidppVoltageStep([6, 13], GPRO_CURVE)]
        },
        {
          name: "Logitech PRO X Wireless",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2746],
          channel: LOGITECH_CHANNEL,
          steps: [hidppVoltageStep([6, 13], PRO_X_WIRELESS_CURVE)]
        },
        {
          // FIFINE HT6 (HeadsetControl fifine_ht6.hpp, PR #628 on hardware): the MCHOSE X9 protocol.
          name: "FIFINE HT6",
          kind: "headset",
          vendorId: 12610,
          productIds: [195],
          channel: { usagePage: 65424, usage: 1 },
          steps: [{ request: pad([85, 101, 1, 0], 64), parse: mchoseStatus }]
        },
        {
          // Corsair HS80 RGB Wireless (0a69) and Virtuoso RGB Wireless XT (0a62) on their cable answer for
          // themselves (target 0x08): HaloBattery for the HS80, HeadsetControl corsair_virtuoso_xt resolveTarget.
          name: "Corsair HS80 RGB, Virtuoso XT (cable)",
          family: "Corsair HS80 RGB, Virtuoso XT",
          kind: "headset",
          wired: true,
          vendorId: 6940,
          productIds: [2665, 2658],
          channel: { usagePage: 65346, usage: 1 },
          steps: [bragiStep([], BRAGI_RECEIVER, 15, bragiBattery)]
        },
        {
          // Corsair SABRE v3 PRO (issue #249), Slipstream V2: 00 <endpoint> 01 01 02 0F, 513 bytes to the
          // receiver (endpoint 1), 65 on the cable (endpoint 0); reply <endpoint> .. 01 02 <status> <lo> <hi>,
          // tenths. HaloBattery corsair.py sabre_v3 (#543: 01 00 01 02 00 ac 03 = 94 %).
          name: "Corsair SABRE v3 PRO",
          kind: "mouse",
          vendorId: 6940,
          productIds: [11074],
          channel: { usagePage: 65346, usage: 1 },
          steps: [{ request: pad([0, 1, 1, 1, 2, 15], 513), parse: slipstreamV2(1) }]
        },
        {
          name: "Corsair SABRE v3 PRO (cable)",
          kind: "mouse",
          wired: true,
          vendorId: 6940,
          productIds: [11075],
          channel: { usagePage: 65346, usage: 1 },
          steps: [{ request: pad([0, 0, 1, 1, 2, 15], 65), parse: slipstreamV2(0) }]
        },
        {
          name: "Razer BlackShark V2 HyperSpeed, Kraken V4 (dongle)",
          kind: "headset",
          vendorId: 5426,
          productIds: [1381, 1388],
          channel: { usagePage: 65300, usage: 1 },
          steps: [razerMediaTek(128)]
        },
        {
          // On the cable; the V2 HyperSpeed's dongle goes quiet while it is plugged in. 0567 is the Kraken V4
          // Pro headset on its cable (Sebax95's detector, the same frame Synapse sends); its dock is left out.
          name: "Razer BlackShark V2 HyperSpeed, Kraken V4, Kraken V4 Pro (cable)",
          kind: "headset",
          vendorId: 5426,
          productIds: [1390, 1387, 1383],
          channel: { usagePage: 65300, usage: 1 },
          steps: [razerMediaTek(0)]
        },
        {
          // EPOS BTD 800 Bluetooth dongle (1395:0382, issue #324) with an EPOS headset behind it: the battery
          // request EPOS Gaming Suite sends (kind 4 to node 4, group 12 command 03). The owner's scan caught the
          // answer EPOS's own app got, 01 EB FE 01 00 01 00 04 00 06 00 F8 00 12 00 03 00 64 00 = 100 % (CRC
          // checked), so the layout is confirmed on this dongle; our own request is not confirmed yet.
          name: "EPOS BTD 800",
          kind: "headset",
          vendorId: 5013,
          productIds: [898],
          channel: { usagePage: 65535, usage: 1 },
          steps: [{ request: [1, 235, 254, 1, 0, 4, 0, 4, 0, 4, 0, eposCrc(EPOS_BATTERY_BODY), 0, ...EPOS_BATTERY_BODY], parse: eposBattery }]
        },
        {
          // Checked on a real dongle: class 0x21 answers 02 02 60 .. 80 80 21 01 01 5f = 95%, and class
          // 0x2a answers 00 in byte 13 off the cable and 01 on it (a sweep of 0x00-0x3f, only 0x2a moved).
          name: "Razer Barracuda X Chroma",
          kind: "headset",
          vendorId: 5426,
          productIds: [1396],
          channel: { usagePage: 65300, usage: 1 },
          steps: [razerMediaTek(128), {
            request: razerHeadsetRequest(42),
            // 0x2a says "on the cable"; shown as charging even at 100%, as Logitech's full state is.
            parse: (f) => f.length < 14 || f[0] !== 2 || f[10] !== 42 || f[12] !== 1 || f[13] > 1 ? null : { charging: f[13] === 1 }
          }]
        },
        {
          // Razer BlackShark V2 Pro (2020) and Nari: the Avnera exchange (HaloBattery blackshark2020.py with
          // real frames; Modzeleczek/RazerNariBatteryLevel). Reply FF 0F 05 FE ...: byte 11 power state
          // (09 charging, 06 charge complete), 12-13 millivolts big-endian, 0 when off.
          // 0536 is the Barracuda X (2021) dongle (openrazer #1753 #2380; nightdevx/barracuda-x-battery): the
          // same Avnera collections (FF00 with the 64-byte feature report, FFC0 sending report 64 link status
          // 01 / 03, as DiabloFox/Razer-Audio-PC decoded from Synapse) as in its owner's scan (issue #326).
          // Not confirmed on hardware for 0536.
          name: "Razer BlackShark V2 Pro (2020), Nari, Barracuda X (2021)",
          kind: "headset",
          vendorId: 5426,
          productIds: [1320, 1308, 1334],
          channel: { usagePage: 65280, usage: 1 },
          steps: [avneraStep([255, 10, 0, 253, 4, 18, 241, 2, 5], (f) => {
            if (f.length < 14 || f[0] !== 255 || f[1] !== 15 || f[3] !== 254) return null;
            const mv = f[12] << 8 | f[13];
            if (mv === 0) return OFFLINE;
            if (f[11] === 6) return { capacity: 100, charging: false, voltageMv: mv };
            return { capacity: fromVoltage(mv, LI_ION), charging: f[11] === 9, voltageMv: mv };
          }, { wait: 100 })]
        },
        {
          // Razer Nari Essential dongle 1532:051e (issue #412; headset 051f). Synapse's device bundles register
          // 051A, 051C and 051E as the same AudioAvneraDevice (A1mAssist/OpenSynapse, RazerAvnera65Protocol.cs,
          // from Synapse 4's module): the Nari's request, reply FF 0F 05 FE 12 04 1F 08 05. Synapse shows byte 14
          // (in steps 100/80/50/30/10; TaskbarVitals and ferloom razer_nari.rs read it too), not the millivolts,
          // so that is the level here; millivolts are the fallback. Owner's scan has the Nari's collections.
          // Not confirmed on hardware.
          name: "Razer Nari Essential",
          kind: "headset",
          vendorId: 5426,
          productIds: [1310],
          channel: { usagePage: 65280, usage: 1 },
          steps: [avneraStep([255, 10, 0, 253, 4, 18, 241, 2, 5], (f) => {
            if (f.length < 15 || f[0] !== 255 || f[1] !== 15 || f[3] !== 254) return null;
            const mv = f[12] << 8 | f[13];
            if (mv === 0) return OFFLINE;
            if (f[11] === 6) return { capacity: 100, charging: false, voltageMv: mv };
            const capacity = f[14] >= 1 && f[14] <= 100 ? f[14] : fromVoltage(mv, LI_ION);
            return { capacity, charging: f[11] === 9, voltageMv: mv };
          }, { wait: 100 })]
        },
        {
          // Razer BlackShark V3 X HyperSpeed, dongle and cable (HaloBattery blackshark_v3x.py, #280 on
          // hardware; everyoneexe/blackshark-linux PROTOCOL.md): feature report 7 on 0xFF82 only, XOR of
          // bytes 3-60 in byte 62. Command 0x80 is the level, 0x84 charging; byte 1 = 0x01 means busy.
          name: "Razer BlackShark V3 X HyperSpeed",
          kind: "headset",
          vendorId: 5426,
          productIds: [1405, 1404],
          channel: { usagePage: 65410, usage: 1 },
          steps: [blackSharkV3x(128, (v) => v >= 1 && v <= 100 ? { capacity: v } : OFFLINE), blackSharkV3x(132, (v) => ({ charging: v === 1 }))]
        },
        {
          // ASUS ROG Strix Go 2.4 (HaloBattery asus.py, frames from its #190 reporter): the Avnera exchange,
          // millivolts at 11-12, byte 9 0x0A charging, in Armoury Crate's steps.
          name: "ASUS ROG Strix Go 2.4",
          kind: "headset",
          vendorId: 2821,
          productIds: [6358],
          steps: [avneraStep([255, 8, 0, 253, 4, 18, 241, 3, 82, 1], strixGo, { wait: 35, tries: 3 })]
        },
        {
          // ASUS ROG Delta II (issue #325), Delta II KJP, Pelta and Cetra SpeedNova, as G-Helper reads them
          // (seerge/g-helper, AsusHeadset.ReadBattery, Models/DeltaII.cs, Pelta.cs, CetraSpeedNova.cs):
          // report CC on the FF00 collection (64 bytes). CC 12 07 answers CC 12 07 .. .. <sleep timer>
          // <percent>; CC 12 08 answers <charging 0/1> in byte 5. An answer FF AA (in bytes 1-2 or 5-6) means
          // the headset is off; the receiver also sends events of its own, which are skipped. Measured the same
          // on a Delta II by two projects (erictsai168168/delta2-battery, measureer/ROGDeltaTray, both MIT).
          // Pelta and Cetra SpeedNova only from G-Helper.
          name: "ASUS ROG Delta II, Pelta, Cetra SpeedNova",
          kind: "headset",
          vendorId: 2821,
          productIds: [6906, 7489, 7044, 6867],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{
            request: pad([204, 18, 7], 64),
            parse: (f) => f.length < 9 || f[0] !== 204 ? null : f[1] === 255 && f[2] === 170 || f[1] === 18 && f[2] === 7 && f[5] === 255 && f[6] === 170 ? OFFLINE : f[1] !== 18 || f[2] !== 7 || f[6] > 100 ? null : { capacity: f[6] }
          }, {
            request: pad([204, 18, 8], 64),
            parse: (f) => f.length < 6 || f[0] !== 204 || f[1] !== 18 || f[2] !== 8 ? null : { charging: f[5] === 1 }
          }]
        },
        {
          // ASUS ROG CETRA OPEN WIRELESS 0b05:1cac (issue #479), as ASUS's own Gear Link web driver reads it
          // (gearlink.asus.com/view/7340, page 1.00.23, read 2026-12-12): report CC on the FF00 collection,
          // <get 12> <key> 00 00, answered with the same four bytes and the values from byte 5. Key 0x12 is the
          // battery: left, right, case (above 100 = not there); key 0x11 the charging state: 1 left, 2 right, 3
          // both. FF AA is the firmware's error. The same framing Gear Link uses for the Delta II above (key 7).
          // The card shows the lower earbud. Not confirmed on hardware.
          name: "ASUS ROG Cetra Open Wireless",
          kind: "headset",
          vendorId: 2821,
          productIds: [7340],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{
            request: pad([204, 18, 18, 0, 0], 64),
            parse: cetraOpenLevel
          }, {
            request: pad([204, 18, 17, 0, 0], 64),
            parse: (f) => f.length < 6 || f[0] !== 204 || f[1] !== 18 || f[2] !== 17 ? null : { charging: (f[5] & 3) !== 0 }
          }]
        },
        {
          name: "ASUS ROG Strix Go 2.4 (cable)",
          kind: "headset",
          wired: true,
          vendorId: 2821,
          productIds: [6359],
          steps: [avneraStep([255, 8, 0, 253, 4, 18, 241, 3, 82, 1], (f) => {
            const reading = strixGo(f);
            return reading && !reading.offline ? __spreadProps(__spreadValues({}, reading), { charging: true }) : reading;
          }, { wait: 35, tries: 3 })]
        },
        {
          // ASUS TUF Gaming H3 Wireless (HaloBattery asus.py, its maintainer's headset: 3904 mV = 75 % in
          // Armoury Crate): FF 12 05 FE ... byte 9 0x05 charging / 0x03 battery / 0x0A no information yet.
          name: "ASUS TUF Gaming H3 Wireless",
          kind: "headset",
          vendorId: 2821,
          productIds: [6499],
          steps: [avneraStep([255, 7, 0, 253, 4, 12, 241, 2, 1], (f) => {
            if (f.length < 13 || f[0] !== 255 || f[1] !== 18 || f[3] !== 254 || f[9] === 10) return null;
            const mv = f[11] | f[12] << 8;
            if (mv < MV_MIN || mv > MV_MAX) return mv === 0 ? OFFLINE : null;
            return { capacity: Math.min(100, Math.ceil(fromVoltage(mv, LI_ION) / 25) * 25), charging: f[9] === 5, voltageMv: mv };
          }, { wait: 50, tries: 4 })]
        },
        {
          // HyperX Cloud Core Wireless (HyperHeadset issue #59, the owner's Windows logs; HaloBattery
          // hyperx_cloud_core.py): only millivolts, so the level is the Cloud Flight's curve. The answer
          // lives about 30 ms, so it is read often.
          name: "HyperX Cloud Core Wireless",
          kind: "headset",
          vendorId: KINGSTON,
          productIds: [5951, 5952],
          channel: { usagePage: 65280, usage: 1 },
          steps: [hyperxCoreStep()]
        },
        {
          // HyperX Cloud Stinger Core Wireless (issue #526): the Cloud Core's request and answer, as
          // HyperBatteryMonitor reads it on the PC dongle 0951:170b, the PlayStation dongle 03f0:0a93 (its
          // PR #6, checked by an owner) and the DTS one 03f0:0a8e (PR #16). The newer dongles can hand back
          // an old answer first, so it is asked a few times. Not confirmed on hardware here.
          name: "HyperX Cloud Stinger Core Wireless",
          kind: "headset",
          vendorId: KINGSTON,
          productIds: [5899],
          channel: { usagePage: 65280, usage: 1 },
          steps: [hyperxCoreStep()]
        },
        {
          name: "HyperX Cloud Stinger Core Wireless (HP)",
          family: "HyperX Cloud Stinger Core Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [2707, 2702],
          channel: { usagePage: 65280, usage: 1 },
          steps: [hyperxCoreStep()]
        },
        {
          // HyperX Cloud Alpha 2 Wireless (HeadsetControl hyperx_cloud_alpha_2_wireless.hpp, PR #590 on
          // Windows 11; HaloBattery): 52 01 asks if the headset is on (53 01 <on>), 50 02 for the battery
          // (51 02 <level> <charging>).
          name: "HyperX Cloud Alpha 2 Wireless",
          kind: "headset",
          vendorId: HP,
          productIds: [2238],
          channel: { usagePage: 65299, usage: 65280 },
          steps: hyperxAlpha2Steps()
        },
        {
          // SteelSeries Arctis Nova Pro Omni (HeadsetControl PR #584, Windows) and Nova Elite (HaloBattery
          // #138: 31 % = GG): 01 B0 as report 1; level at 6, status at 15 (01 off, 02 charging, 08 on).
          // The Elite reports 0 % when the headset is off.
          name: "SteelSeries Arctis Nova Pro Omni, Nova Elite",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [8848, 8772],
          channel: { usagePage: 65472, usage: 1, interface: 3 },
          steps: [{
            request: pad([1, 176], 64),
            parse: (f) => f.length < 16 || f[0] !== 1 || f[1] !== 176 ? null : f[6] > 100 ? null : f[15] === 1 || f[6] === 0 ? OFFLINE : { capacity: f[6], charging: f[15] === 2 }
          }]
        },
        {
          // SteelSeries Arctis GameBuds (HeadsetControl steelseries_arctis_gamebuds.hpp; Arctis-Sound-Manager,
          // confirmed by a USB capture): 00 B0 -> B0 .. .. <left state> <right state> <left %> <right %>,
          // state 2 docked, 3 out of the case. The card shows the lower bud out of the case (HeadsetControl
          // counts only those); both docked reads as off.
          name: "SteelSeries Arctis GameBuds",
          kind: "headset",
          vendorId: STEELSERIES,
          productIds: [8970],
          channel: NOVA_CHANNEL,
          steps: [{
            request: STATUS_REQUEST,
            parse(f) {
              if (f.length < 7 || f[0] !== 176) return null;
              const buds = [[f[3], f[5]], [f[4], f[6]]].filter(([state, level]) => state === 3 && level >= 1 && level <= 100);
              return buds.length ? { capacity: Math.min(...buds.map(([, level]) => level)), charging: false } : OFFLINE;
            }
          }]
        },
        {
          // Logitech G325 LIGHTSPEED (HeadsetControl #581, the owner's capture against G HUB; HaloBattery
          // #232): 50 23 0B 00 03 1A 00 03 00 07 0A, then 50 23 0B 00 03 10 00 06 00 07 0A <raw> <G HUB %> <state>.
          name: "Logitech G325",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2849],
          channel: LOGITECH_CENTURION,
          steps: [{
            request: pad([80, 35, 11, 0, 3, 26, 0, 3, 0, 7, 10], 64),
            parse: (f) => f.length < 14 || f[0] !== 80 || f[1] !== 35 || f[2] !== 11 || f[5] !== 16 || f[9] !== 7 ? null : f[12] >= 1 && f[12] <= 100 ? { capacity: f[12], charging: f[13] === 2 } : null
          }]
        },
        {
          // Logitech G522 LIGHTSPEED 046d:0b18 (issue #436), HeadsetControl's G522 and Centurion code (PR #501,
          // tested on a G522 against G HUB captures; G HUB's own device files come from its update service and
          // couldn't be read): 50 23 <length> 00 <payload>, the headset reached through the receiver's bridge
          // at index 3 (as in the owner's scans). First the headset is asked where its battery feature 0x0104
          // is (Root.getFeature, the answer's byte 11), then for the battery: <level> <next> <state>, state 1
          // or 2 charging. Software id 0x0a, so G HUB's own answers (0x0b, 0x0f) are skipped. Not confirmed on
          // hardware.
          name: "Logitech G522",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2840],
          channel: LOGITECH_CENTURION,
          steps: [{
            request: pad([80, 35, 10, 0, 3, 26, 0, 5, 0, 0, 10, 1, 4], 64),
            parse: (f) => f.length < 12 || f[0] !== 80 || f[1] !== 35 || f[4] !== 3 || f[5] !== 16 || f[9] !== 0 || f[10] !== 10 || f[11] === 0 ? null : { _battery: f[11] }
          }, {
            request: (reading) => reading._battery ? pad([80, 35, 8, 0, 3, 26, 0, 3, 0, reading._battery, 10], 64) : null,
            parse: (f, productId, reading) => f.length < 14 || f[0] !== 80 || f[1] !== 35 || f[4] !== 3 || f[5] !== 16 || f[9] !== reading._battery || f[10] !== 10 || f[11] < 1 || f[11] > 100 ? null : { capacity: f[11], charging: f[13] === 1 || f[13] === 2 }
          }]
        },
        {
          // Logitech G PRO X 2 LIGHTSPEED (issue #256). HeadsetControl (PRs #512, #538, #593) first asks the headset
          // through the receiver's bridge (index 3) where its battery feature 0x0104 is, then reads the battery
          // at that index, as for the G522 but with the one-byte 51 framing; the fixed index 4 it used before
          // (buildLegacyBatteryRequest) is the fallback. 51 05 .. 00 is the bridge's "headset off" event, 51 03
          // an acknowledgement.
          name: "Logitech G PRO X 2",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2807],
          channel: LOGITECH_CENTURION,
          steps: [{
            request: pad([81, 10, 0, 3, 26, 0, 5, 0, 0, 10, 1, 4], 64),
            parse: (f) => f.length < 11 || f[0] !== 81 ? null : f[1] === 5 && f[4] === 0 && f[6] === 0 ? OFFLINE : f[3] !== 3 || f[4] !== 16 || f[8] !== 0 || f[9] !== 10 || !f[10] ? null : { _battery: f[10] }
          }, {
            request: (reading) => reading._battery ? pad([81, 8, 0, 3, 26, 0, 3, 0, reading._battery, 10], 64) : null,
            parse: (f, productId, reading) => f.length < 13 || f[0] !== 81 ? null : f[1] === 5 && f[4] === 0 && f[6] === 0 ? OFFLINE : f[3] !== 3 || f[4] !== 16 || f[8] !== reading._battery || f[9] !== 10 || f[10] < 1 || f[10] > 100 ? null : { capacity: f[10], charging: f[12] === 1 || f[12] === 2 }
          }],
          fallbackSteps: [{
            request: pad([81, 8, 0, 3, 26, 0, 3, 0, 4, 10], 64),
            parse(f) {
              if (f.length < 13 || f[0] !== 81) return null;
              if (f[1] === 5 && f[6] === 0) return OFFLINE;
              if (f[1] !== 11 || f[8] !== 4) return null;
              return f[10] >= 1 && f[10] <= 100 ? { capacity: f[10], charging: f[12] === 2 } : null;
            }
          }]
        },
        {
          // Dark Project ONIONITE 87 on its 2.4G receiver 342d:e411 (issues #484, #486): Dark Project's own WEB LAB
          // (software.darkproject.eu, read 2026-12-13; dongle "GskyWirelessModuleSeries", collection ff60:0061)
          // asks 05 01 01 0a 07 8b as report 0 and stores the answer's "batteryvalue" (byte 8 after the report),
          // though it doesn't show it. The Red Square Alumix TKL above answers the same request with its real
          // level. Report 7 framing (Red Square's) is the fallback. No charging flag. Not confirmed on hardware.
          name: "Dark Project ONIONITE 87 (2.4G)",
          kind: "keyboard",
          vendorId: 13357,
          productIds: [58385],
          product: /ONIONITE/i,
          channel: { usagePage: 65376, usage: 97 },
          steps: [{ request: pad([0, 5, 1, 1, 10, 7, 139], 33), timeoutMs: 2500, parse: gskyBattery }],
          fallbackSteps: [{ request: pad([7, 5, 1, 1, 10, 7, 139], 33), timeoutMs: 2500, parse: gskyBattery }],
          fallbackOnRefusal: true
        },
        {
          // Maono PD100W wireless mic on its receiver "Maono Wireless Mic RX" 352f:0414 (issue #408), as Maono Link
          // 4.8.3 asks it (MaonoDevicesInfo pid_0414 PD100XW.dll; read 2026-12-10): a 64-byte C4 frame on the
          // receiver's interface 3, C4 <length 9> 00 00 04 <id lo hi> <0x10000 - sum, lo hi>; the answer lists
          // 4-byte <id> <value> entries, id 0x0042 the mic's level. C4 is the report id as well as the header;
          // the 65-byte 00 C4 framing is the fallback when Windows refuses that. Not confirmed on hardware.
          name: "Maono PD100W",
          kind: "headset",
          vendorId: 13615,
          productIds: [1044],
          channel: { interface: 3, path: /mi_03&col0[2-9]/i },
          steps: [{ request: pad([196, 9, 0, 0, 4, 66, 0, 237, 254], 64), timeoutMs: 1500, parse: maonoBattery }],
          fallbackSteps: [{ request: pad([0, 196, 9, 0, 0, 4, 66, 0, 237, 254], 65), timeoutMs: 1500, parse: maonoBattery }],
          fallbackOnRefusal: true
        },
        {
          // "USB Receiver" 1919:1919 (issue #277): its scan held feature report 5 05 01 02 .., the answer to
          // command 01 in the report-5 family of the Redragon M690 PRO (OpenMouse-Project/mouse-protocol USBPcap
          // captures, 258a:002e/002f): 05 80 is the link check (05 80 01 linked, 00 off), 05 90 the status.
          // Exactly 8 bytes, as that firmware answers no other length. Not confirmed on hardware.
          name: "Mouse on 1919:1919 receiver",
          kind: "mouse",
          vendorId: 6425,
          productIds: [6425],
          channel: { usagePage: 65280, usage: 1 },
          steps: [
            {
              via: "feature",
              request: pad([5, 128], 8),
              reportId: 5,
              length: 8,
              wait: 30,
              tries: 3,
              parse: (f) => f[0] !== 5 || f[1] !== 128 ? null : f[2] === 1 ? {} : OFFLINE
            },
            { via: "feature", request: pad([5, 144], 8), reportId: 5, length: 8, wait: 30, tries: 3, parse: redragonPower }
          ]
        },
        {
          // Yealink BT51 Bluetooth dongle 6993:b204 (issue #459), as Yealink USB Connect 4.42.11.0 asks it
          // (libyealinkusbsdk.dll GetBatery; read 2026-12-13). RC8 framing, 64-byte reports: C8 <channel << 3 |
          // scrambled << 2 | last << 1 | first> <length lo, packet index in the top 6 bits> <data>. The request
          // is message 0x0231 on channel 2 (16-byte header, p4 = 2); the dongle acks it there and the headset's
          // level comes as notification 0x000A on channel 7: 02 <dev id 4 bytes> <percent> <charge state, 1 =
          // charging> ... Not confirmed on hardware.
          name: "Yealink BT51 (headset)",
          kind: "headset",
          vendorId: 27027,
          productIds: [45572],
          channel: { usagePage: 65280 },
          steps: [{
            request: pad([200, 19, 16, 0, 49, 2, 1, 0, 0, 0, 0, 0, 2], 64),
            timeoutMs: 2e3,
            parse: (f) => f.length < 15 || f[0] !== 200 || f[1] >> 3 !== 7 || !(f[1] & 1) || f[1] & 4 || ((f[2] | f[3] << 8) & 1023) < 16 || f[4] !== 10 || f[5] !== 0 || f[8] !== 2 || f[13] < 1 || f[13] > 100 ? null : { capacity: f[13], charging: f[14] === 1 }
          }]
        },
        {
          // Genesis Zircon 660 Pro on its 2.4G dongle 331a:502e (issue #485), as Genesis' own Zircon 660 Pro software
          // asks it: output report 5, 33 bytes, 05 24 FA 48, on the collection with no usage on page 01 (the app's
          // ini names 502e and the cable 5031, where it just shows 100 %). Not confirmed on hardware yet.
          name: "Genesis Zircon 660 Pro",
          kind: "mouse",
          vendorId: 13082,
          productIds: [20526],
          channel: [{ usagePage: 1, usage: null }, { usagePage: 1, usage: 0 }],
          steps: [{ request: [5, 36, 250, 72, ...new Array(29).fill(0)], parse: genesisZircon }]
        },
        {
          // SMX Bonobo V2 RGB (issue #530): its web driver's device list gives 248a:8373 for the 2.4G receiver and
          // 248a:fb01 for the mouse on its cable (the app shows it charging there). Output report 5, 33 bytes,
          // 05 24 FA 48 (24 = 66 XOR the sum), on the usage page 1 collection with no usage, like the Genesis
          // Zircon 660 Pro. Not confirmed on hardware yet.
          name: "SMX Bonobo V2 RGB",
          kind: "mouse",
          vendorId: 9354,
          productIds: [33651],
          channel: [{ usagePage: 1, usage: null }, { usagePage: 1, usage: 0 }],
          steps: [{ request: [5, 36, 250, 72, ...new Array(29).fill(0)], parse: smxBonobo }]
        },
        {
          name: "SMX Bonobo V2 RGB (cable)",
          kind: "mouse",
          wired: true,
          vendorId: 9354,
          productIds: [64257],
          channel: [{ usagePage: 1, usage: null }, { usagePage: 1, usage: 0 }],
          steps: [{ request: [5, 36, 250, 72, ...new Array(29).fill(0)], parse: (f) => {
            const r = smxBonobo(f);
            return r && __spreadProps(__spreadValues({}, r), { charging: true });
          } }]
        },
        {
          // MelGeek's MG-Dongle 0416:e324 (issue #441), as MelGeek Hive (hive.melgeek.com, its Rust WASM core read
          // with wabt on 2026-12-14) asks it on its "256" protocol: 10 60, zero-padded; the answer repeats 10 60,
          // byte 2 its length (over 19: the long form), byte 9 the link (8 USB, 9 2.4G), byte 10 the level (Hive
          // takes it only up to 100), long form bytes 15-16 the current (above 0: charging). The dongle also
          // pushes F0 B0 frames with the same layout. Hive sends with report F0 when the dongle has it, else its
          // largest report; the owner's scan doesn't show which, so the ids are tried in turn. Not confirmed.
          name: "MelGeek keyboard (MG-Dongle)",
          kind: "keyboard",
          vendorId: 1046,
          productIds: [58148],
          channel: [{ usagePage: 65281 }, { usagePage: 65280 }],
          steps: [{ request: [0, 16, 96], reportIds: [240, 0, 1, 2, 3, 4, 5, 6, 7, 8], timeoutMs: 1700, parse: melgeekBattery }]
        },
        {
          // Jabra Link 390 (HeadsetControl PR #632, 2e51 on Windows) and Link 380 (PR #596, 24c7).
          name: "Jabra Link 390",
          kind: "headset",
          vendorId: 2830,
          productIds: [11856, 11857, 11862, 11863],
          channel: { usagePage: 65280, usage: 5 },
          steps: [jabraStep(4)]
        },
        {
          name: "Jabra Link 380",
          kind: "headset",
          vendorId: 2830,
          productIds: [9415, 9416, 9417, 9418, 9449],
          channel: { usagePage: 65280, usage: 1 },
          steps: [jabraStep(4)]
        },
        {
          // On their own USB: Evolve3 75 (HeadsetControl PR #632, 2548 on Windows), Evolve2 65 Flex (2519).
          name: "Jabra Evolve3 75",
          kind: "headset",
          vendorId: 2830,
          productIds: [9542, 9543, 9544],
          channel: { usagePage: 65280, usage: 5 },
          steps: [jabraStep(8)]
        },
        {
          name: "Jabra Evolve2 65 Flex",
          kind: "headset",
          vendorId: 2830,
          productIds: [9495, 9496, 9497],
          channel: { usagePage: 65280, usage: 1 },
          steps: [jabraStep(8)]
        },
        {
          // Lenovo Wireless VoIP Headset (HeadsetControl lenovo_wireless_voip.hpp, PR #497): feature report
          // 24 01, answered as input 27 01 <error> .. .. .. .. <level>.
          name: "Lenovo Wireless VoIP Headset",
          kind: "headset",
          vendorId: 6127,
          productIds: [41085],
          channel: { usagePage: 65287, usage: 546 },
          steps: [{
            via: "feature-input",
            request: pad([36, 1], 61),
            parse: (f) => f.length < 8 || f[0] !== 39 || f[1] !== 1 ? null : f[2] !== 0 ? OFFLINE : f[7] >= 1 && f[7] <= 100 ? { capacity: f[7] } : null
          }]
        },
        {
          // Logitech G321 LIGHTSPEED receiver (G321 Studio LightspeedConnection.cs, MIT; Wireless Device
          // Battery Monitor logitech_g321.rs, PR #107 tried on hardware): feature 24 2B 00 (67 bytes) on
          // FF00:0212, answered as input 27 2B 00 0B <address x6> <version x4> <level>. No charging flag;
          // no answer = headset off. Nothing goes to its FF0B collection.
          name: "Logitech G321",
          kind: "headset",
          vendorId: LOGITECH,
          productIds: [2873],
          channel: { usagePage: 65280, usage: 530, interface: 3 },
          steps: [{
            via: "feature-input",
            request: pad([36, 43, 0], 67),
            timeoutMs: 800,
            parse: (f) => f.length < 15 || f[0] !== 39 || f[1] !== 43 || f[2] !== 0 || f[3] !== 11 ? null : f[14] >= 1 && f[14] <= 100 ? { capacity: f[14] } : null
          }]
        },
        {
          // Plantronics / Poly BT600 dongle with a Voyager headset (HeadsetControl plantronics_bt600.hpp,
          // PR #536 checked live; HaloBattery #328 = Poly's app). Each read replays the attach first (it
          // changes nothing), then asks for the battery: level out of <count - 1> steps.
          name: "Poly BT600 (Voyager headsets)",
          kind: "headset",
          vendorId: 1151,
          productIds: [750, 759],
          channel: { usagePage: 65442, usage: 3 },
          steps: [
            { noReply: true, wait: 100, request: [6, 1], parse: () => null },
            { noReply: true, wait: 150, request: pad([7, 1, 1, 16, 7, 0, 0, 0, 1, 1, 2], 64), parse: () => null },
            { noReply: true, wait: 150, request: pad([7, 1, 1, 16, 7, 32, 0, 0, 1, 1, 2], 64), parse: () => null },
            {
              request: pad([7, 1, 1, 16, 6, 32, 0, 0, 2, 10, 26], 64),
              parse(f) {
                if (f.length < 14 || f[0] !== 7 || f[1] !== 1 || f[2] !== 1 || f[3] !== 16) return null;
                if (f[8] !== 3 || f[9] !== 10 || f[10] !== 26 || f[12] < 2) return null;
                return { capacity: clampPercent(Math.round(f[11] / (f[12] - 1) * 100)), charging: f[13] !== 0 };
              }
            }
          ]
        },
        {
          // JBL Quantum 810 and 910 (Visner-org/jbl-quantum-battery, tested): two read-only feature reports,
          // 0x68 = headset on, 0x49 = level in 5 % steps (kept from before when off, so 0x68 comes first).
          name: "JBL Quantum 810, 910",
          kind: "headset",
          vendorId: 3787,
          productIds: [8297, 8328],
          channel: { usagePage: 65299 },
          steps: [
            { via: "feature", reportId: 104, length: 2, wait: 0, tries: 1, parse: (f) => f[0] !== 104 ? null : f[1] === 1 ? {} : OFFLINE },
            { via: "feature", reportId: 73, length: 2, wait: 0, tries: 1, parse: (f) => f[0] !== 73 || f[1] < 1 || f[1] > 100 ? null : { capacity: f[1] } }
          ]
        },
        {
          // JBL Quantum 350 Wireless receiver (issue #280): the same two feature reports, on the generic-desktop
          // collection with no usage (krisgfx9/Wireless-Device-Battery-Monitor's JBL driver; HaloBattery
          // jbl_quantum350.py). The Quantum 360X (20a5, issue #281) shows the same collection and is tried
          // the same way; not yet confirmed. No charging byte.
          name: "JBL Quantum 350, 360X Wireless",
          kind: "headset",
          vendorId: 3787,
          productIds: [8299, 8357],
          channel: { usagePage: 1, usage: null },
          steps: [
            { via: "feature", reportId: 104, length: 2, wait: 0, tries: 1, parse: (f) => f[0] !== 104 ? null : f[1] === 1 ? {} : OFFLINE },
            { via: "feature", reportId: 73, length: 2, wait: 0, tries: 1, parse: (f) => f[0] !== 73 || f[1] < 1 || f[1] > 100 ? null : { capacity: f[1] } }
          ]
        },
        {
          // SteelSeries Apex Pro TKL Wireless (2024: 1644, 2023: 1630) and Apex Pro Mini Wireless (1624) dongles
          // (GUHPY/SteelSeries-OpenGG ApexProtocol.cs, aw2p/APEX protocol.py; replies seen on hardware): BC asks if
          // the keyboard is linked (BC 01), D2 for the battery, in the Aerox's 5 % steps (OpenGG notes the scale is
          // unchecked). GG's own device specifications (SteelSeriesEngine build 70d240b7, decrypted in
          // zfzfh/steelseriesgg-linux docs/development/gg-keyboard-apis.md) give 1630 (apex_pro_tkl_wireless_dongle)
          // and 1632 (apex_pro_tkl_wireless_keyboard), the 2023 TKL, the same base as 1644/1646
          // (base_apex_2022_wireless): read_battery_status 0x92, +0x40 through a dongle, read_connection_status
          // 0xBC not tunneled. OpenRGB handles all four alike on interface 3 FFC0 (issue #523).
          name: "SteelSeries Apex Pro Wireless",
          family: "SteelSeries Apex Pro Wireless",
          kind: "keyboard",
          vendorId: STEELSERIES,
          productIds: [5700, 5668, 5680],
          channel: { usagePage: 65472, usage: 1, interface: 3 },
          steps: [
            { request: pad([0, 188], 65), parse: (f) => f.length < 2 || f[0] !== 188 ? null : f[1] === 1 ? {} : OFFLINE },
            { request: pad([0, 210], 65), parse: (f) => f.length < 2 || f[0] !== 210 ? null : aeroxBattery(f) }
          ]
        },
        {
          name: "SteelSeries Apex Pro TKL Wireless (cable)",
          family: "SteelSeries Apex Pro Wireless",
          kind: "keyboard",
          wired: true,
          vendorId: STEELSERIES,
          productIds: [5702, 5682],
          channel: { usagePage: 65472, usage: 1, interface: 3 },
          steps: [{ request: pad([0, 146], 65), parse: (f) => f.length < 2 || f[0] !== 146 ? null : aeroxBattery(f) }]
        },
        // Mice
        {
          name: "EVGA X20",
          kind: "mouse",
          vendorId: 14402,
          productIds: [9218],
          channel: [{ usagePage: 65535, usage: null }, { usagePage: 65535 }],
          // the scan: ffff:---- and ffff:0001
          steps: [evgaX20Battery(2)]
        },
        {
          name: "EVGA X20 (cable)",
          kind: "mouse",
          vendorId: 14402,
          productIds: [9248],
          wired: true,
          channel: [{ usagePage: 65535, usage: null }, { usagePage: 65535 }],
          steps: [evgaX20Battery(0)]
        },
        {
          // ATK "Hechi" mice (ATK's web hub, class Fr; vendor driver decoded, not hardware-confirmed): output
          // report 0B. 0B 14 asks if the mouse is awake (byte 4 = 0: asleep or off), 0B 13 for its info: byte 17
          // charging, 18 the level. ATK A9 PRO MAX 1147, its 1K dongle 1148 and 8K dongle 1196.
          name: "ATK A9 PRO MAX (Hechi)",
          kind: "mouse",
          vendorId: 14139,
          productIds: [4423, 4424, 4502],
          channel: { usagePage: 65440, usage: 2 },
          steps: [
            { request: pad([11, 20], 64), parse: (f) => f.length < 5 || f[0] !== 11 || f[1] !== 20 ? null : f[4] === 0 ? OFFLINE : {} },
            { request: pad([11, 19], 64), parse: (f) => f.length < 19 || f[0] !== 11 || f[1] !== 19 || f[18] < 1 ? null : { capacity: Math.min(f[18], 100), charging: f[17] === 1 } }
          ]
        },
        {
          // DAREU's TG receivers with report id 0: "USB 2.4G Receiver" 260D:0042 (issue #434; EK75, EK75 PRO, A80,
          // COOL 98) and 0037 (Z82 PRO, EK87 PRO, EK81 MAX, EK106 PRO, DK108 PRO, Z68, A98, EK98 PRO, FK98, DK87 PRO,
          // EK21, FLEX 75), as DAREU's own software reads the keyboard behind them: the ALL IN ONE app 1.5.8.26
          // (TgUsbHidDevice.GetBatteryStatus, read 2026-12-14) and the web driver (dr.dareu.com tgdevice.js). Feature
          // report 0, 65 bytes, on the 0x000C/0x0001 collection: <target> 04 07 80, the target 0x10 for the first
          // slot. The app sends 04 as the length, the web driver 03; both read the same 4-byte answer. Not
          // confirmed on hardware.
          name: "DAREU 2.4G receiver (TG)",
          kind: "keyboard",
          vendorId: 9741,
          productIds: [66, 55],
          channel: { usagePage: 12, usage: 1 },
          steps: [{ via: "feature", request: pad([0, 16, 4, 7, 128], 65), reportId: 0, length: 65, wait: 50, tries: 6, parse: dareuTgBattery }]
        },
        {
          // DAREU's TG mouse receiver 260D:1131 (A980 PRO, A980 PRO MAX, A950 AIR on TG firmware), read the same way
          // with report id 0x0A (ALL IN ONE get_ReportId and the web driver's FwType 1). Not confirmed on hardware.
          name: "DAREU 2.4G mouse receiver (TG)",
          kind: "mouse",
          vendorId: 9741,
          productIds: [4401],
          channel: { usagePage: 12, usage: 1 },
          steps: [{ via: "feature", request: pad([10, 16, 4, 7, 128], 65), reportId: 10, length: 65, wait: 50, tries: 6, parse: dareuTgBattery }]
        },
        {
          // Akko's "2.4G Wireless Keyboard" receiver 25A7:2420 (issue #456), as Akko's own web driver reads it
          // (web.akkogear.com, read 2026-12-10: filter {type "DeviceYZW", 9639/9248, usage page 1, usage 6}, class
          // ZF, feature report 0, 64 bytes). It sends FD and reads back AA 55 (a keyboard is on 2.4G), then every
          // 2 s sends FB and reads back <1 = can read> <level> <0 = online> <can write>. It has no charging flag,
          // and while the keyboard is away it keeps the last level. Not confirmed on hardware.
          name: "Akko 2.4G receiver",
          kind: "keyboard",
          vendorId: 9639,
          productIds: [9248],
          channel: { usagePage: 1, usage: 6 },
          steps: [
            { via: "feature", request: pad([0, 253], 65), reportId: 0, length: 65, wait: 20, tries: 4, parse: akkoMode },
            { via: "feature", request: pad([0, 251], 65), reportId: 0, length: 65, wait: 20, tries: 4, parse: akkoBattery }
          ]
        },
        {
          // ATK YOGO 75 PRO keyboard on its 2.4G dongle 373B:11FF (issue #444), as ATK's own ATK HUB reads it (v3.2.35,
          // read 2026-12-09: device table "0x11ff":"yogo_75pro", EVISION_V2 keyboard controller). On 0xFF60/0x61 it
          // writes 32-byte frames AA <cmd> <offset lo> <offset hi> <length> <request code lo> <hi> 00..: first
          // AA 10 (start), then AA 30 (power_info). A reply echoes the request code at bytes 5-6, byte 2 = FF is an
          // error, and its data starts at byte 8: the level (capped at 100), then 2 = charging. ATK HUB tries a
          // 64-byte frame when 32 gets no answer. Not confirmed on hardware.
          name: "ATK YOGO 75 PRO (dongle)",
          kind: "keyboard",
          vendorId: 14139,
          productIds: [4607],
          channel: { usagePage: 65376, usage: 97 },
          steps: [
            { request: pad([0, 170, 16, 0, 0, 0, 1, 0], 33), parse: atkEvisionStart },
            { request: pad([0, 170, 48, 0, 0, 0, 2, 0], 33), parse: atkEvisionPower }
          ],
          fallbackSteps: [
            { request: pad([0, 170, 16, 0, 0, 0, 1, 0], 65), parse: atkEvisionStart },
            { request: pad([0, 170, 48, 0, 0, 0, 2, 0], 65), parse: atkEvisionPower }
          ]
        },
        {
          // KRUX Drox keyboard on its 2.4G dongle 3299:2736 (issue #332). Krux's web driver (krux.tech/drox-soft, read
          // 2026-12-10) talks to this id in PMO's AA frames on 0xFF60/0x61: AA <cmd> <offset lo hi> <length>,
          // answered with the same header and 55 (done) or 0F (failed) at byte 7. Its command list names
          // 0x30 = battery status; PMO's own hub (pmohub.cn, the same code) reads it as start AA 10, AA 30 with
          // length 0x18, level at byte 8, then stop AA 11. Without the start the keyboard answers 0F. Not
          // confirmed on hardware.
          name: "KRUX Drox (dongle)",
          kind: "keyboard",
          vendorId: 12953,
          productIds: [10038],
          channel: { usagePage: 65376, usage: 97 },
          steps: PMO_STEPS
        },
        {
          // PMO's shared 2.4G receiver 36b0:3002 (Aurora 80, PMO P75, WAVE 75, PMO 80; issue #342): PMOHub 2.1.11
          // (pmohub.cn, read 2026-12-13) lists it as RECEIVER_24G and reads it with these same AA frames on
          // 0xFF60/0x61. Not confirmed on hardware.
          name: "PMO keyboard (2.4G receiver)",
          kind: "keyboard",
          vendorId: 14e3,
          productIds: [12290],
          channel: { usagePage: 65376, usage: 97 },
          steps: PMO_STEPS
        },
        {
          // A Keychron mouse behind the Keychron Link 3434:d030 (issue #72). Keychron's Launcher (launcher.keychron.com,
          // read 2026-12-13) talks to it through the Link's "bridge" collection 0x008C/0x0001 with its 1K mouse
          // protocol: feature report 0x51 06 (20 data bytes), 200 ms, then GetFeature 0x51: 06 <version 2> <vid 2>
          // <pid 2> .. <mode at 10> <level at 11> <state at 12, non-zero charging>. Keychron keyboards on the Link
          // have no battery command (Keychron's QMK firmware), so they give no reading. Not confirmed on hardware.
          name: "Keychron mouse (Keychron Link)",
          kind: "mouse",
          vendorId: 13364,
          productIds: [53296],
          channel: { usagePage: 140, usage: 1 },
          steps: [{
            via: "feature",
            request: pad([81, 6], 21),
            reportId: 81,
            length: 21,
            wait: 200,
            tries: 4,
            parse: (f) => f.length < 13 || f[0] !== 81 || f[1] !== 6 || f[11] < 1 || f[11] > 100 ? null : { capacity: f[11], charging: (f[12] & 3) !== 0 }
          }]
        },
        {
          // ATK "Waizowl" mice (ATK's web hub, class Qr; vendor driver decoded, not hardware-confirmed): report
          // 2, 0E 81 01 = get control data; byte 5 the level, 6 the state (1 charging, 2 asleep or not linked).
          // ATK's hub sends and reads it as FEATURE report 2 (class I$ promiseRun: sendFeatureReport, then
          // receiveFeatureReport); it checks only the command id, byte 3. ATK Duckbill ELITE 1282, 8K dongle 1283.
          name: "ATK Duckbill ELITE (Waizowl)",
          kind: "mouse",
          vendorId: 14139,
          productIds: [4738, 4739],
          channel: { usagePage: 65282, usage: 2 },
          steps: [{
            via: "feature",
            request: pad([2, 14, 129, 1], 64),
            reportId: 2,
            length: 64,
            wait: 20,
            tries: 5,
            parse: (f) => f.length < 7 || f[0] !== 2 || f[3] !== 1 ? null : f[6] === 2 ? OFFLINE : f[5] < 1 || f[5] > 100 ? null : { capacity: f[5], charging: f[6] === 1 }
          }]
        },
        {
          // MCHOSE's newer mice (M HUB newMouseFilters; vendor driver decoded, MyFinder implements it, not
          // hardware-confirmed): output report 4D 01 01 00 00 09 00 00 08 = read device info; the reply echoes
          // 00 09 at 4-5, byte 19 charge state, 20 the level (0 = not linked), FF at 8 = not ready yet.
          name: "MCHOSE A5 V3, A7 V3, K7 V2, R7 Ultra, V7 Pro, G3 V3",
          kind: "mouse",
          vendorId: 14391,
          productIds: [4116, 4118, 4120, 4124, 4125, 16422, 16423, 16424, 16425, 16426, 16432, 16433, 16434, 16435, 16436, 16437, 16439, 16440, 16442, 16443, 16445, 16446, 16449],
          channel: [{ usagePage: 65281 }, { usagePage: 65291 }],
          steps: [{
            request: pad([77, 1, 1, 0, 0, 9, 0, 0, 8], 64),
            parse: (f) => f.length < 21 || f[0] !== 77 || f[4] !== 0 || f[5] !== 9 || f[8] === 255 ? null : f[20] === 0 || f[20] > 100 ? null : { capacity: f[20], charging: f[19] === 1 }
            // M HUB retries a 0 before calling it off
          }]
        },
        {
          // VGN "ldMs" mice (VGN's web driver, class Wr; vendor driver decoded, not hardware-confirmed): report
          // A0, A0 02 25 = power, level at byte 3. Dragonfly F1 V2 Extreme 101b / receiver 1a18, Falcon3 Extreme
          // 102e / 1a2a, Falcon3 Extreme+ 1037 / 1a29.
          name: "VGN Dragonfly F1 V2 Extreme, Falcon3 Extreme",
          kind: "mouse",
          vendorId: 14621,
          productIds: [4123, 6680, 4142, 6698, 4151, 6697],
          channel: { usagePage: 65440, usage: 2 },
          steps: [{ request: pad([160, 2, 37], 33), parse: (f) => f.length < 4 || f[0] !== 160 || f[1] !== 2 || f[2] !== 37 || f[3] < 1 || f[3] > 100 ? null : { capacity: f[3] } }]
        },
        {
          // VGN "king" mice (VGN's web driver, class Zd; vendor driver decoded, not hardware-confirmed): report
          // 0x20 with the user-config read 08; the reply echoes 08 at byte 8, the level at 17.
          name: "VGN (king)",
          kind: "mouse",
          vendorId: 14126,
          productIds: [4268, 4269],
          channel: { usagePage: 65296, usage: 16 },
          steps: [vgnKing()]
        },
        {
          name: "VGN (king)",
          kind: "mouse",
          vendorId: 39297,
          productIds: [24578, 28674],
          channel: { usagePage: 65296, usage: 16 },
          steps: [vgnKing()]
        },
        {
          // Pulsar's Sonix "Fusion2" dongles and mice (pulsar-mouse-linux feinmann8k.py, xlite_v4_wireless.py,
          // fusion2_8k_dongle.py, x3.py; on hardware: dongle 88 %, X3 on its cable 87 % and charging): feature
          // report 0 on interface 3, register 08/81 read with a 16-bit sum at the end; level at byte 6 (7 with
          // the report id), FF = the dongle has no mouse; register 83 gives charging.
          name: "Pulsar Xlite V4, X3, Feinmann (Fusion2)",
          kind: "mouse",
          vendorId: 14096,
          productIds: [21506, 21507, 21508, 13313, 13321, 13328],
          channel: { interface: 3 },
          steps: [pulsarFusion2(129, (v) => v === 255 ? OFFLINE : v >= 1 && v <= 100 ? { capacity: v } : null), pulsarFusion2(131, (v) => ({ charging: v === 1 }))]
        },
        {
          // Zebronics' Compx receiver 3554:fc0a doesn't speak the VXE frame: it keeps the level in feature
          // report 6, 06 00 02 00 <counter> <percent> 14 80 (TaskbarVitals zebronics.cpp, a local capture).
          // That capture only ever saw 64 (100 %), and a similar feature report 6 on other Compx receivers
          // turned out to stay at 100 % (issue #6), so it is on the not-confirmed list until an owner checks it.
          name: "Zebronics receiver",
          kind: "mouse",
          vendorId: 13652,
          productIds: [64522],
          channel: { usagePage: 65282, usage: 2 },
          steps: [{ via: "feature", reportId: 6, length: 8, wait: 0, tries: 2, parse: (f) => f.length < 6 || f[0] !== 6 || f[5] < 1 || f[5] > 100 ? null : { capacity: f[5] } }]
        },
        {
          // Darmoshark N5 on its cable (HaloBattery #430, 63 %): the receiver's 41 00 81 01 as 01 00 81 01,
          // so the last byte is 0x1E to keep the frame's sum at 0xA1 (the receiver 1915:0723 is on the OGM entry).
          name: "Darmoshark N5 (cable)",
          family: "Darmoshark",
          kind: "mouse",
          wired: true,
          vendorId: 6421,
          productIds: [1852],
          channel: { usagePage: 65290, usage: 1 },
          steps: [{ request: nordicRequest(1, 30), parse: nordicBattery }]
        },
        {
          // SteelSeries Aerox 3 Wireless Gen 2 (rivalcfg branch device_aerox3_wireless_gen2; the #276 owner's
          // traces D2 00 61 00 = 97 %, 92 01 64 00): plain percent at byte 2, charging at 1, 0xFF = not known yet.
          name: "SteelSeries Aerox 3 Wireless Gen 2",
          kind: "mouse",
          vendorId: STEELSERIES,
          productIds: [6288],
          channel: { interface: 3 },
          steps: [{ request: [0, 210], parse: aerox3Gen2(210) }]
        },
        {
          name: "SteelSeries Aerox 3 Wireless Gen 2 (cable)",
          kind: "mouse",
          wired: true,
          vendorId: STEELSERIES,
          productIds: [6290],
          channel: { interface: 3 },
          steps: [{ request: [0, 146], parse: aerox3Gen2(146) }]
        },
        {
          // Rival 650 Wireless (rivalcfg rival650.py): the Rival 3 Wireless's request, on interface 0.
          name: "SteelSeries Rival 650 Wireless",
          kind: "mouse",
          vendorId: STEELSERIES,
          productIds: [5926],
          channel: { interface: 0 },
          steps: [{ request: [0, 170, 1], parse: (f) => f.length < 3 ? null : f[0] === 0 || f[0] > 100 ? OFFLINE : { capacity: f[0], charging: !!f[2] } }]
        },
        {
          // The Rival 650 on its cable (172b): the same request; a silent read isn't the mouse being off.
          name: "SteelSeries Rival 650 Wireless (cable)",
          kind: "mouse",
          wired: true,
          vendorId: STEELSERIES,
          productIds: [5931],
          channel: { interface: 0 },
          steps: [{ request: [0, 170, 1], parse: (f) => f.length < 3 || f[0] === 0 || f[0] > 100 ? null : { capacity: f[0], charging: !!f[2] } }]
        },
        {
          // Rival Pro (rivalcfg PR #294, captured from GG and tested by its author): 92 00 <mouse %> ...
          name: "SteelSeries Rival Pro",
          kind: "mouse",
          vendorId: STEELSERIES,
          productIds: [6272],
          channel: { interface: 2 },
          steps: [{ request: [0, 146], parse: (f) => f.length < 3 || f[0] !== 146 || f[2] < 1 || f[2] > 100 ? null : { capacity: f[2] } }]
        },
        ...asusMice(),
        {
          // HyperX Pulsefire Haste 2 Wireless and Haste 2 Core Wireless (NGENUITY's protocol; fuyue521's notes,
          // level = NGENUITY on 0ab5 and 0f98; HaloBattery hyperx_ngenuity.py): the Cloud Alpha 2's two steps
          // on 0xFF00/0x0001.
          name: "HyperX Pulsefire Haste 2 Wireless",
          kind: "mouse",
          vendorId: HP,
          productIds: [3992, 3479, 2741],
          channel: { usagePage: 65280, usage: 1 },
          steps: hyperxAlpha2Steps()
        },
        {
          // HyperX Pulsefire Dart (santeri3700's reverse engineering, from captures): the heartbeat 00 51,
          // answered 51 00 00 03 <percent> <charging 1 / full 2>. 16e1 is the dongle, 16e2 the cable.
          name: "HyperX Pulsefire Dart",
          kind: "mouse",
          vendorId: KINGSTON,
          productIds: [5857, 5858],
          channel: [{ usagePage: 65280 }, { usagePage: 65299 }],
          steps: [{
            request: pad([0, 81], 65),
            parse: (f) => f.length < 6 || f[0] !== 81 || f[4] < 1 || f[4] > 100 ? null : { capacity: f[4], charging: f[5] === 1 }
          }]
        },
        {
          // MSI VERSA PRO WIRELESS (HaloBattery msi.py parse_pro_reply, tested by its reporter): 00 0D B0 01 .. 05
          // on 0x00FF/0x0001; reply byte 6 = 05, level at 8, 9 = 01 on external power.
          name: "MSI VERSA PRO Wireless",
          kind: "mouse",
          vendorId: 3504,
          productIds: [8134],
          channel: { usagePage: 255, usage: 1 },
          steps: [{
            request: pad([0, 13, 176, 1, 0, 0, 0, 5], 65),
            parse: (f) => f.length < 10 || f[6] !== 5 || f[8] < 1 || f[8] > 100 ? null : { capacity: f[8], charging: f[9] === 1 }
          }]
        },
        {
          // NZXT Lift Elite Wireless (HaloBattery nzxt.py, a USBPcap of CAM, #148; both links confirmed):
          // 4E 02 81 00 B0, reply 4E 02 97 ...: level 16-bit at 17-18, charging bit 0 of byte 22. Silent while
          // NZXT CAM is open.
          name: "NZXT Lift Elite Wireless",
          kind: "mouse",
          vendorId: 7793,
          productIds: [8449, 8489],
          channel: { usagePage: 65482, usage: 1 },
          steps: [{
            request: pad([78, 2, 129, 0, 176], 64),
            parse(f) {
              if (f.length < 27 || f[0] !== 78 || f[1] !== 2 || f[2] !== 151) return null;
              const level = f[17] | f[18] << 8;
              return level >= 1 && level <= 100 ? { capacity: level, charging: !!(f[22] & 1) } : null;
            }
          }]
        },
        {
          // Cooler Master MM712 (checked by HaloBattery) and MM731 on their shared receiver 01b7 or cables
          // (syntactic-spice/coolermaster-usb-protocol, riVFerd/MM731-Controller): 46 81, reply 47 81 <model>
          // ... level at 10, charging at 11.
          name: "Cooler Master MM712, MM731",
          kind: "mouse",
          vendorId: 9494,
          productIds: [439, 361, 359],
          channel: { usagePage: 65290, interface: 3 },
          steps: [{
            request: [0, 70, 129, 0],
            parse: (f) => f.length < 12 || f[0] !== 71 || f[1] !== 129 || f[10] < 1 || f[10] > 100 ? null : { capacity: f[10], charging: !!f[11] }
          }]
        },
        {
          // VAXEE wireless dongles (ryanlewis/mousebatt protocol.rs, stuffz/mouse-battery-monitor; HaloBattery
          // vaxee.py on an E1 Wireless): feature report 0E A5 0B 01 01 -> value at 5 in 5 % steps; 0x10 = charging.
          name: "VAXEE wireless",
          kind: "mouse",
          vendorId: 12375,
          productIds: [4097, 4098, 8193, 8194],
          channel: { usagePage: 65285 },
          steps: [vaxeeStep(11, (v) => v >= 1 && v <= 20 ? { capacity: v * 5 } : null), vaxeeStep(16, (v) => ({ charging: v !== 0 }))]
        },
        {
          // CROCIRIS X7 receiver (TaskbarVitals crociris.cpp, from the vendor's WebHID hub; 97 % on hardware):
          // AA 12, reply 55 12 <len> 00 <charging> <percent> <full> <link>; link low nibble 1 = linked.
          name: "CROCIRIS X7",
          kind: "mouse",
          vendorId: 14073,
          productIds: [43552],
          channel: { usagePage: 65290, usage: 1 },
          steps: [{
            request: pad([0, 170, 18, 0, 0], 65),
            parse: (f) => f.length < 8 || f[0] !== 85 || f[1] !== 18 ? null : (f[7] & 15) !== 1 || f[5] === 0 ? OFFLINE : f[5] > 100 ? null : { capacity: f[5], charging: !!f[4] }
          }]
        },
        {
          // DARKRIM SHADOW (TaskbarVitals docs/darkrim.md, from DARKRIM's app and hardware): a fixed request
          // with its CRC, reply FE 03 10 00 02 .. <b> at byte 11: low 7 bits percent, top bit charging.
          name: "DARKRIM SHADOW",
          kind: "mouse",
          vendorId: 13908,
          productIds: [26881],
          channel: { usagePage: 65282, usage: 2, interface: 3 },
          steps: [{
            request: pad([0, 254, 3, 16, 0, 1, 0, 1, 2, 0, 1, 0, 155, 21], 65),
            parse: (f) => f.length < 12 || f[0] !== 254 || f[1] !== 3 || f[2] !== 16 || f[4] !== 2 || (f[11] & 127) < 1 || (f[11] & 127) > 100 ? null : { capacity: f[11] & 127, charging: !!(f[11] & 128) }
          }]
        },
        {
          // Ninjutso Sora V3 (OpenMouse's ninjutso codecs; HaloBattery: both links matched NinjaForce):
          // feature report 6, 16 bytes; 06 12 = level, 06 11 = charging; the value at byte 8.
          // Its 2.4G receiver is eb02 (#379): NinjaForce (ninjaforce.co, read 2026-12-10) sends report 6 to whichever
          // collection declares it and, on its receivers (eb01, eb02, eb03), first asks 06 13 whether the mouse is
          // online (byte 8 = 1). Windows refused report 6 on the receiver's 0xFF01, so 0xFF00 and 0xFF02 follow.
          name: "Ninjutso Sora V3",
          kind: "mouse",
          vendorId: 2362,
          productIds: [57360],
          channel: NINJUTSO_CHANNELS,
          steps: NINJUTSO_STEPS
        },
        {
          name: "Ninjutso Sora V3",
          kind: "mouse",
          vendorId: 2362,
          productIds: [60162, 60163],
          channel: NINJUTSO_CHANNELS,
          steps: [NINJUTSO_ONLINE, ...NINJUTSO_STEPS]
        },
        {
          // Ninjutso TEN / TEN AIR receiver 093a:eb01 (issue #445): OpenMouse's mouse-protocol (from the JavaScript
          // of Ninjutso's NinjaForce web panel; not checked on hardware there) puts it in the Sora V3's protocol
          // group, read the same way. The owner's scan saw feature 6 all zeros, which is what it returns before
          // a request is set. NinjaForce itself was not reachable to re-read. Not confirmed on hardware.
          name: "Ninjutso TEN",
          kind: "mouse",
          vendorId: 2362,
          productIds: [60161],
          channel: NINJUTSO_CHANNELS,
          steps: [NINJUTSO_ONLINE, ...NINJUTSO_STEPS]
        },
        // G-Wolves VUK on its 8K Receiver-N (33e4:3917, issue #375) and its cable (3908). G-Wolves' web driver
        // (mouse.xyz) marks the VUK "old protocol"; its getOldBattery (read in a copy of that driver's code):
        // feature report 0 of 64 bytes, 00 02 8F <1 on the receiver, 0 on the cable>, then the reply
        // A1 02 8F .. <charging> <level> (with or without a byte before it). The collection is the one with the
        // 64-byte feature report (0xFFFF here). Not confirmed on hardware.
        // The HTX Mini on its 8K Receiver-N 33e4:2717 (issue #578) and its cable 2708 is old protocol too
        // (mouse.fit 1.0.0.56 env-models.json: "HTX Mini", IsNewProtocol 0, PIDWireless 2717, PIDWired 2708).
        ...[
          ["G-Wolves VUK", [14615], 1, false],
          ["G-Wolves VUK", [14600], 0, true],
          ["G-Wolves HTX Mini", [10007], 1, false],
          ["G-Wolves HTX Mini", [9992], 0, true]
        ].map(([family, productIds, link, wired]) => ({
          name: wired ? `${family} (cable)` : family,
          family,
          kind: "mouse",
          vendorId: 13284,
          productIds,
          wired,
          channel: { usagePage: 65535 },
          steps: [{
            via: "feature",
            request: pad([0, 0, 2, 143, link], 65),
            reportId: 0,
            length: 65,
            wait: 50,
            tries: 4,
            parse: (f) => {
              const i = [0, 1, 2].find((o) => f[o] === 161 && f[o + 1] === 2 && f[o + 2] === 143);
              if (i === void 0 || f.length < i + 6) return null;
              const level = f[i + 5];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[i + 4] === 1 } : null;
            }
          }]
        })),
        // G-Wolves' "new protocol" mice (issue #546: Fenrir Pro on its 8K Receiver-N 33e4:3617). G-Wolves' web
        // driver (mouse.fit, 1.0.0.56, read 2026-12-19) lists them with XVI 1 and IsNewProtocol 1 and reads
        // them with getBatPer: feature report 0 of 64 bytes, 00 00 02 02 00 83 (byte 2 = WiredDeviceID, 2 for
        // all of them, on the receiver and the cable), 100 ms, then the reply A1 .. .. 02 .. 83 <charging>
        // <level %> (with or without a byte before it). No match means the mouse is asleep. Same 0xFFFF
        // collection as the VUK; #546's channels match #375's. 3817 is the shared 8K receiver (HTM Plus's own).
        // Not confirmed on hardware.
        ...[
          ["G-Wolves Fenrir Pro", [13847], false],
          ["G-Wolves Fenrir Pro (cable)", [13832], true],
          ["G-Wolves HSK Pro 2.0", [26647], false],
          ["G-Wolves HSK Pro 2.0 (cable)", [26632], true],
          ["G-Wolves HTXU", [22039], false],
          ["G-Wolves HTXU (cable)", [22024], true],
          ["G-Wolves mouse (8K receiver)", [14359], false, "G-Wolves HTM Plus"],
          ["G-Wolves HTM Plus (cable)", [14344], true, "G-Wolves HTM Plus"]
        ].map(([name, productIds, wired, family]) => __spreadProps(__spreadValues({
          name
        }, family ? { family } : {}), {
          kind: "mouse",
          vendorId: 13284,
          productIds,
          wired,
          channel: { usagePage: 65535 },
          steps: [{
            via: "feature",
            request: pad([0, 0, 0, 2, 2, 0, 131], 65),
            reportId: 0,
            length: 65,
            wait: 100,
            tries: 4,
            parse: (f) => {
              const i = [0, 1].find((o) => f[o] === 161 && f[o + 3] === 2 && f[o + 5] === 131);
              if (i === void 0 || f.length < i + 8) return null;
              const level = f[i + 7];
              return level >= 1 && level <= 100 ? { capacity: level, charging: f[i + 6] === 1 } : null;
            }
          }]
        })),
        ...YXT_MICE.flatMap(([cable, receiver, family]) => [[receiver, false], [cable, true]].map(([id, wired]) => __spreadProps(__spreadValues({
          name: wired ? `${family} (cable)` : family,
          family,
          kind: "mouse"
        }, wired ? { wired: true } : {}), {
          vendorId: 46756,
          productIds: [id],
          // asked a second time when nothing came: the 40c1 only answers after a first read of the report
          channel: { usagePage: 65281, usage: 1 },
          steps: YXT_STEPS,
          fallbackSteps: YXT_STEPS
        }))),
        {
          // Delux M800 Pro / Kmart wireless mouse receiver and cable (fuyue521 misc_mice.cpp; OpenMouse's kmart,
          // confirmed on 5b2f): feature report 0C 01 20 00 <sequence> (the sequence must change), level at 18,
          // state at 19 (1 charging, 2 full).
          name: "Delux M800 Pro",
          kind: "mouse",
          vendorId: 9354,
          productIds: [23343, 23342],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{
            via: "feature",
            request: deluxRequest,
            reportId: 12,
            length: 33,
            wait: 50,
            tries: 4,
            parse: (f) => f.length < 20 || f[0] !== 12 || f[2] !== 32 || f[18] < 1 || f[18] > 100 ? null : { capacity: f[18], charging: f[19] === 1 }
          }]
        },
        {
          // Redragon M690 PRO receiver (OpenMouse redragon, verified on firmware 2.95/2.97; BrimDeck): feature
          // report 5, 8 bytes. 05 80 asks if the mouse is linked, 05 90 for the status: 05 90 11 <percent>.
          // Its receiver calls itself "M690-PRO" (OpenMouse); other mice share its id (the entry below).
          name: "Redragon M690 PRO",
          kind: "mouse",
          vendorId: 9610,
          productIds: [47],
          product: /M690/i,
          channel: { usagePage: 65280, usage: 1, interface: 1 },
          steps: [
            { via: "feature", request: pad([5, 128], 8), reportId: 5, length: 8, wait: 30, tries: 3, parse: (f) => f[0] !== 5 || f[1] !== 128 ? null : f[2] === 1 ? {} : OFFLINE },
            { via: "feature", request: pad([5, 144], 8), reportId: 5, length: 8, wait: 30, tries: 3, parse: redragonPower }
          ]
        },
        {
          // Redragon M602-KS and other mice on the same SinoWealth receiver id (258a:002f, issue #271). Redragon's
          // own M602-KS software (Redragon_M602KS_Software.exe, Cfg.ini PID 002E / PID2 002F; read 2026-12-05)
          // asks only the status: SetFeature 05 90 00.. (8 bytes), 20 ms, GetFeature report 5. It never asks
          // 05 80. Not confirmed on hardware.
          name: "Redragon M602-KS",
          kind: "mouse",
          vendorId: 9610,
          productIds: [47],
          channel: { usagePage: 65280, usage: 1, interface: 1 },
          steps: [
            { via: "feature", request: pad([5, 144], 8), reportId: 5, length: 8, wait: 30, tries: 3, parse: redragonPower }
          ]
        },
        {
          name: "SteelSeries Rival 3 Wireless",
          kind: "mouse",
          vendorId: STEELSERIES,
          productIds: [6192, 6258],
          channel: { interface: 3 },
          steps: [{ request: [0, 170, 1], parse: (f) => f.length < 3 ? null : f[0] > 100 ? OFFLINE : { capacity: f[0], charging: !!f[2] } }]
        },
        {
          name: "SteelSeries Aerox and Prime Wireless",
          kind: "mouse",
          vendorId: STEELSERIES,
          productIds: [6200, 6264, 6226, 6236, 6240, 6232, 6260, 6208, 6216],
          channel: { interface: 3 },
          steps: [{
            request: [0, 210],
            parse: aeroxBattery
          }]
        },
        {
          name: "SteelSeries Aerox and Prime Wireless (cable)",
          kind: "mouse",
          wired: true,
          vendorId: STEELSERIES,
          productIds: [6202, 6266, 6228, 6238, 6242, 6234, 6262, 6210, 6218],
          channel: { interface: 3 },
          steps: [{ request: [0, 146], parse: aeroxBattery }]
        },
        {
          // Finalmouse UltralightX dongle 361d:0100 (issue #571), from Finalmouse's own XPANEL web app (WebHID,
          // read 2026-12-20): output report 4 = <2+len> <80|cmd> <len> <payload>, answers on input report 5 as
          // <2+len> <cmd> <len> <payload>. XPANEL asks "all" (cmd 60) and takes the battery from the burst:
          // 26 = state of charge (> 100 = none) + mV, 05 = cell mV (XPANEL's own curve), 25 = charging, 24 = link
          // (0 = mouse not linked). The owner's scan has the dongle's own 0D frames (signal strength, -22 dBm),
          // not the battery. Which of 26 / 05 the ULX firmware sends isn't known, so either is taken; the short
          // request is padded by Windows to the collection's own length. Not confirmed on hardware yet.
          name: "Finalmouse UltralightX",
          kind: "mouse",
          vendorId: 13853,
          productIds: [256],
          channel: { usagePage: 65280, usage: 1 },
          steps: [{ request: [4, 2, 224, 0], parse: finalmouseBattery, timeoutMs: 3e3 }],
          fallbackSteps: [{ request: [4, 2, 133, 0], parse: finalmouseBattery, timeoutMs: 3e3 }]
        },
        {
          // Fractal Design Scape headset on its dongle 36bc:0001 (issue #566), from Fractal's own Adjust Pro web
          // app (WebHID, classes BTDongle and Headset, read 2026-12-20): output report 2 = <device> <command> on
          // the FF00/0001 collection, answered on input report 2 as <device> <command> <status 0> <data>.
          // 11 21 = the dongle's state (data[3] 1 = headset connected); F1 21 = the headset's state through the
          // dongle, battery % at data[14]. Adjust Pro has no charging flag. Not confirmed on hardware yet.
          name: "Fractal Design Scape",
          kind: "headset",
          vendorId: 14012,
          productIds: [1],
          channel: { usagePage: 65280, usage: 1 },
          steps: [
            { request: [2, 17, 33], parse: (f) => f.length < 5 || f[0] !== 2 || f[1] !== 17 || f[2] !== 33 || f[3] !== 0 ? null : f[4] === 1 ? {} : OFFLINE },
            { request: [2, 241, 33], parse: (f) => f.length < 16 || f[0] !== 2 || f[1] !== 241 || f[2] !== 33 || f[3] !== 0 || f[15] > 100 ? null : { capacity: f[15] } }
          ]
        }
      ];
      function find(logicalDevice) {
        const name = String(logicalDevice.product || "");
        return DEVICES.find((d) => d.vendorId === logicalDevice.vendorId && d.productIds.includes(logicalDevice.productId) && (!d.product || d.product.test(name))) || null;
      }
      var ICON_KINDS = /* @__PURE__ */ new Set(["mouse", "keyboard", "headset", "controller"]);
      function iconKind(logicalDevice) {
        const entry = find(logicalDevice);
        return entry && ICON_KINDS.has(entry.kind) ? entry.kind : null;
      }
      module.exports = { DEVICES, find, iconKind };
    }
  });

  // Pilotes/path.js
  var require_path = __commonJS({
    "Pilotes/path.js"(exports, module) {
      module.exports = { join: (...m) => m.join("/") };
    }
  });

  // battery-hub/drivers/rapoo.js
  var require_rapoo = __commonJS({
    "battery-hub/drivers/rapoo.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var session = require_session();
      var VENDOR = 9390;
      var LISTEN_ONLY = /* @__PURE__ */ new Set([6250, 4613, 6405, 6406, 6267]);
      var PRODUCTS = /* @__PURE__ */ new Set([5139, 5140, 5143, 5281, 5289, 17939, 17940, 18081, ...LISTEN_ONLY]);
      var UNLOCK = [6, 165, 163].concat(new Array(30).fill(0));
      var TIMEOUT_MS = 4e3;
      var SLOW_PUSHERS = /* @__PURE__ */ new Set([5143, 5140, 6250, 4613, 6405, 6406, 6267]);
      var SLOW_TIMEOUT_MS = 10500;
      var RARE_PUSHERS = /* @__PURE__ */ new Set([6250, 6267, 4613]);
      var REPOKE_MS = 1e3;
      var STATUS_ON_CONTROL = /* @__PURE__ */ new Set([6267]);
      var statusChannel = (d) => d.channels.find((c) => c.usagePage === 65280 && c.usage === 2) || (STATUS_ON_CONTROL.has(d.productId) ? d.channels.find((c) => c.usagePage === 65280 && c.usage === 14) : void 0);
      var commandChannel = (d) => d.channels.find((c) => c.usagePage === 65280 && c.usage === 14);
      function matches(d) {
        return d.vendorId === VENDOR && PRODUCTS.has(d.productId) && !!statusChannel(d);
      }
      function parseStatus(f) {
        if (f.length >= 7 && f[0] === 187 && f[1] === 176) return f[5] === 1 && f[6] >= 1 && f[6] <= 100 ? { capacity: f[6] } : null;
        if (f.length >= 9 && f[0] === 189) return (f[7] === 1 || f[7] === 2) && f[8] >= 1 && f[8] <= 100 ? { capacity: f[8], charging: f[7] === 2 } : null;
        if (f.length < 9 || f[0] !== 7) return null;
        const link = f[1] & 240;
        if (link !== 16 && link !== 32) return null;
        if (f[8] < 2 || f[8] > 100) return null;
        return { capacity: f[8], charging: !!(f[7] & 2) };
      }
      var ASK = /* @__PURE__ */ new Map([[6250, [186, 247, 248]]]);
      var ASK_REPORT = 186;
      var ASK_SIZES = [32, 33];
      var ASK_TRIES = 4;
      var SCRIPT = path.join(__dirname, "..", "get-input-report.ps1");
      var SCRIPT_TIMEOUT_MS = 4e3;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      function parseAnswer(r) {
        const f = r[0] === ASK_REPORT ? r.slice(1) : r;
        if (f.length < 3 || f[0] !== 1) return null;
        if (f[1] < 1 || f[1] > 3 || f[2] < 1 || f[2] > 100) return null;
        return { capacity: f[2], charging: f[1] >= 2 };
      }
      var askSize = ASK_SIZES[0];
      function getInputReport(channelPath, size) {
        return new Promise((resolve, reject) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, String(ASK_REPORT), String(size)],
            { windowsHide: true, timeout: SCRIPT_TIMEOUT_MS },
            (err, stdout) => {
              if (err) {
                reject(new Error("mouse is not answering"));
                return;
              }
              resolve(Array.from(Buffer.from(stdout.trim(), "hex")));
            }
          );
        });
      }
      async function readAnswer(channelPath) {
        try {
          return await getInputReport(channelPath, askSize);
        } catch (e) {
          const other = ASK_SIZES.find((n) => n !== askSize);
          const r = await getInputReport(channelPath, other);
          askSize = other;
          return r;
        }
      }
      var ASK_BUDGET_MS = 5e3;
      var READ_LIMIT_MS = 17e3;
      async function ask(d, request) {
        const command = commandChannel(d);
        if (!command) return null;
        const out = await session.acquire(command.path);
        await session.write(command.path, out, request);
        const stop = Date.now() + ASK_BUDGET_MS;
        for (let i = 0; i < ASK_TRIES && Date.now() < stop; i += 1) {
          await sleep(50);
          const reading = parseAnswer(await readAnswer(command.path));
          if (reading) return reading;
        }
        return null;
      }
      async function readBattery(d) {
        const started = Date.now();
        const status = statusChannel(d);
        if (!status) throw new Error("no status channel");
        const dev = await session.acquire(status.path);
        const queued = (await session.readQueued(status.path, dev)).map(parseStatus).filter(Boolean);
        const request = ASK.get(d.productId);
        if (request && process.platform === "win32") {
          try {
            const answer = await ask(d, request);
            if (answer) return answer;
          } catch (e) {
          }
        }
        if (queued.length) return queued[queued.length - 1];
        const command = LISTEN_ONLY.has(d.productId) ? null : commandChannel(d);
        const out = command ? await session.acquire(command.path) : null;
        const deadline = Math.min(Date.now() + (SLOW_PUSHERS.has(d.productId) ? SLOW_TIMEOUT_MS : TIMEOUT_MS), started + READ_LIMIT_MS);
        let nextPoke = 0;
        while (Date.now() < deadline) {
          if (out && Date.now() >= nextPoke) {
            await session.write(command.path, out, UNLOCK);
            nextPoke = Date.now() + REPOKE_MS;
          }
          const reading = parseStatus(await session.read(status.path, dev, 100));
          if (reading) return reading;
        }
        if (RARE_PUSHERS.has(d.productId)) throw new Error("waiting for the mouse to send its level");
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "rapoo", matches, readBattery, parseStatus, parseAnswer, ASK, UNLOCK };
    }
  });

  // battery-hub/drivers/hs6209.js
  var require_hs6209 = __commonJS({
    "battery-hub/drivers/hs6209.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var session = require_session();
      var PRODUCTS = /* @__PURE__ */ new Map([
        [7847, /* @__PURE__ */ new Set([100, 102, 103, 361])],
        // 0067 (#588): the same five collections as 32C2:0066, no reading seen from one yet
        [12994, /* @__PURE__ */ new Set([18, 24, 100, 102])],
        [5215, /* @__PURE__ */ new Set([806])],
        [11145, /* @__PURE__ */ new Set([67])]
      ]);
      var STATUS = [181, 1, 0, 0, 0, 0, 0, 0];
      var REGISTERS = [181, 5, 0, 0, 0, 0, 0, 0];
      var PLAIN_MS = 1500;
      var CONTROL_MS = 2e3;
      var LINK_MS = 800;
      var REPOKE_MS = 500;
      var READ_SLICE_MS = 100;
      var SCRIPT = path.join(__dirname, "..", "output-report.ps1");
      var SCRIPT_TIMEOUT_MS = 6e3;
      var channelOf = (d) => (d.channels || []).find((c) => c.usagePage === 65461 && (c.usage === void 0 || c.usage === 1));
      function matches(d) {
        const products = PRODUCTS.get(d.vendorId);
        return !!products && products.has(d.productId) && !!channelOf(d);
      }
      function parseFrame(f) {
        if (!f || f.length < 4 || f[0] !== 181) return null;
        if (f[1] === 1) {
          const level = f[3] & 127;
          return level >= 1 && level <= 100 ? { capacity: level, charging: false } : null;
        }
        if (f.length >= 8 && f[1] === 103) return { link: f[7] };
        if (f.length >= 7 && f[1] === 5 && f[2] === 148) return { link: f[6] };
        return null;
      }
      function sendControl(channelPath) {
        const hex = STATUS.map((b) => b.toString(16).padStart(2, "0")).join("");
        return new Promise((resolve, reject) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, hex],
            { windowsHide: true, timeout: SCRIPT_TIMEOUT_MS },
            (err) => err ? reject(new Error("could not send to device")) : resolve()
          );
        });
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        let link = null;
        let writeError = null;
        const listen = async (until, request) => {
          let nextPoke = 0;
          while (until()) {
            if (request && Date.now() >= nextPoke) {
              try {
                await dev.write(request);
              } catch (e) {
                writeError = e;
              }
              nextPoke = Date.now() + REPOKE_MS;
            }
            const parsed = parseFrame(await session.read(channel.path, dev, READ_SLICE_MS));
            if (parsed && parsed.capacity) return parsed;
            if (parsed) link = parsed.link;
          }
          return null;
        };
        const plainUntil = Date.now() + PLAIN_MS;
        const plain = await listen(() => Date.now() < plainUntil, STATUS);
        if (plain) return plain;
        let sentAt = null;
        const giveUpAt = Date.now() + SCRIPT_TIMEOUT_MS + CONTROL_MS;
        const sent = sendControl(channel.path).catch(() => {
        }).then(() => {
          sentAt = Date.now();
        });
        const control = await listen(() => Date.now() < giveUpAt && (sentAt === null || Date.now() < sentAt + CONTROL_MS), null);
        await sent;
        if (control) return control;
        if (link === null) {
          const linkUntil = Date.now() + LINK_MS;
          await listen(() => Date.now() < linkUntil && link === null, REGISTERS);
        }
        if (link === 0) throw new Error("mouse is off");
        if (link === null && writeError) throw writeError;
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "hs6209", matches, readBattery, parseFrame, PRODUCTS };
    }
  });

  // battery-hub/drivers/tabled.js
  var require_tabled = __commonJS({
    "battery-hub/drivers/tabled.js"(exports, module) {
      var { exchange } = require_exchange();
      var session = require_session();
      var table = require_table();
      var READ_SLICE_MS = 100;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      function channelsFor(logicalDevice, entry) {
        const rules = entry.channel ? [].concat(entry.channel) : null;
        if (!rules) return logicalDevice.channels.filter((c) => c.usagePage >= 65280);
        const fits = (rule, c) => (rule.usagePage === void 0 || c.usagePage === rule.usagePage) && (rule.usage === void 0 || (rule.usage === null ? c.usage == null : c.usage === rule.usage)) && (rule.interface === void 0 || c.interface === rule.interface) && (rule.path === void 0 || rule.path.test(String(c.path || "")));
        const found = [];
        for (const rule of rules) for (const c of logicalDevice.channels) if (fits(rule, c) && !found.includes(c)) found.push(c);
        return found;
      }
      function matches(logicalDevice) {
        const entry = table.find(logicalDevice);
        return !!entry && channelsFor(logicalDevice, entry).length > 0;
      }
      async function featureRead(channel, step, request, accept) {
        var _a, _b;
        let dev = await session.acquire(channel.path);
        if (request) await session.sendFeatureReport(channel.path, dev, request);
        let length = Math.max(step.length || 0, 65);
        for (let i = 0; i < (step.tries || 4); i++) {
          await sleep((_a = step.wait) != null ? _a : 50);
          let frame;
          try {
            frame = await session.getFeatureReport(channel.path, dev, step.reportId, length);
          } catch (e) {
            if (!step.length || length === step.length) throw e;
            length = step.length;
            dev = await session.acquire(channel.path);
            if (request) {
              const again = typeof step.request === "function" ? step.request() || request : request;
              await session.sendFeatureReport(channel.path, dev, again);
              await sleep((_b = step.wait) != null ? _b : 50);
            }
            frame = await session.getFeatureReport(channel.path, dev, step.reportId, length);
          }
          const result = accept(frame);
          if (result !== null && result !== void 0) return result;
        }
        throw new Error("timeout waiting for battery response");
      }
      async function featureThenInput(channel, step, request, accept) {
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        await session.sendFeatureReport(channel.path, dev, request);
        const deadline = Date.now() + (step.timeoutMs || 1500);
        while (Date.now() < deadline) {
          const frame = await session.read(channel.path, dev, READ_SLICE_MS);
          if (frame.length === 0) continue;
          const result = accept(frame);
          if (result !== null && result !== void 0) return result;
        }
        throw new Error("timeout waiting for battery response");
      }
      var takenReportId = /* @__PURE__ */ new Map();
      async function exchangeTryingIds(channel, step, request, accept) {
        const known = takenReportId.get(channel.path);
        const ids = known === void 0 ? step.reportIds : [known, ...step.reportIds.filter((id) => id !== known)];
        for (let i = 0; i < ids.length; i++) {
          try {
            const result = await exchange(channel, [ids[i], ...request.slice(1)], accept, step.timeoutMs);
            takenReportId.set(channel.path, ids[i]);
            return result;
          } catch (e) {
            const refused = /cannot write/i.test(e.message);
            if (!refused) takenReportId.set(channel.path, ids[i]);
            if (!refused || i === ids.length - 1) throw e;
          }
        }
        throw new Error("Cannot write: no report id was taken");
      }
      async function runStep(channel, step, productId, reading) {
        var _a;
        const request = typeof step.request === "function" ? step.request(reading) : step.request;
        if (request === null) return {};
        const accept = (frame) => step.parse(frame, productId, reading);
        if (step.via === "feature") return featureRead(channel, step, request, accept);
        if (step.via === "feature-input") return featureThenInput(channel, step, request, accept);
        if (step.reportIds) return exchangeTryingIds(channel, step, request, accept);
        if (step.noReply) {
          const dev = await session.acquire(channel.path);
          await session.write(channel.path, dev, request);
          await sleep((_a = step.wait) != null ? _a : 50);
          return {};
        }
        return exchange(channel, request, accept, step.timeoutMs);
      }
      async function runSteps(channel, entry, steps, productId) {
        const reading = { charging: null };
        for (const step of steps) {
          const part = await runStep(channel, step, productId, reading);
          if (part.offline) throw new Error(`${entry.kind} is off`);
          Object.assign(reading, part);
        }
        if (typeof reading.capacity !== "number") throw new Error("waiting for device to report");
        for (const key of Object.keys(reading)) if (key.startsWith("_")) delete reading[key];
        return reading;
      }
      async function readChannel(channel, entry, productId) {
        try {
          return await runSteps(channel, entry, entry.steps, productId);
        } catch (e) {
          const refused = entry.fallbackOnRefusal && /cannot write/i.test(e.message);
          if (!entry.fallbackSteps || !(refused || /^timeout/.test(e.message))) throw e;
          return runSteps(channel, entry, entry.fallbackSteps, productId);
        }
      }
      var WAKE_COOLDOWN_MS = 5 * 60 * 1e3;
      var lastWake = /* @__PURE__ */ new Map();
      async function wake(logicalDevice, entry) {
        var _a;
        const [channel] = channelsFor(logicalDevice, { channel: entry.wake.channel });
        if (!channel || Date.now() - (lastWake.get(channel.path) || 0) < WAKE_COOLDOWN_MS) return false;
        lastWake.set(channel.path, Date.now());
        try {
          const dev = await session.acquire(channel.path);
          await session.write(channel.path, dev, entry.wake.request);
        } catch (_) {
          return false;
        }
        await sleep((_a = entry.wake.waitMs) != null ? _a : 200);
        return true;
      }
      async function readBattery(logicalDevice) {
        const hs6209 = require_hs6209();
        if (hs6209.matches(logicalDevice)) return hs6209.readBattery(logicalDevice);
        const entry = table.find(logicalDevice);
        if (!entry) throw new Error("unsupported device");
        let lastError = new Error("no command channel");
        let silent = false;
        for (let attempt = 0; attempt < 2; attempt++) {
          for (const channel of channelsFor(logicalDevice, entry)) {
            try {
              return await readChannel(channel, entry, logicalDevice.productId);
            } catch (e) {
              lastError = e;
              if (/^timeout/.test(e.message)) silent = true;
              if (/ is off$| no battery level /.test(e.message)) break;
            }
          }
          if (attempt > 0 || !silent || !entry.wake || / is off$| no battery level /.test(lastError.message)) break;
          if (!await wake(logicalDevice, entry)) break;
        }
        if (silent && !entry.wired && !/ is off$| no battery level /.test(lastError.message)) throw new Error(`${entry.kind} is not answering`);
        throw lastError;
      }
      module.exports = { id: "tabled", matches, readBattery, channelsFor, runSteps, WAKE_COOLDOWN_MS, lastWake };
    }
  });

  // battery-hub/drivers/bytech-8k.js
  var require_bytech_8k = __commonJS({
    "battery-hub/drivers/bytech-8k.js"(exports, module) {
      var session = require_session();
      var VENDOR = 14126;
      var PRODUCTS = /* @__PURE__ */ new Set([4204]);
      var REPORT = 9;
      var SIZE = 20;
      var ACK_WAIT_MS = 150;
      var REPLY_WAIT_MS = 1500;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65376 && c.usage === 97);
      var low = (bytes) => bytes.reduce((a, b) => a + b, 0) & 255;
      var padded = (bytes) => bytes.concat(new Array(Math.max(0, SIZE - bytes.length)).fill(0));
      var ATK_8K = /* @__PURE__ */ new Set([4674, 4676, 4693]);
      function matches(d) {
        return (d.vendorId === VENDOR && PRODUCTS.has(d.productId) || d.vendorId === 14139 && ATK_8K.has(d.productId)) && !!channelOf(d);
      }
      function packet(total, index, payload, sync2) {
        const body = [102, total | (sync2 & 4) << 5, index | (sync2 & 2) << 6, payload.length | (sync2 & 1) << 7, ...payload];
        return padded([REPORT, ...body, low(body)]);
      }
      function batteryRequest(sync2 = 1) {
        const command = new Array(63).fill(0);
        command[0] = 135;
        command[3] = 1;
        command[62] = 255 - (REPORT + low(command.slice(0, 62))) % 256;
        const data = [REPORT, ...command];
        const packets = [];
        for (let i = 0; i < 5; i++) packets.push(packet(5, i + 1, data.slice(i * 14, i * 14 + 14), sync2 + i & 7));
        return packets;
      }
      var payloadLength = (f) => f[4] & 127;
      function valid(f) {
        if (f.length < 6 || f[0] !== REPORT || f[1] !== 102) return false;
        const length = payloadLength(f);
        return length <= 14 && f.length > 5 + length && f[5 + length] === low(f.slice(1, 5 + length));
      }
      var ackFor = (f) => padded([REPORT, f[1], f[2], f[3], f[4] & 128, f[1] + f[2] + f[3] + (f[4] & 128) & 255]);
      function level(value, flags) {
        if (value < 1 || value > 100) return null;
        if (flags & 15) return { capacity: 100, charging: false };
        return { capacity: value, charging: (flags & 240) !== 0 };
      }
      function parseFrame(f) {
        if (!valid(f) || payloadLength(f) < 4 || (f[3] & 127) !== 1) return null;
        if (f[5] === 254 && f[6] === 5) return level(f[7], f[8]);
        const p = f[5] === REPORT && f[6] === 135 ? 6 : 5;
        if (f[p] !== 135 || f[p + 1] !== 0 || payloadLength(f) < p + 8 - 5) return null;
        return level(f[p + 6], f[p + 7]);
      }
      var sync = 1;
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        let reading = null;
        const take = async (f) => {
          if (!valid(f)) return false;
          if (payloadLength(f) > 0) await session.write(channel.path, dev, ackFor(f));
          const r = parseFrame(f);
          if (r) reading = r;
          return payloadLength(f) === 0;
        };
        for (const f of await session.readQueued(channel.path, dev)) await take(f);
        if (reading) return reading;
        for (let attempt = 0; attempt < 2 && !reading; attempt++) {
          const packets = batteryRequest(sync);
          sync = sync + packets.length & 7;
          for (const p of packets) {
            for (let tries = 0; tries < 3; tries++) {
              await session.write(channel.path, dev, p);
              const end2 = Date.now() + ACK_WAIT_MS;
              let acked = false;
              while (!acked && Date.now() < end2) {
                const f = await session.read(channel.path, dev, Math.max(1, end2 - Date.now()));
                if (f.length) acked = await take(f);
              }
              if (acked) break;
            }
          }
          const end = Date.now() + REPLY_WAIT_MS;
          while (!reading && Date.now() < end) {
            const f = await session.read(channel.path, dev, Math.max(1, end - Date.now()));
            if (f.length) await take(f);
          }
          const rest = Date.now() + 300;
          while (reading && Date.now() < rest) {
            const f = await session.read(channel.path, dev, Math.max(1, rest - Date.now()));
            if (!f.length) break;
            await take(f);
          }
        }
        if (!reading) throw new Error("keyboard is not answering");
        return reading;
      }
      module.exports = { id: "bytech-8k", matches, readBattery, parseFrame, batteryRequest, ackFor, valid };
    }
  });

  // battery-hub/drivers/compx.js
  var require_compx = __commonJS({
    "battery-hub/drivers/compx.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var session = require_session();
      var VENDOR = 13652;
      var PRODUCT = 64009;
      var USAGE_PAGE = 65282;
      var LENGTH = 20;
      var PLAIN_MS = 1500;
      var CONTROL_MS = 2e3;
      var REPOKE_MS = 500;
      var READ_SLICE_MS = 100;
      var SCRIPT = path.join(__dirname, "..", "output-report.ps1");
      var SCRIPT_TIMEOUT_MS = 6e3;
      function frame(command, argument) {
        const f = new Array(LENGTH).fill(0);
        f[0] = 19;
        f[1] = command;
        f[2] = argument;
        f[LENGTH - 1] = f.reduce((sum, b) => sum + b, 0) & 255;
        return f;
      }
      var SESSION = frame(5, 1);
      var QUERIES = [frame(74, 1), frame(74, 0)];
      var REQUESTS = [SESSION, ...QUERIES];
      var channelOf = (logicalDevice) => logicalDevice.channels.find((c) => c.usagePage === USAGE_PAGE && (c.usage === void 0 || c.usage === 2));
      var MCHOSE_KB = 16868;
      var MCHOSE_KB_PRODUCTS = /* @__PURE__ */ new Set([8193, 8196]);
      var MCHOSE_G87_V2 = "3837:201b";
      var VGN_KB = /* @__PURE__ */ new Set([
        "391d:2a01",
        "391d:2a02",
        "258a:027b",
        "258a:024f",
        "258a:027f",
        // HATOR HELLYBERRY HK75WL 379a:a006 (issue #274): its scan caught 13 0A 01 00 04 02 01 00 .. 25 on
        // 0xFF02/0x0002: this framing with its sum, but sub-report 02, not the 05 battery frame, so the scan
        // holds no level. HATOR's web hub doesn't list it. Not confirmed.
        "379a:a006",
        // BASIKE BA-KEY391 and Royal Kludge keyboards on the "Gaming KB" receiver 258a:0150 (issue #89): Royal Kludge's
        // own RK Keyboard Software V4.6 lists this receiver and reads it with this 13 4A 01 frame (level, then
        // state), though it keeps the level hidden by default. The owners' scans caught the 13 0A link push.
        // Not confirmed on hardware.
        "258a:0150"
      ]);
      function matches(logicalDevice) {
        const { vendorId, productId } = logicalDevice;
        const id = `${(vendorId || 0).toString(16).padStart(4, "0")}:${(productId || 0).toString(16).padStart(4, "0")}`;
        const known = vendorId === VENDOR && productId === PRODUCT || vendorId === MCHOSE_KB && MCHOSE_KB_PRODUCTS.has(productId) || id === MCHOSE_G87_V2 || VGN_KB.has(id);
        return known && !!channelOf(logicalDevice);
      }
      function parseFrame(f) {
        if (f.length < LENGTH || f[0] !== 19) return null;
        let sum = 0;
        for (let i = 0; i < LENGTH - 1; i++) sum += f[i];
        if ((sum & 255) !== f[LENGTH - 1]) return null;
        let level = null;
        let flags = 0;
        if ((f[1] & 127) === 74 && f[2] === 1 && f[3] === 0 && f[4] === 2) [level, flags] = [f[5], f[6]];
        else if (f[1] === 10 && f[2] === 1 && f[4] === 4 && f[5] === 5) [level, flags] = [f[6], f[7]];
        else if (f[1] === 10 && f[2] === 1 && f[4] === 4 && f[5] === 2 && f[6] === 0) return { offline: true };
        else if ((f[1] & 127) === 5 && f[2] === 1 && (f[4] & 15) > 0) return { ack: true };
        if (level === null || level < 1 || level > 100) return null;
        return { capacity: level, charging: (flags & 240) !== 0 && (flags & 15) === 0 };
      }
      function sendControl(channelPath) {
        const hex = REQUESTS.map((r) => r.map((b) => b.toString(16).padStart(2, "0")).join(""));
        return new Promise((resolve, reject) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, hex.join(",")],
            { windowsHide: true, timeout: SCRIPT_TIMEOUT_MS },
            (err) => err ? reject(new Error("could not send to device")) : resolve()
          );
        });
      }
      var mouseReceivers = /* @__PURE__ */ new Set();
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        if (mouseReceivers.has(channel.path)) {
          try {
            return await require_kysona().readMouse(logicalDevice);
          } catch (e) {
            if (!/ is off$/.test(e.message)) mouseReceivers.delete(channel.path);
            throw e;
          }
        }
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        let answered = false;
        let writeError = null;
        const listen = async (more, poke) => {
          let nextPoke = 0;
          while (more()) {
            if (poke && Date.now() >= nextPoke) {
              for (const request of REQUESTS) {
                try {
                  await dev.write(request);
                } catch (e) {
                  writeError = e;
                }
              }
              nextPoke = Date.now() + REPOKE_MS;
            }
            const parsed = parseFrame(await session.read(channel.path, dev, READ_SLICE_MS));
            if (parsed && parsed.ack) answered = true;
            else if (parsed) return parsed;
          }
          return null;
        };
        const result = (reading) => {
          if (reading.offline) throw new Error("keyboard is off");
          return reading;
        };
        const plainUntil = Date.now() + PLAIN_MS;
        const plain = await listen(() => Date.now() < plainUntil, true);
        if (plain) return result(plain);
        let controlError = null;
        let sentAt = null;
        const giveUpAt = Date.now() + SCRIPT_TIMEOUT_MS + CONTROL_MS;
        const sent = sendControl(channel.path).catch((e) => {
          controlError = e;
        }).then(() => {
          sentAt = Date.now();
        });
        const control = await listen(() => Date.now() < giveUpAt && (sentAt === null || Date.now() < sentAt + CONTROL_MS), false);
        await sent;
        if (control) return result(control);
        if (answered) throw new Error("keyboard is not answering");
        if (logicalDevice.vendorId === VENDOR) {
          const reading = await require_kysona().readMouse(logicalDevice);
          mouseReceivers.add(channel.path);
          return reading;
        }
        throw writeError || controlError || new Error("timeout waiting for battery response");
      }
      module.exports = { id: "compx", matches, readBattery, parseFrame, frame };
    }
  });

  // battery-hub/drivers/kysona.js
  var require_kysona = __commonJS({
    "battery-hub/drivers/kysona.js"(exports, module) {
      var { findChannel } = require_catalog();
      var session = require_session();
      var compx = require_compx();
      var table = require_table();
      var USAGE_PAGE_COMMAND = 65282;
      var BATTERY_REQUEST = [8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 73];
      var STATUS_REQUEST = [8, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 74];
      var FRAME_LENGTH = 17;
      var OFF_ANSWERS = 2;
      var ASLEEP = "mouse is asleep";
      var RESPONSE_TIMEOUT_MS = 4e3;
      var REPOKE_MS = 500;
      var READ_SLICE_MS = 100;
      var KNOWN_VENDOR_IDS = /* @__PURE__ */ new Set([13652]);
      var COMPX_CHIP_VENDOR_IDS = /* @__PURE__ */ new Set([14139, 9639, 9741, 14234]);
      var hasCollection = (logicalDevice, usagePage, usage) => logicalDevice.channels.some((c) => c.usagePage === usagePage && c.usage === usage);
      var hasCompxLayout = (logicalDevice) => hasCollection(logicalDevice, 65282, 2) && hasCollection(logicalDevice, 65284, 2);
      var VGN = 14621;
      var VGN_COMPX_PIDS = /* @__PURE__ */ new Set([4101, 6661, 4125, 6682, 4146, 4141, 4148, 6703, 4149, 6704, 4150, 6705, 4152, 6706, 4153, 6707]);
      var OTHER_BRANDS = /* @__PURE__ */ new Set(["046a:0330", "046a:0332", "3710:5406", "3710:3414", "3710:3510", "3710:3527", "3710:5504", "3710:7507", "33e4:3854", "3367:1961", "14a5:c009", "14a5:c010", "35bb:d3fb"]);
      var idOf = (d) => `${(d.vendorId || 0).toString(16).padStart(4, "0")}:${(d.productId || 0).toString(16).padStart(4, "0")}`;
      function matches(logicalDevice) {
        if (compx.matches(logicalDevice)) return false;
        if (table.find(logicalDevice)) return false;
        if (logicalDevice.vendorId === VGN) return VGN_COMPX_PIDS.has(logicalDevice.productId) && hasCollection(logicalDevice, 65282, 2);
        if (OTHER_BRANDS.has(idOf(logicalDevice))) return hasCollection(logicalDevice, 65282, 2);
        if (KNOWN_VENDOR_IDS.has(logicalDevice.vendorId)) return !!findChannel(logicalDevice, USAGE_PAGE_COMMAND);
        if (COMPX_CHIP_VENDOR_IDS.has(logicalDevice.vendorId) && hasCompxLayout(logicalDevice)) return true;
        return logicalDevice.vendorId === 9639 && hasCollection(logicalDevice, 65282, 2) && !!answerChannel(logicalDevice);
      }
      function parseFrame(arr, tenths = false, twoCharges = false) {
        if (arr[1] !== 4) return null;
        if (arr[0] === 8) {
          let capacity2 = arr[6];
          if (!(capacity2 > 0 && capacity2 <= 100)) return null;
          if (tenths && capacity2 <= 10) capacity2 *= 10;
          return { capacity: capacity2, charging: capacity2 < 100 && (arr[7] === 1 || twoCharges && arr[7] === 2), voltageMv: arr[8] << 8 | arr[9] };
        }
        if (arr[0] !== 9 || arr.length < 8) return null;
        let capacity = arr[6] & 127;
        if ((tenths || arr[5] === 1 || arr[4] === 10) && capacity <= 10) capacity *= 10;
        if (!(capacity > 0 && capacity <= 100)) return null;
        return { capacity, charging: capacity < 100 && (!!arr[7] || !!(arr[6] & 128)) };
      }
      function parseStatus(arr) {
        if (arr.length < FRAME_LENGTH || arr[0] !== 8 && arr[0] !== 9 || arr[1] !== 3 || arr[6] > 1) return null;
        let sum = 0;
        for (let i = 0; i < FRAME_LENGTH - 1; i++) sum += arr[i];
        if ((85 - sum & 255) !== arr[FRAME_LENGTH - 1]) return null;
        return arr[6] === 1;
      }
      function commandChannels(logicalDevice) {
        const main = findChannel(logicalDevice, USAGE_PAGE_COMMAND);
        const others = logicalDevice.channels.filter((c) => c !== main && c.usagePage >= 65280);
        return main ? [main, ...others] : [];
      }
      var PULSAR = 14096;
      var VOLTAGE_LEVEL = /* @__PURE__ */ new Set(["3554:f54c", "3554:f54f", "3554:f54d", "3554:f517", "3554:f5f4", "3554:f5f7", "3554:f515", "3554:f5f6"]);
      var usesVoltage = (d) => d.vendorId === PULSAR || VOLTAGE_LEVEL.has(`${(d.vendorId || 0).toString(16).padStart(4, "0")}:${(d.productId || 0).toString(16).padStart(4, "0")}`);
      var PULSAR_MV = [
        3050,
        3420,
        3480,
        3540,
        3600,
        3660,
        3720,
        3760,
        3800,
        3840,
        3880,
        3920,
        3940,
        3960,
        3980,
        4e3,
        4020,
        4040,
        4060,
        4080,
        4110
      ];
      function pulsarLevel(mv, charging) {
        if (!(mv > 0)) return null;
        const step = PULSAR_MV.findIndex((top) => mv < top);
        if (step === -1) return charging ? 99 : 100;
        if (step === 0) return null;
        const low = PULSAR_MV[step - 1];
        let level = (mv - low) / ((PULSAR_MV[step] - low) / 5) + 5 * (step - 1);
        if (level === 0 || level === 15) level += 1;
        return Math.round(level) || null;
      }
      function pulsarReading(reading) {
        const level = pulsarLevel(reading.voltageMv, reading.charging);
        return level ? __spreadProps(__spreadValues({}, reading), { capacity: level }) : reading;
      }
      async function readBattery(logicalDevice) {
        if (compx.matches(logicalDevice)) return compx.readBattery(logicalDevice);
        return readMouse(logicalDevice);
      }
      async function readMouse(logicalDevice) {
        const channels = commandChannels(logicalDevice);
        if (!channels.length) throw new Error("no command channel");
        const failures = [];
        const answers = answerChannel(logicalDevice);
        const tenths = readsTenths(logicalDevice);
        const twoCharges = logicalDevice.vendorId === 9741;
        for (const channel of channels) {
          try {
            const reading = await readFrom(channel, channel === channels[0] ? answers : null, tenths, twoCharges);
            return usesVoltage(logicalDevice) ? pulsarReading(reading) : reading;
          } catch (e) {
            if (!/cannot write|could not read/i.test(e.message)) throw e;
            failures.push({ channel, error: e });
          }
        }
        if (failures.length === 1) throw failures[0].error;
        const name = (c) => `${c.usagePage.toString(16)}:${c.usage === void 0 ? "----" : c.usage.toString(16).padStart(4, "0")}`;
        throw new Error(failures.map((f) => `${name(f.channel)} ${f.error.message}`).join("; "));
      }
      var featureOnly = /* @__PURE__ */ new Set();
      var FEATURE_WAIT_MS = 150;
      var sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      var sameBytes = (a, b) => a.length >= b.length && b.every((x, i) => a[i] === x);
      async function readFrom(channel, answers, tenths = false, twoCharges = false) {
        if (answers && split.has(channel.path)) return readSplit(channel, answers, tenths, twoCharges);
        if (featureOnly.has(channel.path)) return readByFeature(channel, tenths, twoCharges);
        try {
          return await readByInput(channel, tenths, twoCharges);
        } catch (e) {
          if (!/could not read/i.test(e.message)) throw e;
          if (answers) {
            try {
              const reading = await readSplit(channel, answers, tenths, twoCharges);
              split.add(channel.path);
              return reading;
            } catch (splitError) {
              if (splitError.message === ASLEEP) throw splitError;
            }
          }
          featureOnly.add(channel.path);
          try {
            return await readByFeature(channel, tenths, twoCharges);
          } catch (featureError) {
            if (featureError.message === ASLEEP) throw featureError;
            throw new Error(`${e.message} (feature reports: ${featureError.message})`);
          }
        }
      }
      var FEATURE_READS = 4;
      async function askByFeature(channel, dev, request) {
        await session.sendFeatureReport(channel.path, dev, request);
        for (let i = 0; i < FEATURE_READS; i++) {
          await sleep(FEATURE_WAIT_MS);
          const answer = await session.getFeatureReport(channel.path, dev, request[0], FRAME_LENGTH);
          if (!sameBytes(answer, request)) return answer;
        }
        return [];
      }
      async function readByFeature(channel, tenths = false, twoCharges = false) {
        try {
          const dev = await session.acquire(channel.path);
          const deadline = Date.now() + RESPONSE_TIMEOUT_MS;
          let offInARow = 0;
          while (Date.now() < deadline) {
            const status = parseStatus(await askByFeature(channel, dev, STATUS_REQUEST));
            if (status === false) {
              if (++offInARow >= OFF_ANSWERS) throw new Error(ASLEEP);
            } else {
              offInARow = 0;
              const reading = parseFrame(await askByFeature(channel, dev, BATTERY_REQUEST), tenths, twoCharges);
              if (reading) return reading;
            }
            await sleep(REPOKE_MS);
          }
          throw new Error("timeout waiting for battery response");
        } catch (e) {
          if (e.message !== ASLEEP) featureOnly.delete(channel.path);
          throw e;
        }
      }
      var split = /* @__PURE__ */ new Set();
      var TENTHS_RECEIVERS = /* @__PURE__ */ new Set([64063, 64007, 64008, 64074]);
      var tenthsId = (id) => {
        const [v, p] = String(id || "").split(":").map(Number);
        return v === 9639 && TENTHS_RECEIVERS.has(p);
      };
      var readsTenths = (d) => TENTHS_RECEIVERS.has(d.productId) || tenthsId(d.savedAs);
      var answerChannel = (logicalDevice) => logicalDevice.channels.find((c) => c.usagePage === 65281) || null;
      async function readSplit(channel, answers, tenths = false, twoCharges = false) {
        const out = await session.acquire(channel.path);
        const dev = await session.acquire(answers.path);
        await session.readQueued(answers.path, dev);
        let byWrite = false;
        const send = async (request) => {
          if (!byWrite) {
            try {
              return await session.sendFeatureReport(channel.path, out, request);
            } catch (e) {
              byWrite = true;
            }
          }
          return session.write(channel.path, out, request);
        };
        const deadline = Date.now() + RESPONSE_TIMEOUT_MS;
        let nextPoke = 0;
        let offInARow = 0;
        let connected = null;
        while (Date.now() < deadline) {
          if (Date.now() >= nextPoke) {
            await send(STATUS_REQUEST);
            if (connected !== false) await send(BATTERY_REQUEST);
            nextPoke = Date.now() + REPOKE_MS;
          }
          const frame = await session.read(answers.path, dev, READ_SLICE_MS);
          const reading = parseFrame(frame, tenths, twoCharges);
          if (reading) return reading;
          const status = parseStatus(frame);
          if (status === true) {
            connected = true;
            offInARow = 0;
          } else if (status === false) {
            connected = false;
            if (++offInARow >= OFF_ANSWERS) throw new Error(ASLEEP);
          }
        }
        throw new Error("timeout waiting for battery response");
      }
      async function readByInput(channel, tenths = false, twoCharges = false) {
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        const deadline = Date.now() + RESPONSE_TIMEOUT_MS;
        let nextPoke = 0;
        let pokes = 0;
        let connected = null;
        let offInARow = 0;
        while (Date.now() < deadline) {
          if (Date.now() >= nextPoke) {
            await dev.write(STATUS_REQUEST);
            if (connected || connected === null && pokes > 0) await dev.write(BATTERY_REQUEST);
            pokes += 1;
            nextPoke = Date.now() + REPOKE_MS;
          }
          const frame = await session.read(channel.path, dev, READ_SLICE_MS);
          const reading = parseFrame(frame, tenths, twoCharges);
          if (reading) return reading;
          const status = parseStatus(frame);
          if (status === true) {
            if (!connected) nextPoke = 0;
            connected = true;
            offInARow = 0;
          } else if (status === false) {
            connected = false;
            if (++offInARow >= OFF_ANSWERS) throw new Error(ASLEEP);
          }
        }
        throw new Error("timeout waiting for battery response");
      }
      module.exports = { id: "kysona", hasWiredIdentity: true, matches, parseFrame, parseStatus, readBattery, readMouse, readsTenths, pulsarLevel, usesVoltage };
    }
  });

  // Pilotes/compx.js
  var require_compx2 = __commonJS({
    "Pilotes/compx.js"(exports, module) {
      var { matches, parseFrame, frame } = require_compx();
      var { exchange } = require_exchange();
      var { readMouse } = require_kysona();
      var canalDe = (a) => a.channels.find((c) => c.usagePage === 65282 && (c.usage === void 0 || c.usage === 2));
      var niveau = (r) => {
        const lu = parseFrame(r);
        return lu && !lu.ack ? lu : null;
      };
      module.exports = {
        id: "compx",
        matches,
        async readBattery(appareil) {
          let echec;
          for (const forme of [1, 0]) {
            try {
              const lu = await exchange(canalDe(appareil), frame(74, forme), niveau, 1200);
              if (lu.offline) throw new Error("keyboard is off");
              return lu;
            } catch (e) {
              echec = e;
              if (/ is off$/.test(e.message)) throw e;
            }
          }
          if (appareil.vendorId === 13652) return __spreadProps(__spreadValues({}, await readMouse(appareil)), { genre: "souris" });
          throw echec;
        }
      };
    }
  });

  // battery-hub/drivers/mchose-mouse.js
  var require_mchose_mouse = __commonJS({
    "battery-hub/drivers/mchose-mouse.js"(exports, module) {
      var session = require_session();
      var MCHOSE = 14391;
      var MCHOSE_ALT = 21075;
      var PRODUCT_IDS = /* @__PURE__ */ new Set([4097, 16720, 16418, 4106, 4107, 4108, 4105]);
      var OTHER_IDS = /* @__PURE__ */ new Set(["41e4:1101", "41e4:1102", "0bda:4762"]);
      var PAGES = [65281, 65291];
      var REPORT_ID = 17;
      var READ_DEVICE = 6;
      var DATA_LENGTH = 20;
      var ANSWER_ATTEMPTS = 6;
      var ANSWER_WAIT_MS = 30;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var channelsOf = (logicalDevice) => logicalDevice.channels.filter((c) => PAGES.includes(c.usagePage));
      function matches(logicalDevice) {
        const id = `${(logicalDevice.vendorId || 0).toString(16).padStart(4, "0")}:${(logicalDevice.productId || 0).toString(16).padStart(4, "0")}`;
        const known = logicalDevice.vendorId === MCHOSE && PRODUCT_IDS.has(logicalDevice.productId) || logicalDevice.vendorId === MCHOSE_ALT || OTHER_IDS.has(id);
        return known && channelsOf(logicalDevice).length > 0;
      }
      function request() {
        const data = new Array(DATA_LENGTH).fill(0);
        data[0] = READ_DEVICE;
        return [REPORT_ID, ...data.map((b) => b ^ 255)];
      }
      function parseReply(raw) {
        if (raw.length < 13 || raw[0] !== REPORT_ID || (raw[1] ^ 255) !== READ_DEVICE) return null;
        const data = raw.slice(2).map((b) => b ^ 255);
        const level = data[9];
        if (level === 0) return { offline: true };
        if (level > 100) return null;
        return { capacity: level, charging: data[10] === 1 };
      }
      async function readFrom(channel) {
        const dev = await session.acquire(channel.path);
        await session.sendFeatureReport(channel.path, dev, request());
        for (let i = 0; i < ANSWER_ATTEMPTS; i++) {
          await sleep(ANSWER_WAIT_MS);
          const reading = parseReply(await session.getFeatureReport(channel.path, dev, REPORT_ID, DATA_LENGTH + 1));
          if (reading && reading.offline) throw new Error("mouse is off");
          if (reading) return reading;
        }
        throw new Error("timeout waiting for battery response");
      }
      async function readBattery(logicalDevice) {
        let lastError = new Error("no command channel");
        for (const channel of channelsOf(logicalDevice)) {
          try {
            return await readFrom(channel);
          } catch (e) {
            lastError = e;
            if (/is off$/.test(e.message)) break;
          }
        }
        throw lastError;
      }
      module.exports = { id: "mchose-mouse", matches, readBattery, request, parseReply };
    }
  });

  // battery-hub/drivers/sinowealth.js
  var require_sinowealth = __commonJS({
    "battery-hub/drivers/sinowealth.js"(exports, module) {
      var session = require_session();
      var GLORIOUS = 9610;
      var GLORIOUS_MODELS = [
        [8209, 8226],
        [8211, 8228],
        [8210, 8227],
        [8212, 8229],
        [8219, 8245],
        [8220, 8246],
        [8217, 8243],
        [8218, 8244],
        [8221, 8249],
        [8216, 8241],
        [8213, 8231],
        [8215, 8233]
      ];
      var LAYOUT_VENDORS = /* @__PURE__ */ new Set([
        14142,
        14256,
        8227
        /* MCHOSE A5 2.4G */
      ]);
      var LENGTH = 65;
      var ANSWER_ATTEMPTS = 6;
      var ANSWER_WAIT_MS = 50;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var isWired = (d) => d.vendorId === GLORIOUS && GLORIOUS_MODELS.some(([wired]) => wired === d.productId);
      var isGlorious = (d) => d.vendorId === GLORIOUS && GLORIOUS_MODELS.some((pair) => pair.includes(d.productId));
      var hasLayout = (d) => d.channels.some((c) => c.usagePage === 65440) && d.channels.some((c) => c.usagePage === 65535);
      var FFFF_ONLY_VENDORS = /* @__PURE__ */ new Set([13991]);
      var FFFF_ONLY_PRODUCTS = /* @__PURE__ */ new Set(["373e:0047"]);
      var ffffOnly = (d) => FFFF_ONLY_VENDORS.has(d.vendorId) || FFFF_ONLY_PRODUCTS.has(`${(d.vendorId || 0).toString(16)}:${(d.productId || 0).toString(16).padStart(4, "0")}`);
      var channelsOf = (d) => {
        const main = d.channels.filter((c) => c.usagePage === 65535 || isGlorious(d) && c.interface === 2).sort((a, b) => (b.interface === 2) - (a.interface === 2));
        if (!FFFF_ONLY_PRODUCTS.has(`${(d.vendorId || 0).toString(16)}:${(d.productId || 0).toString(16).padStart(4, "0")}`)) return main;
        const others = d.channels.filter((c) => c.usagePage >= 65280 && !main.includes(c)).sort((a, b) => (b.usage === 1) - (a.usage === 1));
        return [...main, ...others];
      };
      function matches(logicalDevice) {
        if (isGlorious(logicalDevice)) return channelsOf(logicalDevice).length > 0;
        if (ffffOnly(logicalDevice)) return logicalDevice.channels.some((c) => c.usagePage === 65535);
        return LAYOUT_VENDORS.has(logicalDevice.vendorId) && hasLayout(logicalDevice);
      }
      function request() {
        const r = new Array(LENGTH).fill(0);
        r[3] = 2;
        r[4] = 2;
        r[6] = 131;
        return r;
      }
      var WLMOUSE = 13991;
      var MCHOSE = 8227;
      function parseReply(raw, wired, vendorId) {
        if (raw.length < 9 || raw[6] !== 131) return null;
        if (raw[1] === 164) return { offline: true };
        const mchose = vendorId === MCHOSE && raw[8] >= 1 && raw[8] <= 100;
        if (raw[1] !== 161 && !(raw[1] === 162 && vendorId === WLMOUSE) && !mchose) return null;
        return { capacity: Math.min(100, Math.max(1, raw[8])), charging: raw[7] === 1 || wired && raw[8] < 100 };
      }
      async function readFrom(channel, wired, vendorId) {
        const dev = await session.acquire(channel.path);
        await session.sendFeatureReport(channel.path, dev, request());
        for (let i = 0; i < ANSWER_ATTEMPTS; i++) {
          await sleep(ANSWER_WAIT_MS);
          const reading = parseReply(await session.getFeatureReport(channel.path, dev, 0, LENGTH), wired, vendorId);
          if (reading && reading.offline) throw new Error("mouse is off");
          if (reading) return reading;
        }
        throw new Error("timeout waiting for battery response");
      }
      async function readBattery(logicalDevice) {
        let lastError = new Error("no command channel");
        for (const channel of channelsOf(logicalDevice)) {
          try {
            return await readFrom(channel, isWired(logicalDevice), logicalDevice.vendorId);
          } catch (e) {
            lastError = e;
            if (/is off$/.test(e.message)) break;
          }
        }
        throw lastError;
      }
      module.exports = { id: "sinowealth", matches, readBattery, request, parseReply, channelsOf, GLORIOUS, GLORIOUS_MODELS };
    }
  });

  // battery-hub/drivers/beken.js
  var require_beken = __commonJS({
    "battery-hub/drivers/beken.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var session = require_session();
      var VENDOR = 7511;
      var RECEIVER = 64096;
      var RECEIVER_R1 = 64097;
      var RECEIVER_8K = 64101;
      var PRODUCTS = /* @__PURE__ */ new Set([RECEIVER, RECEIVER_R1, 64085, RECEIVER_8K, 8213, 8492]);
      var LISTEN_MS = 5e3;
      var READ_SLICE_MS = 100;
      var QUEUED_MAX_AGE_MS = 2 * 60 * 1e3;
      var lastReadAt = /* @__PURE__ */ new Map();
      var G3_PRO_MODEL = 14;
      var TENS_MODEL = 16;
      var FURY_MODEL = 0;
      var FURY_TIERS = /* @__PURE__ */ new Set([19, 51, 115, 243, 23, 55, 119, 247]);
      var SCRIPT = path.join(__dirname, "..", "listen-input.ps1");
      var isVendorChannel = (c) => c.usagePage !== 1 && c.usagePage !== 12;
      function matches(logicalDevice) {
        return logicalDevice.vendorId === VENDOR && PRODUCTS.has(logicalDevice.productId) && logicalDevice.channels.some(isVendorChannel);
      }
      function parseFrame(f, productId = RECEIVER) {
        if (!f || f.length < 5 || f[0] !== 3) return null;
        if (f[1] === FURY_MODEL && f[2] === 64 && FURY_TIERS.has(f[3])) {
          return { capacity: { 1: 25, 3: 50, 7: 75 }[f[3] >> 4] || 100, charging: false };
        }
        if (f[2] !== 64 && f[2] !== 65 || f[4] > 100) return null;
        let level = f[4];
        if ((productId === RECEIVER || productId === RECEIVER_R1) && f[1] === TENS_MODEL && level <= 10) level *= 10;
        if (productId === RECEIVER_8K && f[3] === 2) return { capacity: 100, charging: false };
        if (level < 1) return null;
        return { capacity: level, charging: f[3] === 3 };
      }
      function pick(frames, { allowLoneFull = false } = {}) {
        for (let i = 1; i < frames.length; i++) {
          if (frames[i].capacity === frames[i - 1].capacity && frames[i].charging === frames[i - 1].charging) return frames[i];
        }
        const last = frames[frames.length - 1];
        if (!last || !allowLoneFull && frames.length === 1 && last.capacity === 100 && !last.charging) return null;
        return last;
      }
      async function listen(channel, productId) {
        const dev = await session.acquire(channel.path);
        const queued = (await session.readQueued(channel.path, dev)).map((f) => parseFrame(f, productId)).filter(Boolean);
        const prev = lastReadAt.get(channel.path);
        const stale = prev !== void 0 && Date.now() - prev > QUEUED_MAX_AGE_MS;
        lastReadAt.set(channel.path, Date.now());
        if (queued.length && !stale) return queued[queued.length - 1];
        const frames = [];
        const deadline = Date.now() + LISTEN_MS;
        while (Date.now() < deadline) {
          const raw = await session.read(channel.path, dev, READ_SLICE_MS);
          const reading = parseFrame(raw, productId);
          if (!reading) continue;
          if (raw[1] === G3_PRO_MODEL) return reading;
          frames.push(reading);
          const confirmed = pick(frames);
          if (confirmed && frames.length > 1) return confirmed;
        }
        return pick(frames);
      }
      function listenReadOnly(channel, productId) {
        return new Promise((resolve) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channel.path, String(LISTEN_MS)],
            { windowsHide: true, timeout: LISTEN_MS + 4e3 },
            (err, stdout) => {
              const parsed = String(stdout || "").split(/\r?\n/).filter(Boolean).map((l) => Array.from(Buffer.from(l.trim(), "hex"))).map((raw) => ({ raw, reading: parseFrame(raw, productId) })).filter((x) => x.reading);
              const allowLoneFull = parsed.some((x) => x.raw[1] === G3_PRO_MODEL);
              resolve(pick(parsed.map((x) => x.reading), { allowLoneFull }));
            }
          );
        });
      }
      async function readBattery(logicalDevice) {
        let lastError = null;
        const statusChannels = logicalDevice.channels.filter((c) => c.usagePage === 10);
        const channels = statusChannels.length ? statusChannels : logicalDevice.channels.filter(isVendorChannel);
        for (const channel of channels) {
          let err = null;
          try {
            const reading = await listen(channel, logicalDevice.productId);
            if (reading) return reading;
          } catch (e) {
            err = e;
            if (/could not read/i.test(e.message)) {
              try {
                const reading = await listen(channel, logicalDevice.productId);
                if (reading) return reading;
                err = null;
              } catch (retryErr) {
                err = retryErr;
              }
            }
          }
          if (err) {
            lastError = err;
            if (/could not read|cannot open/i.test(err.message)) {
              const reading = await listenReadOnly(channel, logicalDevice.productId);
              if (reading) return reading;
            }
          }
        }
        if (lastError && !/timeout|could not read|cannot open/i.test(lastError.message)) throw lastError;
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "beken", matches, readBattery, parseFrame, pick };
    }
  });

  // battery-hub/drivers/bitmouse.js
  var require_bitmouse = __commonJS({
    "battery-hub/drivers/bitmouse.js"(exports, module) {
      var session = require_session();
      var ATK = 14139;
      var PAGE = 65285;
      var REPORT_ID = 8;
      var LENGTH = 63;
      var TARGET_MOUSE = 1;
      var CMD_LEVEL = 7;
      var CMD_CHARGING = 15;
      var REPLY_MS = 800;
      var READ_SLICE_MS = 50;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === PAGE && c.usage === 1);
      function matches(logicalDevice) {
        return logicalDevice.vendorId === ATK && !!channelOf(logicalDevice);
      }
      function request(command) {
        const data = new Array(LENGTH).fill(0);
        data[1] = 114;
        data[2] = 2;
        data[4] = TARGET_MOUSE;
        data[5] = command;
        data[6] = 1;
        data[0] = data.slice(1).reduce((sum, b) => sum + b, 0) & 255;
        return [REPORT_ID, ...data];
      }
      function parseReply(frame, command) {
        if (frame.length < 8 || frame[5] !== command || frame[2] === 255 || frame[2] === 2) return null;
        return frame[7];
      }
      async function ask(channel, dev, command) {
        await session.readQueued(channel.path, dev);
        await session.write(channel.path, dev, request(command));
        const deadline = Date.now() + REPLY_MS;
        while (Date.now() < deadline) {
          const value = parseReply(await session.read(channel.path, dev, READ_SLICE_MS), command);
          if (value !== null) return value;
        }
        throw new Error("timeout waiting for battery response");
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        let level;
        try {
          level = await ask(channel, dev, CMD_LEVEL);
        } catch (e) {
          if (/^timeout/.test(e.message)) throw new Error("mouse is not answering");
          throw e;
        }
        if (level === 0 || level > 100) throw new Error("mouse is off");
        const charging = await ask(channel, dev, CMD_CHARGING).then((v) => v === 1, () => null);
        return { capacity: level, charging };
      }
      module.exports = { id: "bitmouse", matches, readBattery, request, parseReply };
    }
  });

  // battery-hub/drivers/yjx.js
  var require_yjx = __commonJS({
    "battery-hub/drivers/yjx.js"(exports, module) {
      var { exchange, pad } = require_exchange();
      var VENDORS = /* @__PURE__ */ new Set([43172, 43173, 43174, 9370]);
      var REQUEST = pad([0, 85, 48, 165, 11, 46, 1, 1, 1], 65);
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65281 && c.usage === 16);
      var MCHOSE_G3V2 = /* @__PURE__ */ new Set([16965, 16780]);
      var isG3v2 = (d) => d.vendorId === 14391 && MCHOSE_G3V2.has(d.productId);
      function isG3a(logicalDevice) {
        const { vendorId, product, manufacturer } = logicalDevice;
        const mchose = vendorId === 14391 || vendorId === 43172 || vendorId === 43173 || /mchose|迈从/i.test(manufacturer + " " + product);
        return mchose && /\bg3\s*a\b/i.test(product);
      }
      var VGN_YJX = /* @__PURE__ */ new Set([4097, 6657, 4099, 6659, 4106, 6665, 4107, 6666, 4119, 6676, 4121, 6678]);
      var isVgnYjx = (d) => d.vendorId === 14621 && VGN_YJX.has(d.productId) || d.vendorId === 14391 && d.productId === 16450;
      var VGN_REQUEST = pad([0, 85, 48], 65);
      function matches(logicalDevice) {
        return (VENDORS.has(logicalDevice.vendorId) || isG3a(logicalDevice) || isG3v2(logicalDevice) || isVgnYjx(logicalDevice)) && !!channelOf(logicalDevice);
      }
      function parseStatus(f) {
        if (f.length < 9 || f[0] !== 170 || f[1] !== 237 || f[8] !== 1 && f[8] !== 2) return null;
        return f[8] === 2;
      }
      function parseReply(f) {
        if (f.length < 10 || f[0] !== 170 && f[0] !== 240 || f[1] !== 48) return null;
        if (f[8] === 0 || f[8] > 100) return { offline: true };
        return { capacity: f[8], charging: f[9] === 1 };
      }
      var F0_REQUEST = pad([240, 48, 1], 64);
      var f0Paths = /* @__PURE__ */ new Set();
      var trimmed = (request) => request.slice(0, request.length - [...request].reverse().findIndex((b) => b !== 0));
      var refused = (e) => /cannot write/i.test(e.message);
      function ask(channel, request) {
        if (f0Paths.has(channel.path)) return exchange(channel, F0_REQUEST, parseReply);
        return exchange(channel, request, parseReply).catch((e) => {
          if (!refused(e)) throw e;
          return exchange(channel, F0_REQUEST, parseReply).then((reading) => {
            f0Paths.add(channel.path);
            return reading;
          }, (f0Error) => {
            if (!refused(f0Error)) {
              f0Paths.add(channel.path);
              throw f0Error;
            }
            return exchange(channel, trimmed(request), parseReply);
          });
        });
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        let reading;
        try {
          if (isG3a(logicalDevice) || isG3v2(logicalDevice)) {
            const online = await exchange(channel, pad([0, 85, 237], 65), parseStatus).catch((e) => {
              if (/^timeout/.test(e.message)) return null;
              throw e;
            });
            if (online === false) throw new Error("mouse is off");
          }
          reading = await ask(channel, REQUEST).catch((e) => {
            if (!/^timeout/.test(e.message) || !isVgnYjx(logicalDevice)) throw e;
            return ask(channel, VGN_REQUEST);
          });
        } catch (e) {
          if (/^timeout/.test(e.message)) throw new Error("mouse is not answering");
          throw e;
        }
        if (reading.offline) throw new Error("mouse is off");
        return reading;
      }
      module.exports = { id: "yjx", matches, readBattery, parseReply, parseStatus, REQUEST, F0_REQUEST, trimmed };
    }
  });

  // battery-hub/drivers/cherry.js
  var require_cherry = __commonJS({
    "battery-hub/drivers/cherry.js"(exports, module) {
      var { exchange, pad } = require_exchange();
      var CHERRY = 1130;
      var WIRED_PRODUCTS = /* @__PURE__ */ new Set([322]);
      var PRODUCTS = /* @__PURE__ */ new Set([322, 324]);
      var ONLINE_REQUEST = pad([4, 170, 0, 170], 64);
      var BATTERY_9A_REQUEST = pad([4, 160, 0, 154, 6], 64);
      var BATTERY_1A_REQUEST = pad([4, 32, 0, 26, 6], 64);
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65308 && c.usage === 146);
      function matches(logicalDevice) {
        return logicalDevice.vendorId === CHERRY && PRODUCTS.has(logicalDevice.productId) && !!channelOf(logicalDevice);
      }
      function parseOnline(f) {
        if (f.length < 9 || f[0] !== 4 || f[3] !== 170) return null;
        if (f[7] === 255 || f[7] === 254) return { unsupported: true };
        return { online: f[7] === 0 && f[8] === 255 };
      }
      function parseBattery(cmd) {
        return (f) => {
          if (f.length < 10 || f[0] !== 4 || f[3] !== cmd) return null;
          if (f[7] === 255 || f[7] === 254) return { unsupported: true };
          if (f[7] !== 0 || f[8] === 0 || f[8] > 100) return { offline: true };
          return { capacity: f[8], charging: f[9] === 1 };
        };
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        if (!WIRED_PRODUCTS.has(logicalDevice.productId)) {
          try {
            const link = await exchange(channel, ONLINE_REQUEST, parseOnline, 1500);
            if (!link.unsupported && !link.online) throw new Error("keyboard is off");
          } catch (e) {
            if (e.message === "keyboard is off") throw e;
          }
        }
        let reading;
        try {
          reading = await exchange(channel, BATTERY_9A_REQUEST, parseBattery(154), 2e3);
          if (reading.unsupported) {
            reading = await exchange(channel, BATTERY_1A_REQUEST, parseBattery(26), 2e3);
          }
        } catch (e) {
          if (/^timeout/.test(e.message)) throw new Error("keyboard is not answering");
          throw e;
        }
        if (reading.unsupported || reading.offline) throw new Error("keyboard is off");
        return reading;
      }
      module.exports = {
        id: "cherry",
        matches,
        readBattery,
        parseOnline,
        parseBattery,
        ONLINE_REQUEST,
        BATTERY_9A_REQUEST,
        BATTERY_1A_REQUEST
      };
    }
  });

  // battery-hub/drivers/akko.js
  var require_akko = __commonJS({
    "battery-hub/drivers/akko.js"(exports, module) {
      var { exchange, pad } = require_exchange();
      var REQUEST = pad([4, 0, 0, 26, 6], 8);
      var REQUEST_SUMMED = pad([4, 32, 0, 26, 6], 8);
      var REQUEST_SHORT = pad([4, 28, 0, 26, 2], 8);
      var TELINK = 12815;
      var CHERRY = 1130;
      var REQUEST_CHERRY = pad([4, 114, 0, 26, 3, 0, 0, 85], 8);
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65308 && c.usage === 146);
      var BURST = 12;
      var BURST_STEP_MS = 150;
      var timing = { gapMs: 2600 };
      var isKeyboard = (d) => /keyboard|kbd/i.test(d.product || "");
      function matches(logicalDevice) {
        return !!channelOf(logicalDevice);
      }
      function parseReply(f) {
        if (f.length < 10 || f[0] !== 4 || f[3] !== 26) return null;
        if (f[7] === 255 || f[7] === 254) return { refused: true };
        if (f[8] > 100) return null;
        if (f[8] === 0) return { offline: true };
        return { capacity: f[8], charging: f[9] === 1 };
      }
      async function keyboardBursts(channel) {
        for (let round = 0; round < 2; round++) {
          if (round > 0) await new Promise((r) => setTimeout(r, timing.gapMs));
          for (let i = 0; i < BURST; i++) {
            try {
              const r = await exchange(channel, REQUEST, parseReply, BURST_STEP_MS);
              if (!r.refused) return r;
            } catch (e) {
              if (!/^timeout/.test(e.message)) throw e;
            }
          }
        }
        throw new Error("timeout waiting for battery response");
      }
      async function mouseRead(channel, d) {
        const forms = d.vendorId === CHERRY ? [REQUEST_CHERRY, REQUEST_SUMMED] : d.vendorId === TELINK ? [REQUEST, REQUEST_SUMMED, REQUEST_SHORT] : [REQUEST, REQUEST_SUMMED];
        let off = null;
        for (const request of forms) {
          let r;
          try {
            r = await exchange(channel, request, parseReply, 2e3);
          } catch (e) {
            if (/^timeout/.test(e.message)) continue;
            throw e;
          }
          if (r.capacity) return r;
          if (r.offline) {
            off = r;
            if (d.vendorId !== TELINK) break;
          }
        }
        if (off) return off;
        throw new Error("timeout waiting for battery response");
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        const kind = isKeyboard(logicalDevice) ? "keyboard" : "mouse";
        let reading;
        try {
          if (kind === "keyboard") reading = await keyboardBursts(channel);
          else {
            reading = await mouseRead(channel, logicalDevice);
          }
        } catch (e) {
          if (/^timeout/.test(e.message)) throw new Error(`${kind} is not answering`);
          throw e;
        }
        if (reading.offline) throw new Error(`${kind} is off`);
        return reading;
      }
      module.exports = { id: "akko", matches, readBattery, parseReply, isKeyboard, timing, BURST, REQUEST, REQUEST_SUMMED, REQUEST_SHORT, REQUEST_CHERRY };
    }
  });

  // battery-hub/drivers/glorious-v2.js
  var require_glorious_v2 = __commonJS({
    "battery-hub/drivers/glorious-v2.js"(exports, module) {
      var session = require_session();
      var VENDOR = 2362;
      var PRODUCTS = /* @__PURE__ */ new Set([33325, 33357, 33389, 33322, 33354, 33386]);
      var LISTEN_MS = 1500;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65280 && c.usage === 65280);
      function matches(d) {
        return d.vendorId === VENDOR && PRODUCTS.has(d.productId) && !!channelOf(d);
      }
      function parsePush(f) {
        if (!f || f.length < 4 || f[0] !== 6 || f[1] !== 251 || f[2] > 100) return null;
        return { capacity: f[2], charging: f[3] !== 0 };
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no battery channel");
        const dev = await session.acquire(channel.path);
        const queued = (await session.readQueued(channel.path, dev)).map(parsePush).filter(Boolean);
        if (queued.length) return queued[queued.length - 1];
        const deadline = Date.now() + LISTEN_MS;
        while (Date.now() < deadline) {
          const reading = parsePush(await session.read(channel.path, dev, 100));
          if (reading) return reading;
        }
        throw new Error("waiting for the mouse to send its level");
      }
      module.exports = { id: "glorious-v2", matches, readBattery, parsePush };
    }
  });

  // battery-hub/drivers/gearhub.js
  var require_gearhub = __commonJS({
    "battery-hub/drivers/gearhub.js"(exports, module) {
      var session = require_session();
      var VENDOR = 12625;
      var REQUEST = [0, 247, 0, 0, 0, 0, 0, 0, 8].concat(new Array(56).fill(0));
      var OTHER_DONGLES = /* @__PURE__ */ new Set([
        "0db0:197e",
        "0db0:8e9a",
        "145f:0376",
        "145f:038d",
        "25aa:2008",
        "25aa:4008",
        "25aa:4018",
        "342d:e3e0",
        "342d:e3e1",
        "342d:e3e2",
        "342d:e3e6",
        "342d:e3e7",
        "342d:e3e8",
        "342d:e3f5",
        "342d:e3f6",
        "342d:e3f7",
        "342d:e3fb",
        "342d:e3fc",
        "342d:e3fd",
        "347a:a302",
        "347a:a305",
        "379a:1804",
        "379a:1807",
        "38a9:0002",
        "374a:a205",
        "374a:a217",
        "374a:a220",
        "374a:a223",
        "374a:a226",
        "374a:a229",
        "374a:a234",
        "374a:a237",
        "374a:a251",
        "374a:a263",
        "374a:a268",
        "374a:a311",
        "374a:a314",
        "374a:a319",
        "374a:a322",
        "374a:a329",
        "391d:1a04",
        "391d:1a08",
        "391d:1a0e",
        "391d:1a13",
        "391d:1a25",
        "391d:1a2b",
        "391d:1a41",
        "391d:1a4e",
        "391d:2a05",
        "391d:2a07",
        "391d:2a0f"
      ]);
      var idOf = (d) => `${(d.vendorId || 0).toString(16).padStart(4, "0")}:${(d.productId || 0).toString(16).padStart(4, "0")}`;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65535 && c.usage === 2);
      var hasLayout = (d) => d.channels.some((c) => c.usagePage === 65535 && c.usage === 1) && !!channelOf(d);
      function matches(d) {
        if (OTHER_DONGLES.has(idOf(d))) return !!channelOf(d);
        return d.vendorId === VENDOR && hasLayout(d);
      }
      function parseReply(f, kind) {
        if (f.length < 6 || f[1] === 247 || f.slice(1, 6).every((b) => b === 0)) return null;
        const paired = f[7] === 1 ? "keyboard" : f[7] === 2 ? "mouse" : kind;
        const [level, link] = paired === "keyboard" ? [f[2], f[4]] : [f[3], f[5]];
        if (link !== 0) return { offline: true };
        if (level < 1 || level > 100) return null;
        return { capacity: level };
      }
      var kindOf = (d) => /keyboard|kb\b/i.test(`${d.product || ""}`) ? "keyboard" : "mouse";
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        for (let attempt = 0; attempt < 5; attempt++) {
          await session.sendFeatureReport(channel.path, dev, REQUEST);
          await sleep(15);
          const reading = parseReply(await session.getFeatureReport(channel.path, dev, 0, 65), kindOf(d));
          if (reading && reading.offline) throw new Error("mouse is off");
          if (reading) return reading;
          await sleep(40);
        }
        throw new Error("receiver is not answering");
      }
      module.exports = { id: "gearhub", matches, readBattery, parseReply, REQUEST };
    }
  });

  // battery-hub/drivers/bytech.js
  var require_bytech = __commonJS({
    "battery-hub/drivers/bytech.js"(exports, module) {
      var session = require_session();
      var VENDOR = 14126;
      var MCHOSE_PIX = 16868;
      var MCHOSE_PIDS = /* @__PURE__ */ new Set([4097, 4099, 4612]);
      var REQUEST = [3, 34, 80, 0, 2, 79, 129].concat(new Array(57).fill(0));
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65280 && c.usage === 1);
      function matches(d) {
        if (d.vendorId === MCHOSE_PIX) return MCHOSE_PIDS.has(d.productId) && !!channelOf(d);
        return d.vendorId === VENDOR && !!channelOf(d) && d.channels.some((c) => c.usagePage === 65286);
      }
      function parseReply(f) {
        if (f.length < 7 || f[0] !== 3 || f[4] !== 2) return null;
        const level = f[6] & 127;
        if (level < 1 || level > 100) return null;
        return { capacity: level, charging: (f[6] & 128) !== 0 && level < 100 };
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        await session.sendFeatureReport(channel.path, dev, REQUEST);
        for (const wait of [20, 40, 40, 40, 40, 300, 300, 300]) {
          await sleep(wait);
          const reading = parseReply(await session.getFeatureReport(channel.path, dev, 3, 64));
          if (reading) return reading;
        }
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "bytech", matches, readBattery, parseReply, REQUEST };
    }
  });

  // battery-hub/drivers/msi-gm41.js
  var require_msi_gm41 = __commonJS({
    "battery-hub/drivers/msi-gm41.js"(exports, module) {
      var session = require_session();
      var VENDOR = 3504;
      var RECEIVER = 3404;
      var CABLE = 3403;
      var TIMEOUT_MS = 4e3;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65296 && c.usage === 6);
      function matches(d) {
        return d.vendorId === VENDOR && (d.productId === RECEIVER || d.productId === CABLE) && !!channelOf(d);
      }
      function parseFrame(f, productId) {
        const o = f[0] === 160 ? 0 : f[1] === 160 ? 1 : -1;
        if (o < 0 || f.length < o + 4) return null;
        const raw = f[o + 1] | f[o + 2] << 8;
        const capacity = Math.min(100, Math.max(1, Math.trunc((raw - 1693) / 3.14)));
        return { capacity, charging: productId === CABLE || f[o + 3] > 0 };
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no status channel");
        const dev = await session.acquire(channel.path);
        const parse = (f) => parseFrame(f, d.productId);
        const queued = (await session.readQueued(channel.path, dev)).map(parse).filter(Boolean);
        if (queued.length) return queued[queued.length - 1];
        const deadline = Date.now() + TIMEOUT_MS;
        while (Date.now() < deadline) {
          const reading = parse(await session.read(channel.path, dev, 100));
          if (reading) return reading;
        }
        throw new Error("waiting for the mouse to send its level");
      }
      module.exports = { id: "msi-gm41", matches, readBattery, parseFrame };
    }
  });

  // battery-hub/drivers/darmoshark.js
  var require_darmoshark = __commonJS({
    "battery-hub/drivers/darmoshark.js"(exports, module) {
      var session = require_session();
      var VENDOR = 9354;
      var PRODUCTS = /* @__PURE__ */ new Set([65296, 65298, 65304, 65328, 65329]);
      var RECEIVERS = /* @__PURE__ */ new Set([65328, 65329]);
      var LENGTH = 21;
      var frame = (command) => [81, command].concat(new Array(LENGTH - 2).fill(0));
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 140 && c.usage === 1);
      function matches(d) {
        return d.vendorId === VENDOR && PRODUCTS.has(d.productId) && !!channelOf(d);
      }
      function parseReply(f) {
        if (f.length < 12 || f[0] !== 81 || f[1] !== 6 || f[2] !== 1) return null;
        return f[11] >= 1 && f[11] <= 100 ? { capacity: f[11] } : null;
      }
      async function ask(channel, dev, command) {
        await session.sendFeatureReport(channel.path, dev, frame(command));
        await sleep(80);
        return session.getFeatureReport(channel.path, dev, 81, LENGTH);
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        if (RECEIVERS.has(d.productId)) await ask(channel, dev, 3);
        for (let attempt = 0; attempt < 3; attempt++) {
          const reading = parseReply(await ask(channel, dev, 6));
          if (reading) return reading;
        }
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "darmoshark", matches, readBattery, parseReply };
    }
  });

  // battery-hub/drivers/zowie.js
  var require_zowie = __commonJS({
    "battery-hub/drivers/zowie.js"(exports, module) {
      var session = require_session();
      var VENDOR = 1189;
      var RECEIVER = 32778;
      var CABLE = 32781;
      var LENGTH = 16;
      var REQUEST = [8, 180, 21].concat(new Array(LENGTH - 3).fill(0));
      var CHARGING_MV = 4250;
      var CURVE = [[3500, 0], [3680, 10], [3760, 25], [3890, 50], [4e3, 75], [4200, 100]];
      var TIMEOUT_MS = 1500;
      var commandChannel = (d) => d.channels.find((c) => c.usagePage === 65283);
      var replyChannel = (d) => d.channels.find((c) => c.usagePage === 65284);
      function matches(d) {
        return d.vendorId === VENDOR && (d.productId === RECEIVER || d.productId === CABLE) && !!commandChannel(d) && !!replyChannel(d);
      }
      function percentOf(mv) {
        if (mv <= CURVE[0][0]) return 0;
        for (let i = 1; i < CURVE.length; i++) {
          const [v1, p1] = CURVE[i];
          if (mv <= v1) {
            const [v0, p0] = CURVE[i - 1];
            return Math.round(p0 + (p1 - p0) * (mv - v0) / (v1 - v0));
          }
        }
        return 100;
      }
      function millivoltsOf(f) {
        if (f.length < 5 || f[0] !== 9 || f[1] === 230 || f[4] !== 200) return null;
        return (f[1] * 256 + f[2]) * 10;
      }
      function readingOf(mv, onCable) {
        if (mv === 0) throw new Error("mouse is off");
        return { capacity: percentOf(mv), charging: onCable || mv >= CHARGING_MV };
      }
      async function readBattery(d) {
        const command = commandChannel(d);
        const reply = replyChannel(d);
        if (!command || !reply) throw new Error("no command channel");
        const out = await session.acquire(command.path);
        const inp = await session.acquire(reply.path);
        await session.readQueued(reply.path, inp);
        await session.write(command.path, out, REQUEST);
        const deadline = Date.now() + TIMEOUT_MS;
        while (Date.now() < deadline) {
          const frame = await session.read(reply.path, inp, Math.max(1, deadline - Date.now()));
          if (frame.length === 0) break;
          const mv = millivoltsOf(frame);
          if (mv != null) return readingOf(mv, d.productId === CABLE);
        }
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "zowie", matches, readBattery, percentOf, millivoltsOf };
    }
  });

  // battery-hub/drivers/turtle-beach.js
  var require_turtle_beach = __commonJS({
    "battery-hub/drivers/turtle-beach.js"(exports, module) {
      var session = require_session();
      var VENDOR = 4341;
      var RECEIVERS = /* @__PURE__ */ new Set([20484, 20498]);
      var CABLES = /* @__PURE__ */ new Set([20482, 20496]);
      var NAMES = { 20484: "Turtle Beach Burst II Air", 20482: "Turtle Beach Burst II Air", 20498: "Turtle Beach Pure Air", 20496: "Turtle Beach Pure Air" };
      var LENGTH = 64;
      var BUSY = [192, 2];
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65280 && c.usage === 1);
      function matches(d) {
        return d.vendorId === VENDOR && (RECEIVERS.has(d.productId) || CABLES.has(d.productId)) && !!channelOf(d);
      }
      function packet(command, payload, target) {
        const bytes = new Array(LENGTH).fill(0);
        bytes[0] = 3;
        bytes[2] = command;
        bytes[3] = payload.length;
        bytes[5] = target;
        payload.forEach((b, i) => {
          bytes[6 + i] = b;
        });
        bytes[1] = bytes.slice(2).reduce((a, b) => a + b & 255, 0);
        return bytes;
      }
      function bodyOf(reply, command) {
        if (reply.length < 5 || reply[0] !== 3 || reply[1] !== command || reply[2] !== 0 || reply.length < 5 + reply[3]) {
          throw new Error("mouse is not answering");
        }
        const body = reply.slice(5, 5 + reply[3]);
        if (body.length === 2 && body[0] === BUSY[0] && body[1] === BUSY[1]) throw new Error("mouse is not answering");
        return body;
      }
      function parseBattery(chunk) {
        if (chunk.length < 11 || chunk[0] !== 129) return null;
        const level = chunk[6];
        if (level > 100) return null;
        return { capacity: level, charging: chunk[8] !== 0 };
      }
      async function readBattery(d) {
        const channel = channelOf(d);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        const target = CABLES.has(d.productId) ? 0 : 1;
        const exchange = async (command, payload = []) => {
          await session.sendFeatureReport(channel.path, dev, packet(command, payload, target));
          await sleep(50);
          return bodyOf(await session.getFeatureReport(channel.path, dev, 3, LENGTH), command);
        };
        const work = async () => {
          const header = [64, 0, 0, 0, 0, 0, 0, 10, 0, 0];
          const answer = await exchange(130, header);
          if (answer.length < 9 || answer.slice(0, 9).some((b, i) => b !== header[i])) throw new Error("mouse is not answering");
          const reading = parseBattery(await exchange(130, [129].concat(new Array(57).fill(0))));
          if (!reading) throw new Error("mouse is not answering");
          return reading;
        };
        if (target === 0) return work();
        await exchange(128);
        try {
          return await work();
        } finally {
          await exchange(129).catch(() => {
          });
        }
      }
      module.exports = { id: "turtle-beach", matches, readBattery, packet, parseBattery, CABLES, NAMES };
    }
  });

  // battery-hub/drivers/atk-holtek.js
  var require_atk_holtek = __commonJS({
    "battery-hub/drivers/atk-holtek.js"(exports, module) {
      var session = require_session();
      var ATK = 14139;
      var PRODUCTS = /* @__PURE__ */ new Set([4336, 4337, 4472, 4111, 4112]);
      var GET_CONFIG = 130;
      var REPLY_MS = 1500;
      var READ_SLICE_MS = 100;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65296 && c.usage === 1);
      function matches(logicalDevice) {
        return logicalDevice.vendorId === ATK && PRODUCTS.has(logicalDevice.productId) && !!channelOf(logicalDevice);
      }
      var REQUEST = [0, GET_CONFIG, 0, 0, 0, 0, 0, 0, 0];
      function parseReply(f) {
        if (f.length < 9 || f[0] !== GET_CONFIG) return null;
        if (f.length >= 10 && f[9] === 0) return { offline: true };
        const level = f[8] & 127;
        if (level === 0 || level > 100) return { offline: true };
        return { capacity: level, charging: f[8] >= 128 };
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        await session.readQueued(channel.path, dev);
        await session.sendFeatureReport(channel.path, dev, REQUEST);
        const deadline = Date.now() + REPLY_MS;
        while (Date.now() < deadline) {
          const reading = parseReply(await session.read(channel.path, dev, READ_SLICE_MS));
          if (reading && reading.offline) throw new Error("mouse is off");
          if (reading) return reading;
        }
        throw new Error("mouse is not answering");
      }
      module.exports = { id: "atkHoltek", matches, readBattery, parseReply, REQUEST };
    }
  });

  // battery-hub/drivers/rog-omni.js
  var require_rog_omni = __commonJS({
    "battery-hub/drivers/rog-omni.js"(exports, module) {
      var { exchange, pad } = require_exchange();
      var ASUS = 2821;
      var OMNI = 6862;
      var MOUSE = { path: /mi_02&col03/i, request: pad([3, 18, 7], 64) };
      var KEYBOARD = { path: /mi_02&col02/i, request: pad([2, 18, 1], 64) };
      var ASLEEP = "asleep";
      function parseMouse(f) {
        if (f.length < 3 || f[0] !== 3) return null;
        if (f[1] === 255 && f[2] === 170) return ASLEEP;
        if (f.length < 11 || f[1] !== 18 || f[2] !== 7) return null;
        const charging = f[10] !== 0;
        if (f[5] > 100 || f[5] === 0 && !charging) return ASLEEP;
        return { capacity: f[5], charging };
      }
      function parseKeyboard(f) {
        if (f.length < 3 || f[0] !== 2) return null;
        if (f[1] === 255 && f[2] === 170) return ASLEEP;
        if (f.length < 10 || f[1] !== 18 || f[2] !== 1) return null;
        if (f[6] < 1 || f[6] > 100) return ASLEEP;
        return { capacity: f[6], charging: f[9] === 1 };
      }
      var vendorChannels = (d) => d.channels.filter((c) => c.usagePage >= 65280);
      function matches(d) {
        return d.vendorId === ASUS && d.productId === OMNI && vendorChannels(d).length > 0;
      }
      function candidates(d, slot) {
        const named = vendorChannels(d).filter((c) => slot.path.test(String(c.path || "")));
        return named.length ? named : vendorChannels(d);
      }
      async function ask(d, slot, parse) {
        let lastError = null;
        for (const channel of candidates(d, slot)) {
          try {
            return await exchange(channel, slot.request, parse, 1e3);
          } catch (e) {
            lastError = e;
          }
        }
        throw lastError || new Error("no command channel");
      }
      async function readBattery(d) {
        let answered = false;
        for (const [slot, parse] of [[MOUSE, parseMouse], [KEYBOARD, parseKeyboard]]) {
          try {
            const result = await ask(d, slot, parse);
            answered = true;
            if (result !== ASLEEP) return result;
          } catch (_) {
          }
        }
        throw new Error(answered ? "device is off" : "receiver is not answering");
      }
      module.exports = { id: "rog-omni", matches, readBattery, parseMouse, parseKeyboard, ASLEEP };
    }
  });

  // battery-hub/drivers/audeze.js
  var require_audeze = __commonJS({
    "battery-hub/drivers/audeze.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var { pad } = require_exchange();
      var PRODUCTS = /* @__PURE__ */ new Map([
        [13097, /* @__PURE__ */ new Set([19225, 19224, 19241, 19240, 19230, 19369])],
        [13552, /* @__PURE__ */ new Set([12816, 21264])],
        [4341, /* @__PURE__ */ new Set([8832, 8764, 8754, 8821, 8780, 8794, 8760, 8770])]
      ]);
      var REPORT_OUT = 6;
      var REPORT_SIZE = 62;
      var ROUTE_HEADSET = 128;
      var FRAGMENT_OFFSET = 3;
      var MARKER = 5;
      var TYPE_RESPONSE = 91;
      var TYPE_RESULT = 93;
      var CMD = [214, 12];
      var SCRIPT = path.join(__dirname, "..", "input-report.ps1");
      var SCRIPT_TIMEOUT_MS = 6e3;
      var COMMAND = { usagePage: 65299, usage: 1 };
      var preference = (c) => c.usagePage === COMMAND.usagePage && c.usage === COMMAND.usage ? 2 : Number(c.usagePage >= 65280);
      var candidates = (logicalDevice) => [...logicalDevice.channels].sort((a, b) => preference(b) - preference(a));
      function matches(logicalDevice) {
        const products = PRODUCTS.get(logicalDevice.vendorId);
        return !!products && products.has(logicalDevice.productId);
      }
      function buildRequest() {
        const body = [...CMD, 0];
        const message = [MARKER, 90, body.length, 0, ...body];
        return pad([REPORT_OUT, message.length, ROUTE_HEADSET, ...message], REPORT_SIZE);
      }
      function parseReports(reports) {
        const stream = [];
        for (const report of reports) {
          const length = report[1];
          if (length > 0) stream.push(...report.slice(FRAGMENT_OFFSET, FRAGMENT_OFFSET + length));
        }
        for (let i = 0; i + 4 <= stream.length; ) {
          if (stream[i] !== MARKER) {
            i += 1;
            continue;
          }
          const type = stream[i + 1];
          const size = stream[i + 2] | stream[i + 3] << 8;
          const body = stream.slice(i + 4, i + 4 + size);
          if (body[0] === CMD[0] && body[1] === CMD[1]) {
            if (type === TYPE_RESULT && body.length >= 5 && body[2] === 0) return { capacity: Math.min(body[4], 100), charging: null };
            if (type === TYPE_RESPONSE && body[2] !== 0) return { off: true };
          }
          i += 4 + size;
        }
        return null;
      }
      function exchange(channelPath) {
        const hex = buildRequest().map((b) => b.toString(16).padStart(2, "0")).join("");
        return new Promise((resolve, reject) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, hex, String(REPORT_SIZE), "7"],
            { windowsHide: true, timeout: SCRIPT_TIMEOUT_MS },
            (err, stdout) => {
              if (err) {
                reject(new Error("could not read device"));
                return;
              }
              resolve(stdout.split(/\r?\n/).filter(Boolean).map((line) => Array.from(Buffer.from(line.trim(), "hex"))));
            }
          );
        });
      }
      async function readBattery(logicalDevice) {
        let lastError = new Error("no command channel");
        for (const channel of candidates(logicalDevice)) {
          let reports;
          try {
            reports = await exchange(channel.path);
          } catch (e) {
            lastError = e;
            continue;
          }
          const reading = parseReports(reports);
          if (reading && !reading.off) return reading;
          throw new Error("headset is off");
        }
        throw lastError;
      }
      module.exports = { id: "audeze", matches, readBattery, buildRequest, parseReports, candidates };
    }
  });

  // battery-hub/drivers/logitech-f2.js
  var require_logitech_f2 = __commonJS({
    "battery-hub/drivers/logitech-f2.js"(exports, module) {
      var session = require_session();
      var PRODUCTS = /* @__PURE__ */ new Map([[1133, /* @__PURE__ */ new Set([2776])], [39046, /* @__PURE__ */ new Set([98])]]);
      var REPORT = 242;
      var SOFTWARE_ID = 11;
      var HEADER = [242, 1, 5, 30, 250, 130, 64, 206, 0, 0, 0, 32, 0, 0, 0, 0];
      var BATTERY_FEATURE = [1, 4];
      var REPLY_MS = 1e3;
      var READ_SLICE_MS = 100;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65283 && c.usage === 1) || null;
      function matches(logicalDevice) {
        const products = PRODUCTS.get(logicalDevice.vendorId);
        return !!products && products.has(logicalDevice.productId) && !!channelOf(logicalDevice);
      }
      var request = (index, fn, params = []) => [...HEADER, index, fn << 4 | SOFTWARE_ID, ...params];
      function replyTo(r, index, fn) {
        if (r.length < HEADER.length + 4 || r[0] !== REPORT || r[1] !== 0) return null;
        const m = r.slice(HEADER.length);
        const fnsw = fn << 4 | SOFTWARE_ID;
        if (m[0] === index && m[1] === fnsw) return { data: m.slice(2) };
        if (m[0] === 255 && m[1] === index && m[2] === fnsw) return { error: true };
        return null;
      }
      function parseBattery(data) {
        if (!data || !data.length || data[0] < 1 || data[0] > 100) return null;
        return { capacity: data[0], charging: data[2] === 1 || data[2] === 2 };
      }
      async function call(channel, dev, index, fn, params) {
        await session.readQueued(channel.path, dev);
        await session.write(channel.path, dev, request(index, fn, params));
        const deadline = Date.now() + REPLY_MS;
        while (Date.now() < deadline) {
          const reply = replyTo(await session.read(channel.path, dev, READ_SLICE_MS), index, fn);
          if (reply) return reply;
        }
        return null;
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        const dev = await session.acquire(channel.path);
        const feature = await call(channel, dev, 0, 0, BATTERY_FEATURE);
        if (!feature) throw new Error("headset is not answering");
        if (feature.error || !feature.data[0]) throw new Error("headset has no battery feature");
        const battery = await call(channel, dev, feature.data[0], 0, []);
        if (!battery || battery.error) throw new Error("headset is off");
        const reading = parseBattery(battery.data);
        if (!reading) throw new Error("headset is off");
        return reading;
      }
      module.exports = { id: "logitech-f2", matches, readBattery, request, replyTo, parseBattery };
    }
  });

  // battery-hub/drivers/pulse3d.js
  var require_pulse3d = __commonJS({
    "battery-hub/drivers/pulse3d.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var session = require_session();
      var PRODUCTS = /* @__PURE__ */ new Map([[1356, /* @__PURE__ */ new Set([3422])], [4794, /* @__PURE__ */ new Set([53, 80])]]);
      var STATUS = 176;
      var CHARGING = 128;
      var CONNECTED = 8;
      var REPORT_SIZE = 8;
      var SCRIPT = path.join(__dirname, "..", "get-input-report.ps1");
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 65281 && c.usage === 32) || null;
      function matches(logicalDevice) {
        const products = PRODUCTS.get(logicalDevice.vendorId);
        return !!products && products.has(logicalDevice.productId) && !!channelOf(logicalDevice);
      }
      function remember(last, f) {
        if (!f || f.length < REPORT_SIZE || f[0] !== STATUS) return last;
        const level = f[3];
        const connected = (f[4] & CONNECTED) !== 0;
        if (level === CHARGING) return { capacity: last && last.capacity, charging: true, connected };
        if (level > 100) return last;
        return { capacity: level, charging: false, connected };
      }
      function askOnce(channelPath) {
        return new Promise((resolve) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, String(STATUS), String(REPORT_SIZE)],
            { windowsHide: true, timeout: 6e3 },
            (err, stdout) => resolve(err ? null : Array.from(Buffer.from(String(stdout).trim(), "hex")))
          );
        });
      }
      var states = /* @__PURE__ */ new Map();
      var asked = /* @__PURE__ */ new Set();
      var handles = /* @__PURE__ */ new Map();
      function forgetOnNewHandle(channelPath, dev) {
        if (handles.get(channelPath) === dev) return;
        if (handles.has(channelPath)) {
          const state = states.get(channelPath);
          if (state) states.set(channelPath, __spreadProps(__spreadValues({}, state), { charging: false }));
          asked.delete(channelPath);
        }
        handles.set(channelPath, dev);
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no status channel");
        const dev = await session.acquire(channel.path);
        forgetOnNewHandle(channel.path, dev);
        let state = states.get(channel.path) || null;
        for (const f of await session.readQueued(channel.path, dev)) state = remember(state, f);
        if (!asked.has(channel.path)) {
          asked.add(channel.path);
          state = remember(state, await askOnce(channel.path));
        }
        if (state) states.set(channel.path, state);
        if (!state) throw new Error("waiting for headset update");
        if (!state.connected) throw new Error("headset is off");
        if (typeof state.capacity !== "number" || state.capacity < 1) throw new Error("waiting for headset update");
        return { capacity: state.capacity, charging: state.charging };
      }
      module.exports = { id: "pulse3d", matches, readBattery, remember };
    }
  });

  // battery-hub/drivers/razer.js
  var require_razer = __commonJS({
    "battery-hub/drivers/razer.js"(exports, module) {
      var session = require_session();
      var DEVICES = require_razer_devices();
      var RAZER = 5426;
      var REPORT_SIZE = 90;
      var REPORT_ID = 0;
      var CLASS_MISC = 7;
      var CMD_BATTERY = 128;
      var CMD_CHARGING = 132;
      var STATUS_NEW = 0;
      var STATUS_BUSY = 1;
      var STATUS_OK = 2;
      var STATUS_TIMEOUT = 4;
      var NO_DEVICE = /is (off|not answering)$/;
      var ANSWER_WAIT_MS = 40;
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var entry = (productId) => DEVICES.find(([pid]) => pid === productId) || null;
      function matches(logicalDevice) {
        return logicalDevice.vendorId === RAZER && !!entry(logicalDevice.productId);
      }
      function buildRequest(transactionId, commandId, commandClass = CLASS_MISC, dataSize = 2) {
        const report = new Array(REPORT_SIZE).fill(0);
        report[1] = transactionId;
        report[5] = dataSize;
        report[6] = commandClass;
        report[7] = commandId;
        for (let i = 2; i < 88; i++) report[88] ^= report[i];
        return report;
      }
      function parseReply(report, commandId, commandClass = CLASS_MISC) {
        if (report.length < REPORT_SIZE) return null;
        if (report[0] !== STATUS_OK || report[6] !== commandClass || report[7] !== commandId) return null;
        return report.slice(8, 88);
      }
      var MAX_SENDS = 5;
      var READS_PER_SEND = 10;
      var NEW_READS_BEFORE_RESEND = 3;
      var STATUS_FAILURE = 3;
      var STATUS_NOT_SUPPORTED = 5;
      var FINAL_STATUS = {
        6: "profile not supported",
        7: "target id not supported",
        8: "another app (Razer Synapse) has control",
        9: "not supported in this device mode",
        10: "broadcast",
        11: "unknown command"
      };
      var hex2 = (n) => n.toString(16).padStart(2, "0");
      async function ask(path, dev, transactionId, commandId, commandClass = CLASS_MISC, dataSize = 2) {
        let foreign = 0;
        let ours = false;
        let refused = false;
        let timeouts = 0;
        for (let send = 0; send < MAX_SENDS; send++) {
          await session.sendFeatureReport(path, dev, [REPORT_ID, ...buildRequest(transactionId, commandId, commandClass, dataSize)]);
          let fresh = 0;
          for (let i = 0; i < READS_PER_SEND; i++) {
            await sleep(ANSWER_WAIT_MS);
            const raw = await session.getFeatureReport(path, dev, REPORT_ID, REPORT_SIZE + 1);
            const report = raw.slice(1);
            const status = report[0];
            if (status === STATUS_BUSY) continue;
            if (status === STATUS_NEW) {
              if (++fresh >= NEW_READS_BEFORE_RESEND) break;
              continue;
            }
            if (report.length < REPORT_SIZE || report[6] !== commandClass || report[7] !== commandId) {
              foreign++;
              break;
            }
            ours = true;
            const args = parseReply(report, commandId, commandClass);
            if (args) return args;
            if (status === STATUS_TIMEOUT) {
              if (++timeouts >= 2) throw new Error("device is not answering");
              break;
            }
            if (status === STATUS_FAILURE) {
              refused = true;
              break;
            }
            if (status === STATUS_NOT_SUPPORTED) throw new Error("device does not support the battery request (status 05)");
            throw new Error(`device did not accept the request (status ${hex2(status)}${FINAL_STATUS[status] ? `, ${FINAL_STATUS[status]}` : ""})`);
          }
        }
        if (refused) throw new Error("device refused the request (status 03)");
        if (foreign && !ours) throw new Error("another app is using the device (Razer Synapse or Chroma)");
        throw new Error("timeout waiting for battery response");
      }
      var working = /* @__PURE__ */ new Map();
      var DOCKS = /* @__PURE__ */ new Set([164]);
      var CLASS_DEVICE = 0;
      var CMD_DOCKED = 191;
      var DOCKED_TTL_MS = 5 * 60 * 1e3;
      var docked = /* @__PURE__ */ new Map();
      function modelName(productId) {
        const known = DEVICES.find(([pid]) => pid === productId);
        if (!known) return null;
        return known[2].replace(/ (wireless|wired|receiver|dongle)$/, "").replace(/\b\w/g, (c) => c.toUpperCase());
      }
      function dockedModel(args) {
        if (!args || args.length < 4) return null;
        const productId = args[2] << 8 | args[3];
        if (!productId || productId === 65535) return null;
        return modelName(productId);
      }
      async function readDocked(logicalDevice, channel, transactionId) {
        const cached = docked.get(logicalDevice.id);
        if (cached && Date.now() - cached.at < DOCKED_TTL_MS) return cached.model;
        const dev = await session.acquire(channel.path);
        const model = await ask(channel.path, dev, transactionId, CMD_DOCKED, CLASS_DEVICE, 31).then(dockedModel, () => cached ? cached.model : null);
        docked.set(logicalDevice.id, { at: Date.now(), model });
        return model;
      }
      async function readFrom(channel, transactionId) {
        const dev = await session.acquire(channel.path);
        const level = await ask(channel.path, dev, transactionId, CMD_BATTERY);
        if (level[1] === 0) throw new Error("device is off");
        const charging = await ask(channel.path, dev, transactionId, CMD_CHARGING).then((a) => !!a[1], () => null);
        return { capacity: Math.round(level[1] * 100 / 255), charging };
      }
      var weight = (e) => NO_DEVICE.test(e.message) ? 3 : /^(device (did not accept|refused|does not support)|another app|timeout waiting)/.test(e.message) ? 2 : 1;
      var isMouse = (c) => c.usagePage === 1 && c.usage === 2;
      async function readBattery(logicalDevice) {
        const found = entry(logicalDevice.productId);
        if (!found) throw new Error("unsupported device");
        const known = logicalDevice.channels.find((c) => c.path === working.get(logicalDevice.id));
        const channels = known ? [known] : [...logicalDevice.channels].sort((a, b) => a.interface - b.interface || isMouse(b) - isMouse(a));
        let error = null;
        for (const channel of channels) {
          try {
            const reading = await readFrom(channel, found[1]);
            working.set(logicalDevice.id, channel.path);
            if (DOCKS.has(logicalDevice.productId)) {
              const model = await readDocked(logicalDevice, channel, found[1]).catch(() => null);
              if (model) reading.model = model;
            }
            return reading;
          } catch (e) {
            if (!error || weight(e) > weight(error)) error = e;
            if (NO_DEVICE.test(e.message)) break;
          }
        }
        working.delete(logicalDevice.id);
        throw error || new Error("no command channel");
      }
      module.exports = { id: "razer", matches, readBattery, buildRequest, parseReply, ask, dockedModel, modelName };
    }
  });

  // battery-hub/drivers/inzone.js
  var require_inzone = __commonJS({
    "battery-hub/drivers/inzone.js"(exports, module) {
      var exchange = require_exchange();
      var { pad } = exchange;
      var REPORT_ID = 2;
      var REQUEST_HEAD = [REPORT_ID, 12, 1, 0, 252, 8, 150, 195, 65, 4, 1];
      var REQUEST_LENGTH = 64;
      var BATTERY_EVENT = 4;
      var GET_ANSWER = 16;
      var REPLY_LENGTH = 20;
      var FIRST_TID = 16384;
      var SONY = 1356;
      var DONGLE = 3778;
      var REPLY_MS = 1e3;
      var ATTEMPTS = 2;
      var TIMEOUT = /^timeout/;
      var lowByte = (bytes) => bytes.reduce((a, b) => a + b, 0) & 255;
      function request(tid) {
        const body = [...REQUEST_HEAD, tid & 255, tid >> 8 & 255];
        return pad([...body, lowByte(body.slice(6))], REQUEST_LENGTH);
      }
      var level = (value) => value <= 100 ? value : null;
      function parseReply(frame, tid) {
        if (frame.length < REPLY_LENGTH || frame[0] !== REPORT_ID) return null;
        if (frame[9] !== BATTERY_EVENT || frame[10] !== GET_ANSWER) return null;
        if (frame[11] !== (tid & 255) || frame[12] !== (tid >> 8 & 255)) return null;
        if (frame[19] !== lowByte(frame.slice(5, 19))) return null;
        return { left: level(frame[14]), right: level(frame[16]), case: level(frame[18]) };
      }
      var tidNext = FIRST_TID;
      function nextTid() {
        const tid = tidNext;
        tidNext = tid >= 65535 ? 1 : tid + 1;
        return tid;
      }
      function _resetTid(value = FIRST_TID) {
        tidNext = value;
      }
      var HEADSETS = /* @__PURE__ */ new Set([3775, 4008]);
      function parseHeadset(frame, tid) {
        const len = frame[1];
        if (frame.length < 16 || frame[0] !== REPORT_ID || len + 1 >= frame.length) return null;
        if (frame[9] !== BATTERY_EVENT || frame[10] !== GET_ANSWER) return null;
        if (frame[11] !== (tid & 255) || frame[12] !== (tid >> 8 & 255)) return null;
        if (frame[len + 1] !== lowByte(frame.slice(5, len + 1))) return null;
        if (frame[14] === 255) return { off: true };
        return frame[14] <= 100 ? { capacity: frame[14], charging: frame[13] !== 0 } : null;
      }
      var commandChannel = (logicalDevice) => logicalDevice.channels.find((c) => c.usagePage === 65284 && c.usage === 1);
      var headsetChannels = (logicalDevice) => [1, 2].map((usage) => logicalDevice.channels.find((c) => c.usagePage === 65284 && c.usage === usage)).filter(Boolean);
      var isHeadset = (logicalDevice) => logicalDevice.vendorId === SONY && HEADSETS.has(logicalDevice.productId);
      function matches(logicalDevice) {
        if (isHeadset(logicalDevice)) return headsetChannels(logicalDevice).length > 0;
        return logicalDevice.vendorId === SONY && logicalDevice.productId === DONGLE && !!commandChannel(logicalDevice);
      }
      async function readHeadset(logicalDevice) {
        let silent = false;
        let refused = null;
        for (const channel of headsetChannels(logicalDevice)) {
          for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
            const tid = nextTid();
            let reading;
            try {
              reading = await exchange.exchange(channel, request(tid), (f) => parseHeadset(f, tid), REPLY_MS);
            } catch (e) {
              if (TIMEOUT.test(e.message)) {
                silent = true;
                continue;
              }
              refused = e;
              break;
            }
            if (reading.off) throw new Error("headset is off");
            return reading;
          }
        }
        if (silent || !refused) throw new Error("headset is off");
        throw refused;
      }
      async function readBattery(logicalDevice) {
        if (isHeadset(logicalDevice)) return readHeadset(logicalDevice);
        const channel = commandChannel(logicalDevice);
        if (!channel) throw new Error("no command channel");
        for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
          const tid = nextTid();
          let parts;
          try {
            parts = await exchange.exchange(channel, request(tid), (f) => parseReply(f, tid), REPLY_MS);
          } catch (e) {
            if (TIMEOUT.test(e.message)) continue;
            throw e;
          }
          const earbuds = [parts.left, parts.right].filter((v) => v !== null);
          if (!earbuds.length) throw new Error("headset is off");
          return { capacity: Math.min(...earbuds), charging: false, parts };
        }
        throw new Error("headset is off");
      }
      module.exports = { id: "inzone", matches, readBattery, request, parseReply, parseHeadset, nextTid, _resetTid };
    }
  });

  // battery-hub/drivers/nintendo.js
  var require_nintendo = __commonJS({
    "battery-hub/drivers/nintendo.js"(exports, module) {
      var { exchange, pad } = require_exchange();
      var VENDOR = 1406;
      var PRODUCTS = /* @__PURE__ */ new Set([8201, 8198, 8199]);
      var LEVELS = [10, 25, 50, 75, 100];
      var DEVICE_INFO = 2;
      var LENGTH = 11;
      var channelOf = (d) => d.channels.find((c) => c.usagePage === 1 && (c.usage === 5 || c.usage === 4));
      function matches(logicalDevice) {
        return logicalDevice.vendorId === VENDOR && PRODUCTS.has(logicalDevice.productId) && !!channelOf(logicalDevice);
      }
      var counter = 0;
      function request() {
        counter = counter + 1 & 15;
        return pad([1, counter, 0, 1, 64, 64, 0, 1, 64, 64, DEVICE_INFO], LENGTH);
      }
      function parseReport(f) {
        if (f.length < 3 || f[0] !== 33 && f[0] !== 48) return null;
        const level = f[2] >> 5;
        if (level > 4) return null;
        return { capacity: LEVELS[level], charging: !!(f[2] & 16) };
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no gamepad channel");
        try {
          return await exchange(channel, request(), parseReport, 2e3);
        } catch (e) {
          if (/^timeout/.test(e.message)) throw new Error("controller is not answering");
          throw e;
        }
      }
      module.exports = { id: "nintendo", matches, readBattery, parseReport, request };
    }
  });

  // battery-hub/drivers/controllers.js
  var require_controllers = __commonJS({
    "battery-hub/drivers/controllers.js"(exports, module) {
      var session = require_session();
      var sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      var has = (d, page, usage) => d.channels.find((c) => c.usagePage === page && (usage === void 0 || c.usage === usage));
      async function listen(channel, parse, { ms = 2e3, request = null, repoke = 700 } = {}) {
        const dev = await session.acquire(channel.path);
        const queued = (await session.readQueued(channel.path, dev)).map(parse).filter(Boolean);
        if (queued.length && !request) return queued[queued.length - 1];
        const deadline = Date.now() + ms;
        let next = 0;
        while (Date.now() < deadline) {
          if (request && Date.now() >= next) {
            for (const r of [].concat(typeof request === "function" ? request() : [request])) await session.write(channel.path, dev, r);
            next = Date.now() + repoke;
          }
          const reading = parse(await session.read(channel.path, dev, 100));
          if (reading) return reading;
        }
        return null;
      }
      var FLYDIGI = 14295;
      var FLYDIGI_PIDS = /* @__PURE__ */ new Set([9217, 9473, 9474]);
      function flydigiRequest(productId) {
        const id = productId === 9473 ? 3 : 0;
        return [[id, 90, 165, 1, 2, 3], [id, 90, 165, 1, 2, 0]];
      }
      function parseFlydigi(f, productId) {
        const r = f[1] === 90 && f[2] === 165 ? f.slice(1) : f;
        if (r.length < 12 || r[0] !== 90 || r[1] !== 165 || r[2] !== 1) return null;
        const status = r[11] >> 4;
        if (status > 2) return null;
        if (status === 2) return { capacity: 100, charging: false };
        const level = (r[11] & 15) * (productId === 9474 ? 10 : 20);
        return level >= 1 && level <= 100 ? { capacity: level, charging: status === 1 } : null;
      }
      var FLYDIGI_DOCK = 24577;
      function parseFlydigiDock(f) {
        const r = f[0] !== 90 && f[1] === 90 ? f.slice(1) : f;
        if (r.length < 9 || r[0] !== 90 || r[1] !== 165 || r[2] !== 239) return null;
        if (r[7] !== 1) return { offline: true };
        if (r[8] >= 1 && r[8] <= 5) return { capacity: r[8] * 20, charging: false };
        return r[8] === 6 ? { charging: true } : null;
      }
      var dockLevels = /* @__PURE__ */ new Map();
      var EIGHTBITDO = 11720;
      var EIGHTBITDO_PIDS = /* @__PURE__ */ new Set([24594, 24593, 8239]);
      var EIGHTBITDO_CONFIG = /* @__PURE__ */ new Set([12555]);
      var DEVICE_TYPE_REQUEST = [129, 4, 0, 1];
      var ULTIMATE2_ON_DONGLE = 24595;
      var ULTIMATE2_REQUEST = [129, 4, 33, 1, 0, 0, 6];
      function parseDeviceType(f) {
        if (f.length < 24 || f[0] !== 2 || f[1] !== 4 || f[4] === 33 || f[5] !== 1) return null;
        return { type: f[22] | f[23] << 8 };
      }
      function parseUltimate2(f) {
        if (f.length < 19 || f[0] !== 2 || f[1] !== 4 || f[4] !== 33 || f[5] !== 1) return null;
        const level = f[18] & 127;
        if (level < 1 || level > 100) return null;
        return { capacity: level, charging: level < 100 && !!(f[18] & 128) };
      }
      function parse8BitDo(f) {
        if (f.length < 15 || ![1, 3, 4].includes(f[0])) return null;
        const level = f[14] & 127;
        if (level < 1 || level > 100) return null;
        return { capacity: level, charging: level < 100 && !!(f[14] & 128) };
      }
      function parseSteam2015(f) {
        if (f.length < 15 || f[0] !== 1 || f[1] !== 0) return null;
        if (f[2] === 3 && f[4] === 1) return { offline: true };
        if (f[2] !== 4 || f[14] < 1 || f[14] > 100) return null;
        return { capacity: f[14] };
      }
      function parseSteam2026(f) {
        if (f.length < 3 || f[0] !== 67 || f[2] < 1 || f[2] > 100) return null;
        if (![1, 2, 4].includes(f[1])) return null;
        return { capacity: f[2], charging: f[1] === 2 };
      }
      var shieldSeq = 0;
      var shieldRequest = () => [[4, 7, shieldSeq = shieldSeq + 1 & 255]];
      function parseShield(f) {
        if (f.length < 6 || f[0] !== 3 || f[1] !== 7 || f[5] > 5) return null;
        return { capacity: f[5] * 20 };
      }
      function parseLuna(f) {
        if (f.length < 2 || f[0] !== 4 || f[1] === 0) return null;
        return { capacity: Math.round(f[1] / 255 * 100) };
      }
      function parseSInput(f) {
        if (f.length < 3 || f[0] !== 1 || ![2, 3, 4].includes(f[1])) return null;
        if (f[1] === 3) return { capacity: 100, charging: false };
        if (f[2] < 1 || f[2] > 100) return null;
        return { capacity: f[2], charging: f[1] === 2 };
      }
      var SINPUT = /* @__PURE__ */ new Set(["2e8a:10c6", "2e8a:10df", "2e8a:10dd", "2e8a:10e0", "2e8a:10e5", "38d2:1014"]);
      var GAMESIR = 13623;
      var GAMESIR_C2 = /* @__PURE__ */ new Set([1397, 4125, 4138, 4179, 4107]);
      var GAMESIR_HEARTBEAT = [15, 242, 0];
      function parseGameSirC2(f) {
        if (f.length < 37 || f[0] !== 18 || f[36] < 1 || f[36] > 100) return null;
        return { capacity: f[36], charging: f[35] === 1 };
      }
      var isEmptyGameSir = (f) => f.length >= 37 && f[0] === 18 && !f[1] && !f[2] && !f[3] && !f[4] && !f[36];
      async function readGameSir(d, parse, heartbeats = [GAMESIR_HEARTBEAT]) {
        let empty = false;
        let refused = null;
        const channels = d.channels.filter((ch) => ch.usagePage === 65520).sort((a, b) => Number(b.usage === 64) - Number(a.usage === 64));
        for (const c of channels) {
          for (const request of heartbeats) {
            let reading = null;
            try {
              reading = await listen(
                c,
                (f) => {
                  if (f && isEmptyGameSir(f)) empty = true;
                  return f ? parse(f) : null;
                },
                { ms: 2e3, request, repoke: 700 }
              );
            } catch (err) {
              refused = err;
              break;
            }
            if (reading) return reading;
          }
        }
        if (empty) return { offline: true };
        if (refused && channels.length === 1) throw refused;
        return null;
      }
      var isCyclone2 = (d) => GAMESIR_C2.has(d.productId) && (d.productId !== 1397 || /cyclone/i.test(d.product || ""));
      var GAMESIR_G7 = /* @__PURE__ */ new Set([
        4279,
        4281,
        4301,
        4302,
        4293,
        4294,
        4349,
        4350,
        4295,
        4296,
        4297,
        4298,
        4299,
        4300,
        4146,
        4147,
        4148,
        4149,
        4150,
        4151,
        2323,
        2324,
        2345,
        2346,
        2343,
        2344,
        4347,
        4348,
        4280,
        26369
      ]);
      var GAMESIR_HEARTBEATS = /* @__PURE__ */ new Map([[26369, [[15, 11, 0], [15, 242, 0]]]]);
      function parseGameSirG7(f) {
        if (f.length < 37 || f[0] !== 18 || f[36] < 1 || f[36] > 100) return null;
        return { capacity: f[36], charging: (f[35] & 1) === 1 };
      }
      var key = (d) => `${d.vendorId.toString(16).padStart(4, "0")}:${d.productId.toString(16).padStart(4, "0")}`;
      async function readUltimate2(channel) {
        const behind = await listen(channel, parseDeviceType, { ms: 1500, request: DEVICE_TYPE_REQUEST, repoke: 500 });
        if (!behind || behind.type !== ULTIMATE2_ON_DONGLE) return null;
        return listen(channel, parseUltimate2, { ms: 1500, request: ULTIMATE2_REQUEST, repoke: 500 });
      }
      function plan(d) {
        const pad = has(d, 1, 5) || has(d, 1, 4);
        if (d.vendorId === FLYDIGI && FLYDIGI_PIDS.has(d.productId)) {
          const channel = has(d, 65440, 1);
          let turn = 0;
          const requests = flydigiRequest(d.productId);
          return channel && { channel, read: (c) => listen(c, (f) => parseFlydigi(f, d.productId), { ms: 1500, request: () => [requests[turn++ % 2]], repoke: 500 }) };
        }
        if (d.vendorId === FLYDIGI && d.productId === FLYDIGI_DOCK) {
          const channel = has(d, 65440, 1);
          return channel && { channel, read: async (c) => {
            const reading = await listen(c, parseFlydigiDock, { ms: 3e3 });
            if (!reading || reading.offline) return reading;
            if (typeof reading.capacity === "number") {
              dockLevels.set(d.id, reading.capacity);
              return reading;
            }
            if (!dockLevels.has(d.id)) throw new Error("waiting for the controller level (it is charging on the dock)");
            return { capacity: dockLevels.get(d.id), charging: true };
          } };
        }
        if (d.vendorId === EIGHTBITDO && (EIGHTBITDO_PIDS.has(d.productId) || EIGHTBITDO_CONFIG.has(d.productId))) {
          const config = EIGHTBITDO_CONFIG.has(d.productId) && has(d, 65402, 1);
          const usePad = EIGHTBITDO_PIDS.has(d.productId) && pad;
          if (!usePad && !config) return null;
          return {
            channel: usePad || config,
            read: async () => usePad && await listen(usePad, parse8BitDo, { ms: 1500 }) || config && await readUltimate2(config)
          };
        }
        if (d.vendorId === 10462 && d.productId === 4418) {
          const channel = has(d, 65280);
          return channel && { channel, read: (c) => listen(c, parseSteam2015, { ms: 3e3 }) };
        }
        if (d.vendorId === 10462 && d.productId >= 4866 && d.productId <= 4869) {
          const channel = d.channels.find((c) => c.usagePage >= 65280) || pad;
          return channel && { channel, read: (c) => listen(c, parseSteam2026, { ms: 3e3 }) };
        }
        if (d.vendorId === 2389 && (d.productId === 29200 || d.productId === 29204)) {
          const channel = pad || d.channels[0];
          return channel && { channel, read: (c) => listen(c, parseShield, { ms: 1500, request: shieldRequest }) };
        }
        if (d.vendorId === 369 && d.productId === 1049) return pad && { channel: pad, read: (c) => listen(c, parseLuna, { ms: 2e3 }) };
        if (d.vendorId === GAMESIR && isCyclone2(d)) {
          const channel = has(d, 65520);
          return channel && { channel, read: () => readGameSir(d, parseGameSirC2) };
        }
        if (d.vendorId === GAMESIR && GAMESIR_G7.has(d.productId)) {
          const channel = has(d, 65520);
          return channel && { channel, read: () => readGameSir(d, parseGameSirG7, GAMESIR_HEARTBEATS.get(d.productId)) };
        }
        if (SINPUT.has(key(d))) return pad && { channel: pad, read: (c) => listen(c, parseSInput, { ms: 1500 }) };
        return null;
      }
      function matches(d) {
        return !!plan(d);
      }
      async function readBattery(d) {
        const p = plan(d);
        if (!p) throw new Error("no controller channel");
        const reading = await p.read(p.channel);
        if (!reading) throw new Error("controller is not answering");
        if (reading.offline) throw new Error("controller is off");
        return reading;
      }
      module.exports = { id: "controllers", matches, readBattery, parseFlydigi, parseFlydigiDock, parse8BitDo, parseUltimate2, parseDeviceType, parseSteam2015, parseSteam2026, parseShield, parseLuna, parseSInput, parseGameSirC2, parseGameSirG7, flydigiRequest, shieldRequest, sleep };
    }
  });

  // battery-hub/drivers/elecom.js
  var require_elecom = __commonJS({
    "battery-hub/drivers/elecom.js"(exports, module) {
      var { execFile } = require_child_process();
      var path = require_path();
      var VENDOR = 1390;
      var PRODUCTS = /* @__PURE__ */ new Set([229]);
      var REPORT_ID = 3;
      var REPORT_SIZE = 8;
      var BATTERY_COLLECTION = { usagePage: 12, usage: 1 };
      var SCRIPT = path.join(__dirname, "..", "get-input-report.ps1");
      var SCRIPT_TIMEOUT_MS = 6e3;
      function batteryChannel(logicalDevice) {
        return logicalDevice.channels.find((c) => c.usagePage === BATTERY_COLLECTION.usagePage && c.usage === BATTERY_COLLECTION.usage);
      }
      function matches(logicalDevice) {
        return logicalDevice.vendorId === VENDOR && PRODUCTS.has(logicalDevice.productId) && Boolean(batteryChannel(logicalDevice));
      }
      function parseReport(report) {
        if (report.length < 2 || report[0] !== REPORT_ID || report[1] === 0 || report[1] > 100) return null;
        return { capacity: report[1], charging: null };
      }
      function getInputReport(channelPath) {
        return new Promise((resolve, reject) => {
          execFile(
            "powershell.exe",
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, channelPath, String(REPORT_ID), String(REPORT_SIZE)],
            { windowsHide: true, timeout: SCRIPT_TIMEOUT_MS },
            (err, stdout) => {
              if (err) {
                reject(new Error("mouse is not answering"));
                return;
              }
              resolve(Array.from(Buffer.from(stdout.trim(), "hex")));
            }
          );
        });
      }
      async function readBattery(logicalDevice) {
        const channel = batteryChannel(logicalDevice);
        if (!channel) throw new Error("battery collection not present on this device");
        const reading = parseReport(await getInputReport(channel.path));
        if (!reading) throw new Error("mouse is not answering");
        return reading;
      }
      module.exports = { id: "elecom", matches, readBattery, parseReport, batteryChannel };
    }
  });

  // battery-hub/drivers/hidpp.js
  var require_hidpp = __commonJS({
    "battery-hub/drivers/hidpp.js"(exports, module) {
      var { exchange, pad, fromVoltage } = require_exchange();
      var { serialize, isSingleReceiver } = require_lightspeed();
      var LOGITECH = 1133;
      var LONG = 17;
      var LONG_LENGTH = 20;
      var SOFTWARE_ID = 11;
      var IDENTIFY_ID = 12;
      var ROOT_INDEX = 0;
      var ERROR_INDEX = 255;
      var OLD_ERROR_INDEX = 143;
      var UNREACHABLE = /* @__PURE__ */ new Set([4, 8, 9]);
      var DIRECT = 255;
      var RECEIVER_SLOTS = [1, 2, 3, 4, 5, 6];
      var REPLY_MS = 400;
      var DEVICE_INFO = 3;
      var UNIFIED_BATTERY = 4100;
      var BATTERY_STATUS = 4096;
      var BATTERY_VOLTAGE = 4097;
      var UNIFIED_LEVELS = [[8, 100], [4, 50], [2, 20], [1, 5]];
      var CELL_CURVE = [[4190, 100], [4060, 90], [3980, 80], [3920, 70], [3870, 60], [3830, 50], [3790, 40], [3760, 30], [3730, 20], [3690, 10], [3500, 0]];
      var routes = /* @__PURE__ */ new Map();
      function channelOf(logicalDevice) {
        const on = (page, usage) => logicalDevice.channels.find((c) => c.usagePage === page && c.usage === usage);
        return on(65280, 2) || on(65347, 514) || on(65347, 770);
      }
      function matches(logicalDevice) {
        return logicalDevice.vendorId === LOGITECH && !!channelOf(logicalDevice);
      }
      function request(device, index, fn, params = [], sw = SOFTWARE_ID) {
        return pad([LONG, device, index, fn << 4 | sw, ...params], LONG_LENGTH);
      }
      function replyTo(frame, device, index, fn, sw = SOFTWARE_ID) {
        if (frame.length < 6 || frame[1] !== device) return null;
        if (frame[2] === ERROR_INDEX || frame[2] === OLD_ERROR_INDEX) {
          if (frame[3] !== index || frame[4] !== (fn << 4 | sw)) return null;
          if (frame[2] === OLD_ERROR_INDEX && UNREACHABLE.has(frame[5])) throw new Error("device is off");
          throw new Error(`device refused the request (error ${frame[5]})`);
        }
        if (frame[2] !== index || frame[3] !== (fn << 4 | sw)) return null;
        return frame.slice(4);
      }
      var SILENT = /^timeout waiting/;
      var ANSWERED = /^device (is off|refused)/;
      var isOutcome = (e) => SILENT.test(e.message) || ANSWERED.test(e.message);
      var weight = (e) => /^device refused/.test(e.message) ? 3 : /is off$/.test(e.message) ? 2 : 1;
      var call = (channel, device, index, fn, params, sw = SOFTWARE_ID) => exchange(
        channel,
        request(device, index, fn, params, sw),
        (f) => replyTo(f, device, index, fn, sw),
        REPLY_MS
      );
      async function featureIndex(channel, device, feature, sw = SOFTWARE_ID) {
        const params = await call(channel, device, ROOT_INDEX, 0, [feature >> 8, feature & 255], sw);
        return params[0];
      }
      function parseUnified(p) {
        let capacity = p[0];
        if (capacity === 0) {
          const level = UNIFIED_LEVELS.find(([bit]) => p[1] & bit);
          capacity = level ? level[1] : 0;
        }
        const full = p[2] === 3;
        return { capacity: full ? 100 : capacity, charging: p[2] === 1 || p[2] === 2 || full };
      }
      function parseStatus(p) {
        const full = p[2] === 3;
        return { capacity: full ? 100 : p[0], charging: p[2] === 1 || p[2] === 2 || p[2] === 4 || full };
      }
      function parseVoltage(p) {
        const voltageMv = p[0] << 8 | p[1];
        const charging = !!(p[2] & 128) && (p[2] & 7) < 2;
        return { capacity: charging && (p[2] & 7) === 1 ? 100 : fromVoltage(voltageMv, CELL_CURVE), charging, voltageMv };
      }
      var SHORT = 16;
      var SHORT_LENGTH = 7;
      var READ_SHORT_REGISTER = 129;
      var OLD_LEVELS = { 7: 90, 5: 50, 3: 20, 1: 5 };
      var INVALID_ADDRESS = 2;
      function parseCharge(p) {
        const status = p[2] & 240;
        const full = status === 144;
        return { capacity: full ? 100 : p[0], charging: status === 80 || full };
      }
      function parseLevel(p) {
        const full = (p[1] & 34) === 34;
        return { capacity: full ? 100 : OLD_LEVELS[p[0]] || 0, charging: (p[1] & 33) === 33 || full };
      }
      var REGISTERS = [
        { register: 13, parse: parseCharge },
        { register: 7, parse: parseLevel }
      ];
      function shortChannelOf(logicalDevice) {
        return logicalDevice.channels.find((c) => c.usagePage === 65280 && c.usage === 1);
      }
      function registerReply(frame, device, register) {
        if (frame.length < 7 || frame[0] !== SHORT || frame[1] !== device) return null;
        if (frame[2] === OLD_ERROR_INDEX && frame[3] === READ_SHORT_REGISTER && frame[4] === register) {
          if (UNREACHABLE.has(frame[5])) throw new Error("device is off");
          if (frame[5] === INVALID_ADDRESS) throw new Error("device refused the request (no such register)");
          throw new Error(`device refused the request (error ${frame[5]})`);
        }
        if (frame[2] !== READ_SHORT_REGISTER || frame[3] !== register) return null;
        return frame.slice(4, 7);
      }
      var readRegister = (channel, device, register) => exchange(
        channel,
        pad([SHORT, device, READ_SHORT_REGISTER, register], SHORT_LENGTH),
        (f) => registerReply(f, device, register),
        REPLY_MS
      );
      async function findOldRoute(short, slots) {
        let failure = null;
        for (const device of slots) {
          for (const entry of REGISTERS) {
            try {
              await readRegister(short, device, entry.register);
              return { route: { device, register: entry.register, entry: { parse: entry.parse }, via: short } };
            } catch (e) {
              if (!isOutcome(e)) throw e;
              if (/no such register/.test(e.message)) continue;
              if (!failure || weight(e) > weight(failure)) failure = e;
              break;
            }
          }
        }
        return { failure };
      }
      var FEATURES = [
        { feature: UNIFIED_BATTERY, fn: 1, parse: parseUnified },
        { feature: BATTERY_STATUS, fn: 0, parse: parseStatus },
        { feature: BATTERY_VOLTAGE, fn: 0, parse: parseVoltage }
      ];
      function slotsOf(logicalDevice) {
        if (logicalDevice.receiver) return [logicalDevice.receiver.slot];
        return /receiver/i.test(logicalDevice.product) ? RECEIVER_SLOTS : [DIRECT, ...RECEIVER_SLOTS];
      }
      async function findRoute(channel, logicalDevice) {
        const slots = slotsOf(logicalDevice);
        let failure = null;
        const silent = [];
        for (const device of slots) {
          for (const entry of FEATURES) {
            try {
              const index = await featureIndex(channel, device, entry.feature);
              if (index) return { device, index, entry };
            } catch (e) {
              if (!isOutcome(e)) throw e;
              if (!failure || weight(e) > weight(failure)) failure = e;
              if (weight(e) === 1 && device !== DIRECT) silent.push(device);
              break;
            }
          }
        }
        const short = shortChannelOf(logicalDevice);
        if (short && silent.length) {
          const old = await findOldRoute(short, silent);
          if (old.route) return old.route;
          if (old.failure && (!failure || weight(old.failure) > weight(failure))) failure = old.failure;
        }
        if (!failure) throw new Error("no battery feature found");
        if (weight(failure) === 1) throw new Error("device is not answering");
        throw failure;
      }
      async function readRoute(channel, route) {
        const params = route.via ? await readRegister(route.via, route.device, route.register) : await call(channel, route.device, route.index, route.entry.fn);
        const reading = route.entry.parse(params);
        if (!reading.capacity) throw new Error("waiting for device to report");
        return reading;
      }
      async function readBattery(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) throw new Error("no command channel");
        return serialize(channel.path, () => readOn(channel, logicalDevice));
      }
      async function readOn(channel, logicalDevice) {
        const { receiver } = logicalDevice;
        const key = receiver ? `${channel.path}|${receiver.wpid}` : channel.path;
        let known = routes.get(key);
        if (known && receiver && known.device !== receiver.slot) {
          routes.delete(key);
          known = null;
        }
        if (known) {
          try {
            return await readRoute(channel, known);
          } catch (e) {
            routes.delete(key);
            if (!isOutcome(e)) throw e;
          }
        }
        const route = await findRoute(channel, logicalDevice);
        routes.set(key, route);
        try {
          return await readRoute(channel, route);
        } catch (e) {
          routes.delete(key);
          throw e;
        }
      }
      var hex = (bytes) => bytes.map((b) => b.toString(16).padStart(2, "0")).join("");
      function identityFromInfo(p) {
        if (p.length < 13) return null;
        const unit = p.slice(1, 5);
        if (unit.every((b) => b === 0) || unit.every((b) => b === 255)) return null;
        return `logi:${hex(p.slice(7, 13))}:${hex(unit)}`;
      }
      function identifySlots(logicalDevice) {
        if (logicalDevice.receiver) return [logicalDevice.receiver.slot];
        if (!/receiver/i.test(logicalDevice.product)) return [DIRECT];
        return isSingleReceiver(logicalDevice) ? RECEIVER_SLOTS : [];
      }
      async function identify(logicalDevice) {
        const channel = channelOf(logicalDevice);
        if (!channel) return null;
        const slots = identifySlots(logicalDevice);
        if (!slots.length) return null;
        return serialize(channel.path, async () => {
          let failure = null;
          for (const device of slots) {
            let index;
            try {
              index = await featureIndex(channel, device, DEVICE_INFO, IDENTIFY_ID);
            } catch (e) {
              if (!isOutcome(e)) throw e;
              if (!failure || weight(e) > weight(failure)) failure = e;
              continue;
            }
            if (!index) return null;
            return identityFromInfo(await call(channel, device, index, 0, [], IDENTIFY_ID));
          }
          throw failure;
        });
      }
      module.exports = { id: "hidpp", needsIdentify: true, matches, readBattery, identify, identityFromInfo, parseUnified, parseStatus, parseVoltage, parseCharge, parseLevel, registerReply, replyTo, request };
    }
  });

  // Pilotes/liste.js
  var require_liste = __commonJS({
    "Pilotes/liste.js"(exports, module) {
      var table = require_table();
      var DOUTEUX = /^(KRUX Drox|PMO |ATK YOGO|Poly BT600|AJAZZ AK820 Pro|DARKRIM|Mouse on 1919|BEITONG)/;
      for (const e of table.DEVICES) {
        delete e.wake;
        if (e.vendorId === 6940) delete e.fallbackSteps;
      }
      var sauf = (pilote, refuse) => __spreadProps(__spreadValues({}, pilote), { matches: (d) => !refuse(d) && pilote.matches(d) });
      var rapoo = require_rapoo();
      var tabled = require_tabled();
      var ECRITES = /* @__PURE__ */ new Set([5139, 5140, 5143, 5281, 5289, 17939, 17940, 18081]);
      var muette = (d) => ECRITES.has(d.productId) ? __spreadProps(__spreadValues({}, d), { channels: d.channels.filter((c) => !(c.usagePage === 65280 && c.usage === 14)) }) : d;
      module.exports = [
        require_bytech_8k(),
        require_kysona(),
        require_compx2(),
        require_mchose_mouse(),
        require_sinowealth(),
        require_beken(),
        require_bitmouse(),
        require_yjx(),
        require_cherry(),
        require_akko(),
        __spreadProps(__spreadValues({}, rapoo), { readBattery: (d) => rapoo.readBattery(muette(d)) }),
        require_glorious_v2(),
        require_gearhub(),
        require_bytech(),
        require_msi_gm41(),
        sauf(require_darmoshark(), (d) => d.productId === 65328 || d.productId === 65329),
        require_zowie(),
        sauf(require_turtle_beach(), (d) => d.productId === 20484 || d.productId === 20498),
        require_atk_holtek(),
        require_rog_omni(),
        require_hs6209(),
        sauf(tabled, (d) => DOUTEUX.test((table.find(d) || { name: "" }).name)),
        require_audeze(),
        require_logitech_f2(),
        require_pulse3d(),
        require_razer(),
        require_inzone(),
        require_nintendo(),
        sauf(require_controllers(), (d) => d.vendorId === 13623),
        require_elecom(),
        require_hidpp()
      ];
    }
  });

  // Pilotes/nom-logitech.js
  var require_nom_logitech = __commonJS({
    "Pilotes/nom-logitech.js"(exports, module) {
      var { request, replyTo } = require_hidpp();
      var { exchange } = require_exchange();
      var LOGICIEL = 13;
      var GENRES = { 0: "clavier", 2: "clavier", 3: "souris", 4: "souris", 5: "souris", 8: "casque", 12: "manette" };
      var connus = /* @__PURE__ */ new Map();
      var canalDe = (a) => a.channels.find((c) => c.usagePage === 65280 && c.usage === 2) || a.channels.find((c) => c.usagePage === 65347 && (c.usage === 514 || c.usage === 770));
      module.exports = async function nommer(appareil) {
        if (connus.has(appareil.id)) return connus.get(appareil.id);
        const canal = canalDe(appareil);
        const demander = (place, index, fonction, valeurs) => exchange(canal, request(place, index, fonction, valeurs, LOGICIEL), (r) => replyTo(r, place, index, fonction, LOGICIEL), 400);
        for (const place of appareil.receiver ? [appareil.receiver.slot] : [255, 1, 2, 3, 4, 5, 6]) {
          try {
            const [index] = await demander(place, 0, 0, [0, 5]);
            if (!index) continue;
            const [longueur] = await demander(place, index, 0, []);
            let nom = "";
            while (nom.length < longueur) {
              const morceau = String.fromCharCode(...(await demander(place, index, 1, [nom.length])).slice(0, longueur - nom.length)).replace(/\0.*$/, "");
              if (!morceau) break;
              nom += morceau;
            }
            const [genre] = await demander(place, index, 2, []);
            const lu = { nom: nom.trim(), genre: GENRES[genre] };
            if (lu.nom) {
              connus.set(appareil.id, lu);
              return lu;
            }
          } catch (e) {
          }
        }
        return null;
      };
    }
  });

  // Pilotes/hote.js
  var require_hote = __commonJS({
    "Pilotes/hote.js"(exports, module) {
      require_minuteries();
      var { groupDevices } = require_catalog();
      var { expandReceivers } = require_lightspeed();
      var table = require_table();
      var pilotes = require_liste();
      var nommer = require_nom_logitech();
      var GENRES = { mouse: "souris", keyboard: "clavier", headset: "casque", controller: "manette" };
      var DEVINER = [
        ["casque", /headset|headphone|earbud|buds|barracuda|blackshark|kraken|nari|arctis|cloud|maxwell|penrose|casque/i],
        ["clavier", /keyboard|clavier|keypad|tkl|\bk\d{2,3}\b/i],
        ["manette", /controller|gamepad|dualsense|xbox|joy-?con|8bitdo|manette/i],
        ["souris", /mouse|souris|mice|\bmx (master|anywhere)\b|\b(g|gpro) ?\d{3}\b|viper|deathadder|basilisk/i]
      ];
      var DE_PILOTE = {
        mchose: "casque",
        audeze: "casque",
        "barracuda-x": "casque",
        "logitech-f2": "casque",
        pulse3d: "casque",
        inzone: "casque",
        "turtle-beach": "casque",
        kysona: "souris",
        hs6209: "souris",
        "cosmic-byte": "souris",
        beken: "souris",
        "mchose-mouse": "souris",
        zowie: "souris",
        "msi-gm41": "souris",
        nintendo: "manette",
        controllers: "manette",
        compx: "clavier"
      };
      var VAGUE = /^(unknown device|usb[ -]?(device|receiver|dongle)?|(2[.,]4 ?g(hz)?|wireless|nano|gaming|mouse|dongle|receiver|device|dual mode|usb|rf|hid|composite|8k|4k|1k|\W)+)$/i;
      function fiche(appareil, pilote) {
        const entree = pilote.id === "tabled" ? table.find(appareil) : null;
        const nom = (!VAGUE.test(appareil.product) ? appareil.product : entree ? entree.name.replace(/ \(.*\)$/, "") : `${appareil.manufacturer} ${appareil.product}`).trim();
        const genre = GENRES[entree && entree.kind] || GENRES[appareil.deviceType] || (DEVINER.find(([, mots]) => mots.test(nom)) || DEVINER.find(([, mots]) => mots.test(entree ? entree.name : "")) || [])[0] || DE_PILOTE[pilote.id] || "autre";
        return { nom, genre, pilote: pilote.id, modele: appareil.id };
      }
      var tour = { fini: true, lus: [], notes: [], reconnus: 0 };
      async function lire(t, bruts) {
        const contenants = new Map(bruts.map((b) => [b.path, b.contenant || null]));
        const appareils = (await expandReceivers(groupDevices(bruts, (p) => contenants.get(p)), { fresh: false })).filter((a) => !a.expanded);
        const files = /* @__PURE__ */ new Map();
        for (const appareil of appareils) {
          if (appareil.vendorId === 12933) continue;
          const pilote = pilotes.find((p) => p.matches(appareil));
          if (!pilote) continue;
          t.reconnus++;
          const cle = `${appareil.vendorId}:${appareil.productId}:${appareil.serialNumber}`;
          files.set(cle, [...files.get(cle) || [], [appareil, pilote]]);
        }
        await Promise.all([...files.values()].map(async (file) => {
          for (const [appareil, pilote] of file) {
            const f = fiche(appareil, pilote);
            try {
              const r = await pilote.readBattery(appareil, null);
              if (r && r.capacity >= 0 && r.capacity <= 100) {
                const vrai = pilote.id === "hidpp" && (VAGUE.test(appareil.product) || appareil.product === "Logitech device") ? await nommer(appareil) : null;
                if (r.genre) f.genre = r.genre;
                if (vrai) {
                  f.nom = vrai.nom;
                  f.genre = vrai.genre || f.genre;
                }
                t.lus.push(__spreadProps(__spreadValues({}, f), { pourcent: Math.round(r.capacity), charge: r.charging === true }));
              } else t.notes.push(__spreadProps(__spreadValues({}, f), { erreur: "réponse sans niveau" }));
            } catch (e) {
              t.notes.push(__spreadProps(__spreadValues({}, f), { erreur: String(e && e.message || e) }));
            }
          }
        }));
      }
      module.exports = {
        commencer(texte) {
          const t = tour = { fini: false, lus: [], notes: [], reconnus: 0 };
          lire(t, JSON.parse(texte)).catch((e) => {
            t.erreur = String(e && e.stack || e);
          }).then(() => {
            t.fini = true;
          });
        },
        resultat: () => JSON.stringify(tour),
        fini: () => tour.fini
      };
    }
  });
  return require_hote();
})();
