// Observe tunnel establishment and HTTP/2 stream cancellation on loopback.
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createSecureServer, constants } from 'node:http2';
import { createServer } from 'node:http';
import { connect } from 'node:net';

const [cert, key, command, ...args] = process.argv.slice(2);
const h2 = createSecureServer({ cert: readFileSync(cert), key: readFileSync(key) });
let sessions = 0;
let cancelled = 0;
h2.on('session', session => { session.number = ++sessions; });
h2.on('stream', (stream, headers) => {
    if (headers[':path'] === '/session') {
        stream.respond({ ':status': 200 });
        stream.end(String(stream.session.number));
    } else {
        stream.on('close', () => {
            if (stream.rstCode === constants.NGHTTP2_CANCEL) cancelled++;
        });
    }
});
const servers = [h2, createServer(), createServer(), createServer(), createServer()];
const tunnels = servers.map(() => 0);
const sockets = new Set();
for (const [index, server] of servers.entries()) {
    server.on('connection', socket => {
        sockets.add(socket);
        socket.once('close', () => sockets.delete(socket));
    });
    if (index) server.on('connect', (request, socket) => {
        tunnels[index]++;
        socket.on('error', () => {});
        const established = 'HTTP/1.1 200 Connection Established\r\n\r\n';
        if (index === 2 || index === 4) socket.write(established);
        if (index <= 2) {
            socket.resume();
            return;
        }
        // Delay either the CONNECT response or forwarding the TLS ClientHello.
        // Only forward to this fixture's own HTTP/2 server.
        setTimeout(() => {
            if (socket.destroyed || !h2.listening) { socket.destroy(); return; }
            if (index === 3) socket.write(established);
            const target = connect(h2.address().port, '127.0.0.1');
            socket.on('close', () => target.destroy());
            target.on('error', () => socket.destroy());
            target.pipe(socket).pipe(target);
        }, 750);
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
}
const child = spawn(command, [...args, ...servers.map(server => String(server.address().port))],
    { stdio: 'inherit', timeout: 35000 });
child.on('exit', code => {
    for (const server of servers) server.close();
    for (const socket of sockets) socket.destroy();
    console.log('cancelled', cancelled, 'tunnels', ...tunnels.slice(1));
    process.exitCode = code ?? 1;
});
