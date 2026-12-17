// Observe decoded HTTP/2 pseudo-headers and HTTP/1.1 targets on TLS loopback.
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createSecureServer } from 'node:http2';
import { createServer } from 'node:https';

const [cert, key, command, ...args] = process.argv.slice(2);
const options = { cert: readFileSync(cert), key: readFileSync(key) };
const servers = [createSecureServer(options), createServer(options)];
for (const server of servers) {
    server.on('request', (request, response) => {
        if (request.url === '/framing' || request.url.startsWith('/replay/')) {
            const chunks = [];
            request.on('data', chunk => chunks.push(chunk));
            request.on('end', () => {
                if (request.url === '/framing') {
                    const length = request.headers['content-length'] ?? 'absent';
                    response.end([request.method, length, Buffer.concat(chunks).toString()].join('|'));
                } else {
                    response.writeHead(Number(request.url.slice(8)), { location: '/framing' });
                    response.end();
                }
            });
            return;
        }
        if (request.url === '/redirect') {
            response.writeHead(307, { location: '/redirected?#fragment' });
            response.end();
            return;
        }
        const authority = request.headers[':authority'] ?? request.headers.host;
        const match = authority === '127.0.0.1:' + server.address().port;
        response.end([request.method, request.url, match, !!request.headers.authorization].join('|'));
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
}
const child = spawn(command, [...args, ...servers.map(server => String(server.address().port))],
    { stdio: 'inherit', timeout: 45000 });
child.on('exit', code => {
    for (const server of servers) server.close();
    process.exitCode = code ?? 1;
});
