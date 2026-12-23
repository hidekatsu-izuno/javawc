"""Run a command against a local IPP printer and save received jobs."""
import argparse
import http.server
import json
from pathlib import Path
import struct
import subprocess
import threading


def attr(tag, name, data):
    name = name.encode()
    return struct.pack(">BH", tag, len(name)) + name + struct.pack(">H", len(data)) + data


def document(body):
    # Attributes may contain arbitrary binary data, including the end tag.
    pos = 8
    while pos < len(body):
        tag = body[pos]
        pos += 1
        if tag == 3:
            return body[pos:]
        if tag >= 16:
            for _ in range(2):
                length, = struct.unpack_from(">H", body, pos)
                pos += 2 + length
    raise ValueError("missing IPP end-of-attributes")


class Printer(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/ipp/print" or self.headers.get_content_type() != "application/ipp":
            self.send_error(400, "Unexpected print destination or content type")
            return
        body = self.rfile.read(int(self.headers["Content-Length"]))
        operation, = struct.unpack_from(">H", body, 2)
        if operation not in (2, 11):
            self.send_error(400, "Unsupported IPP operation")
            return
        data = body[:2] + b"\x00\x00" + body[4:8] + b"\x01"
        data += attr(0x47, "attributes-charset", b"utf-8")
        data += attr(0x48, "attributes-natural-language", b"en")
        if operation == 2:
            self.server.jobs += 1
            job = self.server.jobs
            (self.server.directory / f"{job}.bin").write_bytes(document(body))
            (self.server.directory / f"{job}.ipp").write_bytes(body)
            data += b"\x02" + attr(0x21, "job-id", struct.pack(">I", job))
            data += attr(0x23, "job-state", struct.pack(">I", self.server.job_state))
        else:
            data += b"\x04" + attr(0x42, "printer-name", b"Local Printer")
            data += attr(0x23, "printer-state", struct.pack(">I", 3))
            data += attr(0x22, "printer-is-accepting-jobs", b"\x01")
            data += attr(0x49, "document-format-supported", b"image/png")
            data += attr(0x49, "", b"image/jpeg")
        if operation == 2 and self.server.reject:
            data = data[:2] + b"\x04\x0a" + data[4:]
        data += b"\x03"
        self.send_response(200)
        self.send_header("Content-Type", "application/ipp")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--job-state", type=int, default=9)
    parser.add_argument("--config", action="store_true")
    parser.add_argument("--reject", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("command", nargs="+")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with http.server.HTTPServer(("127.0.0.1", 0), Printer) as printer:
        printer.directory = args.output
        printer.jobs = 0
        printer.job_state = args.job_state
        printer.reject = args.reject
        url = f"ipp://127.0.0.1:{printer.server_port}/ipp/print"
        thread = threading.Thread(target=printer.serve_forever, daemon=True)
        thread.start()
        try:
            command = args.command
            options = ["--ipp-uri", url]
            if args.config:
                config = args.output / "unjw.config.json"
                config.write_text(json.dumps({command[1]: options}))
                options = ["--config", str(config)]
            result = subprocess.run(command[:2] + options + command[2:])
        finally:
            printer.shutdown()
            thread.join()
        raise SystemExit(result.returncode)
