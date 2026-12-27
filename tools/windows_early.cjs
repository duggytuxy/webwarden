'use strict';
// A separate observer checks cancellation before the server speaks TLS,
// after authentication but before HTTP, and then one authorized recovery.
const net = require('node:net');
const tls = require('node:tls');
const {guard, read, start, success} = require('./windows_fixture.cjs');

async function early() {
  guard();
  const local = '127.0.0.1';
  const receiver = net.createServer();
  const secured = tls.createServer({
    cert: read('valid.pem'), key: read('server.key'),
    minVersion: 'TLSv1.3', maxVersion: 'TLSv1.3',
  });
  const sockets = new Set();
  let helloComplete = false, firstClosed = false, secondClosed = false, since;
  const header = Buffer.alloc(9);
  let child, timer, port, phase = '', trace = '';
  let tcp = 0, authenticated = 0, hello = 0, bytes = 0;
  try {
    await new Promise((resolve, reject) => {
      const fail = () => reject(new Error('Unexpected cancellation result'));
      timer = setTimeout(fail, 15000);
      function advance() {
        if (phase === 'hello' && trace === 'C' && firstClosed && helloComplete) {
          if (performance.now() - since >= 1800) return fail();
          phase = 'tls';
          since = performance.now();
          child.stdin.write('T');
        } else if (phase === 'tls' && trace === 'CW' && authenticated === 1) {
          phase = 'cancel';
          child.stdin.write('2');
        } else if (phase === 'cancel' && trace === 'CWD' && secondClosed) {
          if (performance.now() - since >= 1800) return fail();
          phase = 'recover';
          child.stdin.end('R');
        }
      }
      secured.on('error', fail);
      secured.on('tlsClientError', fail);
      secured.on('secureConnection', peer => {
        const second = ++authenticated === 1;
        if (authenticated > 2 || peer.servername !== 'media.test' ||
            peer.getProtocol() !== 'TLSv1.3' || peer.isSessionReused() ||
            phase !== (second ? 'tls' : 'recover')) return fail();
        peer.on('error', error => {
          if (error.code !== 'ECONNRESET' || phase !== (second ? 'cancel' : 'done')) fail();
        });
        if (second) {
          peer.on('data', fail);
          peer.on('close', () => {
            if (phase !== 'cancel') return fail();
            secondClosed = true;
            advance();
          });
          advance();
          return;
        }
        const expected = Buffer.from('GET /native/3 HTTP/1.1\r\nHost: media.test:' + port +
                                     '\r\nConnection: close\r\n\r\n');
        peer.on('data', chunk => {
          if (!chunk.equals(expected.subarray(bytes, bytes + chunk.length))) return fail();
          bytes += chunk.length;
          if (bytes === expected.length) {
            phase = 'done';
            peer.end(success);
          }
        });
      });
      receiver.on('error', fail);
      receiver.on('connection', socket => {
        sockets.add(socket);
        socket.on('close', () => sockets.delete(socket));
        const index = tcp + 1;
        socket.on('error', error => {
          if (error.code !== 'ECONNRESET' || index === 1 ||
              phase !== (index === 2 ? 'cancel' : 'done')) fail();
        });
        if (++tcp > 3 || socket.remoteAddress !== local || socket.localAddress !== local ||
            socket.localPort !== port) return fail();
        if (tcp === 1) {
          if (phase !== 'hello') return fail();
          socket.on('close', () => {
            if (!helloComplete || phase !== 'hello') return fail();
            firstClosed = true;
            advance();
          });
          socket.on('data', chunk => {
            if (hello < header.length) chunk.copy(header, hello);
            hello += chunk.length;
            if (hello < header.length) return;
            const size = header.readUInt16BE(3) + 5;
            if (header[0] !== 0x16 || header[5] !== 1 || size !== header.readUIntBE(6, 3) + 9 ||
                size < 45 || size > 16384 || hello > size) return fail();
            if (hello === size) {
              helloComplete = true;
              child.stdin.write('1');
            }
          });
        } else {
          if (phase !== (tcp === 2 ? 'tls' : 'recover')) return fail();
          secured.emit('connection', socket);
        }
      });
      receiver.listen({host: local, port: 0, backlog: 4, exclusive: true}, () => {
        try {
          port = receiver.address().port;
          child = start('--early', port, read('root.der'));
          child.on('error', fail);
          child.stdin.on('error', fail);
          child.stdout.on('error', fail);
          child.stdout.on('data', chunk => {
            if (phase === 'recover' || chunk.length > 6) return fail();
            trace += chunk.toString('latin1');
            if (!'CWDOK\n'.startsWith(trace)) return fail();
            if (phase === 'hello' && (trace !== 'C' || !helloComplete)) return fail();
            if (phase === 'tls' && trace !== 'CW') return fail();
            if (phase === 'cancel' && trace !== 'CWD') return fail();
            advance();
          });
          child.on('close', (code, signal) => {
            if (signal || code !== 0 || trace !== 'CWDOK\n' || phase !== 'done' ||
                tcp !== 3 || authenticated !== 2 || !helloComplete || !firstClosed ||
                !secondClosed || !bytes) return fail();
            receiver.close(resolve);
          });
          phase = 'hello';
          since = performance.now();
          child.stdin.write('S');
        } catch { fail(); }
      });
    });
    guard();
  } finally {
    clearTimeout(timer);
    if (child && child.exitCode === null && !child.killed) child.kill();
    if (receiver.listening) receiver.close();
    for (const socket of sockets) socket.destroy();
  }
}

async function run() {
  for (let i = 0; i < 8; i++) await early();
  console.log('rounds=8 pending_handshake=8 prewrite=8 cancelled_http=0 recovery_https=8');
}
run().catch(() => {
  console.error('Windows cancellation fixture failed');
  process.exitCode = 1;
});
