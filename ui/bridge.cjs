'use strict';
// A lab harness for one trusted local document, never a page API for the web.
const path = require('node:path');
const {spawn, execFile} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const windows = process.platform === 'win32';
const folder = path.resolve(__dirname, '..');
// Edge uppercases the drive in local file URLs. Only canonicalize our own
// trusted drive, never an address supplied by the page or a frame.
if (windows && !/^[A-Za-z]:\\/.test(folder)) throw new Error('Local drive required');
const root = windows ? folder[0].toUpperCase() + folder.slice(1) : folder;
const address = pathToFileURL(path.join(root, 'build', 'WEBwarden.html')).href;
const binary = windows
  ? path.join(root, 'target', 'x86_64-pc-windows-gnu', 'release', 'controls.exe')
  : path.join(root, 'target', 'x86_64-unknown-linux-gnu', 'debug', 'controls');
const failed = () => new Error('Control session unavailable');

function session(disconnect) {
  const child = spawn(binary, [], {windowsHide: true, cwd: root, env: {}, stdio: ['pipe', 'pipe', 'ignore']});
  let pending = null, seq = 0, closed = false, response = '';
  function close() {
    if (closed) return;
    closed = true;
    if (pending) {
      clearTimeout(pending.timer);
      pending.reject(failed());
      pending = null;
    }
    child.stdin.destroy();
    child.stdout.destroy();
    child.kill();
  }
  function lost() {
    if (closed) return;
    close();
    disconnect();
  }
  for (const stream of [child, child.stdout, child.stdin]) stream.on('error', lost);
  child.once('exit', lost);
  child.stdout.on('end', lost);
  child.stdout.on('data', chunk => {
    if (!pending || response.length + chunk.length > 384) return lost();
    response += chunk.toString('latin1');
    if (!response.includes('\n')) return;
    if (!/^[ -~]+\n$/.test(response)) return lost();
    let snapshot;
    try {
      snapshot = JSON.parse(response);
    } catch {
      return lost();
    }
    // The UI also checks the schema and selected tab before rendering.
    if (snapshot?.seq !== seq + 1) return lost();
    response = '';
    seq++;
    clearTimeout(pending.timer);
    pending.resolve(snapshot);
    pending = null;
  });
  function send(line) {
    if (closed || pending || typeof line !== 'string' || line.length > 64 ||
        !/^[a-z0-9 -]+$/.test(line) || !line.startsWith(String(seq) + ' ')) {
      lost();
      return Promise.reject(failed());
    }
    return new Promise((resolve, reject) => {
      pending = {resolve, reject, timer: setTimeout(lost, 3500)};
      child.stdin.write(line + '\n');
    });
  }
  return {send, close};
}

// Capture only synthetic peer metadata once per lab launch. No CA key or
// network handle reaches the page. Unavailable evidence stays neutral.
const hosts = ['journal.example','mail.example','agenda.example','studio.example',
  'notes.example','review.example','malware.example','transfer.example'];
function peerValid(proof, host) {
  const utc = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/;
  return proof?.subject === host && !Array.isArray(proof) && Object.keys(proof).length === 6 &&
    proof.protocol === 'TLSv1.3' && proof.issuer === 'WEBwarden Lab CA' &&
    typeof proof.sha256 === 'string' && /^[a-f0-9]{64}$/.test(proof.sha256) &&
    typeof proof.valid_from === 'string' && typeof proof.valid_to === 'string' &&
    utc.test(proof.valid_from) && utc.test(proof.valid_to) &&
    Date.parse(proof.valid_from) <= Date.now() && Date.now() < Date.parse(proof.valid_to) &&
    Date.parse(proof.valid_to) - Date.parse(proof.valid_from) === 86400000 &&
    [proof.valid_from,proof.valid_to].every(value =>
      new Date(value).toISOString().replace('.000Z','Z') === value);
}
function inspectPeers() {
  // The Linux peer fixture is unavailable on Windows. The UI stays neutral.
  if (windows) return Promise.resolve(null);
  return new Promise(resolve => {
    execFile('/usr/bin/python3', ['-I', path.join(root, 'ui', 'tls_fixture.py')],
      {cwd: root, env: {}, maxBuffer: 4096, timeout: 5000}, (error, stdout) => {
        if (error) return resolve(null);
        try {
          const evidence = JSON.parse(stdout);
          if (Array.isArray(evidence) || Object.keys(evidence).length !== hosts.length ||
              !hosts.every(host => peerValid(evidence[host], host))) return resolve(null);
          resolve(evidence);
        } catch { resolve(null); }
      });
  });
}

async function bind(page, file) {
  if (file !== address || page.url() !== 'about:blank') throw failed();
  const evidence = await inspectPeers();
  let current = null, disposed = false;
  function retire() {
    current?.channel?.close();
    current = null;
  }
  function dispose() {
    disposed = true;
    retire();
  }
  page.once('close', dispose);
  page.once('crash', dispose);
  page.on('framenavigated', frame => {
    if (page.mainFrame() !== frame) return;
    retire();
    if (!disposed && frame.url() === address) current = {token: null, channel: null};
  });
  // A new document must establish its own generation. Reject late messages
  // from a previous document even if navigation reused the same file URL.
  await page.exposeBinding('wardenCommand', async ({page: owner, frame}, token, line) => {
    const active = current;
    if (owner !== page || frame !== page.mainFrame() || frame.url() !== address ||
        !active || typeof token !== 'string' || token.length !== 36) throw failed();
    if (!active.channel) {
      if (line !== '0 init' || await frame.evaluate(() => window.wardenDocument) !== token ||
          current !== active || active.channel) throw failed();
      active.token = token;
      active.channel = session(() => {
        if (current !== active) return;
        frame.evaluate(id => {
          if (window.wardenDocument === id) window.dispatchEvent(new Event('wardendisconnected'));
        }, token).catch(() => {});
      });
    }
    if (token !== active.token) throw failed();
    const snapshot = await active.channel.send(line);
    if (current !== active) throw failed();
    const host = hosts[snapshot.site];
    const proof = host && peerValid(evidence?.[host], host) ? evidence[host] : null;
    return {...snapshot, proof};
  });
  await page.addInitScript(expected => {
    if (window !== window.top || location.href !== expected) return;
    window.addEventListener('hashchange', () => window.dispatchEvent(new Event('wardendisconnected')));
    const token = crypto.randomUUID();
    Object.defineProperty(window, 'wardenDocument', {value: token});
    Object.defineProperty(window, 'warden', {value: line => window.wardenCommand(token, line)});
  }, address);
  return dispose;
}

async function launch() {
  const {chromium} = require('playwright');
  const browser = await chromium.launch({
    ...(windows ? {channel: 'msedge'} : {executablePath: '/usr/lib64/chromium-browser/chromium-browser'}),
    chromiumSandbox: true, headless: false,
    args: ['--disable-background-networking', '--no-default-browser-check', '--disable-sync']
  });
  try {
    const context = await browser.newContext({
      acceptDownloads: false, offline: true, serviceWorkers: 'block', viewport: null
    });
    const page = await context.newPage();
    context.on('page', popup => { if (popup !== page) popup.close().catch(() => {}); });
    await context.route('**/*', route =>
      route.request().url() === address ? route.continue() : route.abort());
    await bind(page, address);
    const finished = new Promise(resolve => {
      page.once('close', resolve);
      page.once('crash', resolve);
    });
    await page.goto(address);
    await page.waitForSelector('#app:not([aria-busy]) #shield', {timeout: 6000});
    await finished;
  } finally {
    await browser.close();
  }
}

module.exports = {address, bind};
if (require.main === module) launch().catch(() => {
  console.error('Unable to run the local controls. Check the build and browser.');
  process.exitCode = 1;
});
