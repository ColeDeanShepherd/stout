#!/bin/sh
# Builds a Stout web program, serves it locally, and opens it in the browser.
# Usage: web/run.sh [program.stout]   (set PORT to change the port)
set -eu

web=$(dirname "$0")
# The wasm target comes from rustup, which may not be on PATH yet.
PATH="$HOME/.cargo/bin:$PATH" "$web/build.sh" "$@"

exec python3 - "$web/../dist" "${PORT:-8000}" <<'EOF'
import functools, http.server, sys, webbrowser

directory, port = sys.argv[1], int(sys.argv[2])
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=directory)
# The port is bound before the browser opens, so the page is ready to be served.
with http.server.ThreadingHTTPServer(("127.0.0.1", port), handler) as server:
    url = f"http://127.0.0.1:{port}/"
    print(f"Serving {url} (Ctrl+C to stop)", flush=True)
    webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
EOF
