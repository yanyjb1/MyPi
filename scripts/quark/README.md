# adapters/quark

A quark drive client for mypi: authorize this machine once, then list a folder, download a file, upload a file, share one of yours, or fold someone else's link into your drive. Python 3.10 or newer, httpx the only dependency.

## Usage

1. `python3 adapters/quark/app.py login` prints a browser link and waits; confirm there and the tokens land in `token.txt` beside the code. `login --code <code>` finishes with a code copied out of the browser instead.
2. `ls [PATH]` lists one folder's direct children, `ls --fid <FID>` names the folder by id. Nothing is walked any deeper.
3. `download <FID> <PATH>` saves one file; `--url` prints the direct link and the cookie header instead, for an outside downloader.
4. `upload <LOCAL> --folder <PATH>` sends one local file, in the parts the server sizes; `--create` makes the folder on the way.
5. `share <FID>...` makes a link; `--public` is open to anyone, otherwise the link asks for a passcode. `link <URL>` looks inside someone else's link, `saveas <URL> --folder <PATH>` folds it into your drive.
6. `whoami` names the authorized account, `logout` forgets it.

Every verb prints one json document on stdout; progress and failures go to stderr.

## 设计

1. `client.py` is the only road out: it signs, carries the device query, refreshes the token once per run, and turns the server's answers into errors.
2. `files.py` walks the drive and moves bytes; `share.py` makes links and takes them in; `login.py` is the one-time handshake; `tokens.py` is the one file that survives a run.
3. The upload proof slices the file at an offset derived from a seed, so the request is signed before its body is built; that is why the transport hands out a signature on request.
4. A rotated refresh token is single use, so a second refresh in one run is refused outright rather than retried.