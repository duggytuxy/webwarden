'use strict';
// Run only from the verified read-only volume in the disposable, NIC-free VM.
const {spawn} = require('node:child_process');
const fs = require('node:fs');
const net = require('node:net');
const os = require('node:os');
const path = require('node:path');
const tls = require('node:tls');

const local = '127.0.0.1';
const media = 'media.test';
const tracker = 'tracker.test';
const success = 'HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n';
const invalid = ['wrong-name', 'unknown-issuer', 'bad-signature', 'expired', 'future', 'client-only'];
const modes = ['--cycle', '--boundaries', '--controls', '--bad-certificate', '--comparison', '--early'];

function check(ok) {
  if (!ok) throw new Error('Unexpected Windows lab result');
}

function file(name) {
  const full = path.join(__dirname, name);
  check(fs.realpathSync.native(full).toUpperCase() === full.toUpperCase());
  check(fs.lstatSync(full).isFile());
  return full;
}

function guard() {
  check(process.platform === 'win32' && process.versions.node === '24.24.0');
  check(process.argv.length === 2 && !process.execArgv.length && !process.env.NODE_OPTIONS);
  check(!process.env.SSLKEYLOGFILE && !process.env.NODE_DEBUG);
  check(/^[D-Z]:\\WWLAB$/i.test(__dirname) && process.cwd().toUpperCase() === __dirname.toUpperCase());
  check(process.execPath.toUpperCase() === file('node.exe').toUpperCase());
  check(__filename.toUpperCase() === file('windows_fixture.cjs').toUpperCase());
  const addresses = Object.values(os.networkInterfaces()).flat();
  check(addresses.some(a => a.address === local) && addresses.every(a => a.internal));
}

function read(name) {
  guard();
  check(['root.der', 'server.key', 'oracle.txt', 'valid.pem', ...invalid.map(n => n + '.pem')].includes(name));
  const filename = file(path.join('certs', name));
  const size = fs.statSync(filename).size;
  check(size > 0 && size <= (name === 'oracle.txt' ? 32768 : 4096));
  const data = fs.readFileSync(filename);
  check(data.length === size);
  return data;
}

function start(mode, port, anchor) {
  guard();
  check(modes.includes(mode) && Number.isInteger(port) && port >= 1024 && port <= 65535);
  check(Buffer.isBuffer(anchor) && anchor.length > 0 && anchor.length <= 4096);
  const frame = Buffer.alloc(4 + anchor.length);
  frame.writeUInt16BE(port);
  frame.writeUInt16BE(anchor.length, 2);
  anchor.copy(frame, 4);
  const child = spawn(file('network.exe'), [mode], {
    cwd: __dirname, windowsHide: true, shell: false, env: {SystemRoot: process.env.SystemRoot},
    stdio: ['pipe', 'pipe', 'ignore'], timeout: 60000,
  });
  child.stdin.write(frame);
  return child;
}

function cycle(oracle) {
  const rows = oracle.toString('latin1').split('\n');
  check(rows.pop() === '' && rows.length === 528);
  const events = [];
  for (const [i, row] of rows.entries()) {
    const fields = row.split(' ');
    const target = ['Media', 'Tracker', 'Beacon', 'Manual'][i % 4];
    check(fields.length === 6 && fields[0] === String(Math.floor(i / 16)) &&
          fields[1] === String(Math.floor(i / 4) % 4 + 1) && fields[2] === target);
    check(fields[5] === '0' || fields[5] === '1');
    if (fields[5] === '1') {
      check(target !== 'Manual');
      events.push([target.toLowerCase() + '.test', i + 1]);
    }
  }
  check(events.length === 180);
  return events;
}

function response(mode, host, seq, port) {
  if (mode !== '--boundaries' || host !== media || seq === 7) return success;
  if (seq === 6) return 'HTTP/1.1 200 OK\r\nX-Size: ' + 'x'.repeat(256);
  const dest = [null, tracker, 'manual.test', tracker, 'unknown.test', media][seq];
  return `HTTP/1.1 302 Found\r\nLocation: https://${dest}:${port}/native/${seq}\r\n` +
         'Content-Length: 0\r\nConnection: close\r\n\r\n';
}

// Bound both streams by their exact expected bytes. Keep checking after the
// last byte to reject extra traces, pipelined requests and split trailing data.
function consume(stream, expected, fail, complete) {
  const bytes = Buffer.from(expected);
  let offset = 0;
  stream.on('data', chunk => {
    if (!chunk.equals(bytes.subarray(offset, offset + chunk.length))) return fail();
    offset += chunk.length;
    if (offset === bytes.length) complete();
  });
  return () => offset === bytes.length;
}

async function session({mode, events = [], output = '', test = 'valid'}) {
  const bad = invalid.includes(test);
  const legacy = test === 'tls12';
  const stall = test === 'stall';
  const malformed = test === 'malformed';
  const count = malformed ? 0 : bad || legacy || stall ? 1 : events.length;
  const anchor = malformed ? Buffer.from([0]) : read('root.der');
  const version = legacy ? 'TLSv1.2' : 'TLSv1.3';
  const sockets = new Set();
  let child, server, deadline, port, firstByte, started;
  let tcp = 0, names = 0, secure = 0, http = 0, protocolErrors = 0;
  const hello = Buffer.alloc(9);
  let received = 0;

  try {
    await new Promise((resolve, reject) => {
      const fail = () => reject(new Error('Windows fixture failed'));
      deadline = setTimeout(fail, mode === '--cycle' ? 55000 : 15000);
      if (stall || malformed) {
        server = net.createServer();
      } else {
        server = tls.createServer({
          key: read('server.key'), cert: read((bad ? test : 'valid') + '.pem'),
          minVersion: version, maxVersion: version, handshakeTimeout: 3500,
          SNICallback(name, done) {
            const expected = bad || legacy ? media : events[names]?.[0];
            if (name !== expected || ++names > count) {
              fail();
              return done(new Error('Unexpected server name'));
            }
            done(null, null);
          },
        });
        server.on('tlsClientError', error => {
          // A client may close without delivering a TLS alert. For certificate
          // failures require its precise rustls verdict and the receiver's SNI.
          if (legacy && error.code === 'ERR_SSL_UNSUPPORTED_PROTOCOL') protocolErrors++;
          else if (!bad) fail();
        });
        server.on('secureConnection', peer => {
          const event = events[secure++];
          let delivered = false;
          peer.on('error', error => {
            // The one-shot Rust client drops its stream after reading the
            // response. Windows can reset a peer with unread close_notify.
            if (!delivered || error.code !== 'ECONNRESET') fail();
          });
          if (!event || peer.getProtocol() !== 'TLSv1.3' || peer.isSessionReused() ||
              peer.servername !== event[0] || peer.remoteAddress !== local) {
            peer.destroy();
            return fail();
          }
          const [host, seq] = event;
          const request = `GET /native/${seq} HTTP/1.1\r\nHost: ${host}:${port}\r\nConnection: close\r\n\r\n`;
          consume(peer, request, fail, () => {
            http++;
            delivered = true;
            peer.end(response(mode, host, seq, port));
          });
        });
      }
      server.on('error', fail);
      server.prependListener('connection', socket => {
        sockets.add(socket);
        socket.on('close', () => sockets.delete(socket));
        socket.on('error', error => {
          if (!(stall || bad) || error.code !== 'ECONNRESET') fail();
        });
        if (++tcp > count || socket.remoteAddress !== local || socket.localAddress !== local ||
            socket.localPort !== port) return fail();
        if (stall) {
          socket.on('data', bytes => {
            if (!received) firstByte = performance.now();
            if (received < hello.length) bytes.copy(hello, received);
            received += bytes.length;
            if (received > 16384) fail();
          });
        }
      });
      server.listen({host: local, port: 0, backlog: 4, exclusive: true}, () => {
        try {
          const bound = server.address();
          check(bound.address === local);
          port = bound.port;
          started = performance.now();
          child = start(mode, port, anchor);
          child.on('error', fail);
          child.stdin.on('error', fail);
          child.stdout.on('error', fail);
          const traceComplete = consume(child.stdout, output, fail, () => {});
          child.on('close', (code, signal) => {
            if (signal || code !== (stall || legacy || malformed ? 1 : 0) || !traceComplete()) return fail();
            if (stall && (!received || performance.now() - firstByte < 1500 ||
                          performance.now() - started > 6000)) return fail();
            // Give pending accepts a turn, then drain all accepted sockets.
            setImmediate(() => server.close(resolve));
          });
          child.stdin.end(legacy || stall ? Buffer.from([1]) : undefined);
        } catch {
          fail();
        }
      });
    });
    check(tcp === count && secure === events.length && http === events.length);
    check(legacy ? protocolErrors === 1 : names === (stall ? 0 : count));
    // Exactly one TLS handshake record carrying a single ClientHello.
    if (stall) check(received >= 45 && hello[0] === 22 && hello[5] === 1 &&
                     hello.readUInt16BE(3) + 5 === received && hello.readUIntBE(6, 3) + 9 === received);
    guard();
  } finally {
    clearTimeout(deadline);
    if (child && child.exitCode === null && !child.killed) child.kill();
    if (server?.listening) server.close();
    for (const socket of sockets) socket.destroy();
  }
}

async function run() {
  guard();
  const oracle = read('oracle.txt');
  const before = performance.now();
  await session({mode: '--cycle', events: cycle(oracle), output: oracle});
  console.log('native=528 tcp=180 https=180 withheld=348 cycle_ms=' + Math.round(performance.now() - before));
  const boundaries = [1, 2, 3, 3, 4, 6, 5, 5, 5, 5, 7].map((n, i) => [i === 3 ? tracker : media, n]);
  await session({mode: '--boundaries', events: boundaries,
                 output: 'redirects=checked closed=denied stale=denied recovery=ok\n'});
  const controls = [];
  for (let seq = 2; seq <= 21; seq++) {
    if (seq > 17 && seq < 21) continue;
    controls.push([media, seq]);
    if ([5, 6, 8, 11].includes(seq)) controls.push([tracker, seq], ['beacon.test', seq]);
  }
  check(controls.length === 25);
  const panel = {mode: '--controls', events: controls, output: 'controls=21 recovery=ok\n'};
  await session(panel);
  console.log('boundary_exchanges=11 controls=21 https=25 warnings=3');
  for (const test of invalid) {
    await session({mode: '--bad-certificate', test, output: `certificate=${test}\n`});
    console.log(`certificate=${test} rejected=1 http=0`);
  }
  for (const test of ['tls12', 'malformed', 'stall']) {
    await session({mode: test === 'malformed' ? '--controls' : '--comparison', test});
    console.log(`refusal=${test} http=0`);
  }
  await session(panel);
  console.log('recovery=ok https=25');
}

module.exports = {guard, read, start, success, run};
if (require.main === module) {
  run().catch(() => {
    console.error('Windows network fixture failed');
    process.exitCode = 1;
  });
}
