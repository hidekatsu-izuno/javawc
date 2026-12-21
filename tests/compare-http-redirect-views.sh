#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/HttpRedirectViewsProbe.java
jar cfe "$work/app.jar" HttpRedirectViewsProbe -C "$work/classes" .
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
python3 - "$work" "$java" "$cli" <<'PY'
import http.server, subprocess, sys, threading
work, java, cli = sys.argv[1:]
observed = []
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        observed.append((self.path, self.headers.get("Proxy-Authorization")))
        body = self.rfile.read(int(self.headers.get('Content-Length', 0)))
        if self.path.startswith('/start/'):
            self.send_response(int(self.path.split('/')[-1]))
            self.send_header('Location', f'http://127.0.0.1:{other.server_port}/middle')
            data = b''
        elif self.path == '/middle':
            self.send_response(307)
            self.send_header('Location', '/finish')
            data = b''
        else:
            self.send_response(200)
            data = self.command.encode() + b'/' + body
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    do_POST = do_GET
first, other = [http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler) for _ in range(2)]
for server in first, other:
    threading.Thread(target=server.serve_forever, daemon=True).start()
for name, command in [('ref', [java, '-jar', work + '/app.jar']),
                      ('out', [cli, 'run', '--allow-dir', '', '--allow-env', '', '--allow-net', '127.0.0.1', work + '/app.wasm', '--'])]:
    observed.clear()
    with open(work + '/' + name, 'wb') as out:
        subprocess.run(command + [str(first.server_port)], check=True, stdout=out, timeout=120)
    assert len(observed) == 12 and all(value is None for _, value in observed), observed
PY
diff -u "$work/ref" "$work/out"
echo "PASS HttpRedirectViewsProbe (Java $version)"
