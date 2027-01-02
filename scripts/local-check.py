#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Whether a built program works as a library on this computer: `scripts/local-check.py target/release/notenwart`. Starts it
as an app does (docs/rfc/0002-on-one-device.md), twice, with an invented library in a folder that is gone afterwards: signs
in, adds a work with a PDF, takes the library out, and ends it. Python's standard library alone."""

import http.client
import io
import json
import queue
import secrets
import subprocess
import sys
import tempfile
import threading
import zipfile
from pathlib import Path

API = "/notenwart/api/v1"
PATIENCE = 120


def fail(message):
    sys.exit(f"local-check: {message}")


def pdf():
    """One page that says something."""
    text = b"BT /F1 24 Tf 60 760 Td (March) Tj ET"
    objects = [
        b"<</Type/Catalog/Pages 2 0 R>>",
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>",
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>",
        b"<</Length %d>>stream\n%s\nendstream" % (len(text), text),
    ]
    out, places = b"%PDF-1.4\n", []
    for number, each in enumerate(objects, 1):
        places.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, each)
    table = b"".join(b"%010d 00000 n \n" % place for place in places)
    end = b"trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % len(out)
    return out + b"xref\n0 6\n0000000000 65535 f \n" + table + end


class Program:
    def __init__(self, program, folder, key):
        self.secret = secrets.token_hex(32)
        arguments = [program, "local", "--app", "--dir", folder, "--port", "0"]
        self.child = subprocess.Popen(arguments, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.said = queue.Queue()
        threading.Thread(target=self.listen, daemon=True).start()
        greeting = {"secret": self.secret, "key": key, "name": "Ada", "library": "Mine", "language": "de"}
        self.child.stdin.write(json.dumps(greeting).encode() + b"\n")
        self.child.stdin.flush()
        state = {}
        while state.get("state") != "ready":
            state = self.hear()
            print(json.dumps(state))
            if state["state"] == "failed":
                self.child.kill()
                fail("it did not start")
        self.port = state["port"]
        self.token = None
        self.token = self.json("POST", "/local/session", {"secret": self.secret})["token"]

    def listen(self):
        for line in self.child.stdout:
            self.said.put(json.loads(line))
        self.said.put({"state": "failed", "message": "it ended"})

    def hear(self):
        try:
            return self.said.get(timeout=PATIENCE)
        except queue.Empty:
            self.child.kill()
            fail("it says nothing")

    def ask(self, method, path, body=None, kind="application/json"):
        headers = {"Content-Type": kind}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=PATIENCE)
        connection.request(method, path, body, headers)
        answer = connection.getresponse()
        content = answer.read()
        connection.close()
        if not 200 <= answer.status < 300:
            self.child.kill()
            fail(f"{method} {path}: {answer.status} {content[:300]!r}")
        return content

    def json(self, method, path, body=None):
        return json.loads(self.ask(method, API + path, body and json.dumps(body)))

    def end(self):
        self.child.stdin.close()
        try:
            code = self.child.wait(PATIENCE)
        except subprocess.TimeoutExpired:
            self.child.kill()
            fail("it does not end")
        if code:
            fail(f"it ended with {code}")


def main():
    if len(sys.argv) != 2:
        fail("usage: scripts/local-check.py PROGRAM")
    program = str(Path(sys.argv[1]).resolve())
    with tempfile.TemporaryDirectory() as place:
        folder, key = str(Path(place, "library")), secrets.token_hex(32)
        first = Program(program, folder, key)
        if b"/notenwart/assets/" not in first.ask("GET", "/notenwart/"):
            fail("the web app is not in it")
        work = first.json("POST", "/works", {"title": "March"})["id"]
        first.json("GET", "/works")
        uploaded = first.ask("POST", f"{API}/works/{work}/sources?name=March.pdf", pdf(), "application/pdf")
        if json.loads(uploaded).get("pages") != 1:
            fail(f"the PDF was not read: {uploaded[:300]!r}")
        first.end()

        second = Program(program, folder, key)
        if [each["title"] for each in second.json("GET", "/works")] != ["March"]:
            fail("the work is gone")
        library = zipfile.ZipFile(io.BytesIO(second.ask("GET", f"{API}/local/export")))
        if library.testzip() or len(library.namelist()) != 2:
            fail(f"the export has {library.namelist()}")
        second.end()
    print("it works")


main()
