import http.client, os, re, subprocess, sys, tempfile, time
with tempfile.TemporaryFile() as log:
    server = subprocess.Popen([sys.argv[1], "serve", "--addr", "127.0.0.1:0", sys.argv[2]],
                              stdout=log, stderr=subprocess.STDOUT)
    try:
        for _ in range(300):
            # Reading must not move the child process's shared write position.
            output = os.pread(log.fileno(), 1024 * 1024, 0)
            match = re.search(rb"Serving HTTP on http://127.0.0.1:(\d+)/", output)
            if match:
                break
            if server.poll() is not None:
                raise RuntimeError(output.decode())
            time.sleep(.1)
        else:
            raise RuntimeError(output.decode())
        for _ in range(2):
            conn = http.client.HTTPConnection("127.0.0.1", int(match[1]), timeout=10)
            conn.request("GET", "/")
            response = conn.getresponse()
            body = response.read().decode()
            if response.status != 200:
                raise RuntimeError((response.status, body))
            print(body.strip())
            conn.close()
    finally:
        server.terminate()
        server.wait(timeout=10)
        log.seek(0)
        for line in log.read().splitlines():
            if b"sequence released" in line:
                print("sequence released")
