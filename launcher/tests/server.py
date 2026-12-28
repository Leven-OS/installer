#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pretends to be the place where Leven OS is published: server.py <folder> <port>.
A file named cut in the folder drops the connection after so many bytes, a file named slow waits after every megabyte."""
import http.server, os, sys, time
folder = sys.argv[1]
class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = os.path.join(folder, os.path.basename(self.path))
        if not os.path.isfile(path): return self.send_error(404)
        size = os.path.getsize(path); start = int((self.headers.get("Range") or "bytes=0-")[6:].split("-")[0])
        self.send_response(206 if start else 200); self.send_header("Content-Length", str(size - start))
        if start: self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
        self.end_headers(); sent = 0
        with open(path, "rb") as f:
            f.seek(start)
            while piece := f.read(1 << 20):
                cut = os.path.join(folder, "cut")
                if path.endswith(".iso") and os.path.exists(cut) and sent >= int(open(cut).read()): os.remove(cut); return self.connection.close()
                try: self.wfile.write(piece)
                except OSError: return
                sent += len(piece)
                if path.endswith(".iso") and os.path.exists(os.path.join(folder, "slow")): time.sleep(.15)
    def log_message(self, *a): print(self.path, self.headers.get("Range"), flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[2])), Handler).serve_forever()
