#!/usr/bin/env python3
"""HAL392: a foreground WASM development session with explicit local builds."""

import argparse
import dataclasses
import fcntl
import hashlib
import json
import mimetypes
import os
from pathlib import Path, PurePosixPath
import re
import resource
import select
import shutil
import signal
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from types import MappingProxyType
from urllib.parse import unquote, urlsplit
import uuid


EXCLUDED = {".git", "target", "node_modules", "__pycache__", ".DS_Store"}


def contained(path, root):
    return path == root or root in path.parents


def executable(value):
    found = shutil.which(value)
    if not found:
        raise ValueError("required installed executable is unavailable: " + value)
    return str(Path(found).resolve())


@dataclasses.dataclass(frozen=True)
class Configuration:
    project: Path
    workspace: str
    package: str
    example: str
    out_name: str
    html: Path
    output: Path
    roots: tuple
    assets: tuple
    grip: str
    bindgen: str
    port: int

    @classmethod
    def load(cls, args):
        config_path = args.config.resolve(strict=True)
        data = json.loads(config_path.read_text())
        project = (config_path.parent / data["project"]).resolve(strict=True)
        halcyon = (project / data["halcyon"]).resolve(strict=True)
        if not re.fullmatch(r"workspace_[0-9a-f]{32}", args.workspace):
            raise ValueError("--workspace must be the exact registered Grip WorkspaceId")
        for key in ("package", "example", "out_name"):
            if not re.fullmatch(r"[A-Za-z0-9_-]+", data[key]):
                raise ValueError("invalid " + key)
        allowed = (project, halcyon)

        def source(value):
            path = (project / value).resolve(strict=True)
            if not any(contained(path, root) for root in allowed):
                raise ValueError("input is outside the declared project/Halcyon roots: " + value)
            return path

        html = source(data["html"])
        if "<base" in html.read_text().lower():
            raise ValueError("the HTML template already declares a base URL")
        if data["out_name"] + ".js" not in html.read_text():
            raise ValueError("HTML must load the declared wasm-bindgen JavaScript name")
        output = (project / data["output"]).resolve()
        target = project / "target"
        if output == target or not contained(output, target):
            raise ValueError("output must be a dedicated directory beneath project/target")
        assets = []
        for asset in data.get("assets", []):
            destination = PurePosixPath(asset["destination"])
            if destination.is_absolute() or ".." in destination.parts or not destination.parts:
                raise ValueError("asset destination must be a relative generation path")
            if destination.parts[0] in {"index.html", data["out_name"] + ".js", data["out_name"] + "_bg.wasm"}:
                raise ValueError("static asset collides with the generated application")
            assets.append((source(asset["source"]), destination))
        roots = [source(value) for value in data["watch"]]
        roots += [project / "Cargo.toml", project / "Cargo.lock", html]
        # These are the existing library's source/resource owners, not other consumers.
        roots += [halcyon / name for name in ("src", "Cargo.toml", "Cargo.lock", "build.rs", "assets")
                  if (halcyon / name).exists()]
        roots += [path for path, _ in assets]
        if any(contained(root, output) for root in roots):
            raise ValueError("generated output cannot be a watch input")
        port = args.port if args.port is not None else data.get("port", 8790)
        if not isinstance(port, int) or not 1 <= port <= 65535:
            raise ValueError("port must be in 1..65535")
        return cls(project, args.workspace, data["package"], data["example"], data["out_name"],
                   html, output, tuple(dict.fromkeys(roots)), tuple(assets),
                   executable(args.grip), executable(args.wasm_bindgen), port)


def inventory(config):
    """Discover inputs after kernel events or at build boundaries."""
    files, directories = set(), set()
    for root in config.roots:
        if root.parent.is_dir():
            directories.add(root.parent)
        if not root.exists():
            continue  # Parent vnode observes replacement/recovery of an explicit input.
        if root.is_file():
            files.add(root)
            continue
        for parent, children, names in os.walk(root, followlinks=False):
            parent = Path(parent)
            children[:] = [name for name in children if name not in EXCLUDED
                           and not contained(parent / name, config.output)]
            if any((parent / name).is_symlink() for name in children):
                raise ValueError("watch directories must use explicit canonical roots, not symlinks: " + str(parent))
            directories.add(parent)
            for name in names:
                path = parent / name
                if name in EXCLUDED:
                    continue
                if path.is_symlink():
                    raise ValueError("watch input is a symlink: " + str(path))
                files.add(path)
    return files, directories


def source_digest(config):
    files, _ = inventory(config)
    digest = hashlib.sha256()
    for path in sorted(files):
        try:
            content = path.read_bytes()
        except FileNotFoundError:
            continue  # An atomic save's directory event causes another scan.
        digest.update(os.fsencode(path))
        digest.update(b"\0")
        digest.update(hashlib.sha256(content).digest())
    return digest.hexdigest()


class FileEvents:
    def __init__(self, config, invalidated, failed):
        if not hasattr(select, "kqueue"):
            raise ValueError("this V1 requires the native macOS/BSD kqueue file watcher")
        self.config, self.failed = config, failed
        self.invalidated = invalidated
        self.queue = select.kqueue()
        self.read_fd, self.write_fd = os.pipe()
        self.queue.control([select.kevent(self.read_fd, filter=select.KQ_FILTER_READ,
                                         flags=select.KQ_EV_ADD)], 0)
        self.descriptors = {}
        self.ready = threading.Event()
        self.thread = threading.Thread(target=self.run, name="halcyon-file-events")
        self.stopped = False

    def sync(self):
        files, directories = inventory(self.config)
        paths = files | directories
        required = len(paths) + 128
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        if soft < required:
            if hard != resource.RLIM_INFINITY and hard < required:
                raise ValueError("file watcher needs %d descriptors; process hard limit is %d" % (required, hard))
            resource.setrlimit(resource.RLIMIT_NOFILE, (required, hard))
        for path, (fd, identity) in list(self.descriptors.items()):
            try:
                stat = path.stat()
                current = (stat.st_dev, stat.st_ino)
            except FileNotFoundError:
                current = None
            if path not in paths or current != identity:
                os.close(fd)
                del self.descriptors[path]
        # Attribute-only notifications are produced by ordinary reads here. They
        # must not turn compilation/snapshot reads into another source change.
        flags = (select.KQ_NOTE_WRITE | select.KQ_NOTE_EXTEND
                 | select.KQ_NOTE_RENAME | select.KQ_NOTE_DELETE | select.KQ_NOTE_REVOKE)
        for path in sorted(paths - self.descriptors.keys()):
            try:
                fd = os.open(path, os.O_RDONLY)
            except FileNotFoundError:
                continue
            stat = os.fstat(fd)
            self.descriptors[path] = (fd, (stat.st_dev, stat.st_ino))
            self.queue.control([select.kevent(fd, filter=select.KQ_FILTER_VNODE,
                                             flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                                             fflags=flags)], 0)

    def run(self):
        try:
            self.sync()
            self.ready.set()
            while not self.stopped:
                events = self.queue.control(None, 256, None)
                # Coalesce descriptor refreshes while counting every event batch.
                while events:
                    if self.stopped:
                        return
                    self.invalidated()
                    events = self.queue.control(None, 256, 0.15)
                self.sync()
        except Exception as error:
            self.failed(error)
            self.ready.set()
        finally:
            for fd, _ in self.descriptors.values():
                os.close(fd)
            self.queue.close()

    def request_stop(self):
        if not self.stopped:
            self.stopped = True
            os.write(self.write_fd, b"x")

    def close(self):
        self.request_stop()
        if self.thread.ident is not None:
            self.thread.join()
        else:
            self.queue.close()
        os.close(self.read_fd)
        os.close(self.write_fd)


@dataclasses.dataclass(frozen=True)
class Generation:
    identifier: str
    directory: Path
    files: object


class Session:
    def __init__(self, config):
        self.config = config
        self.condition = threading.Condition()
        self.stop = threading.Event()
        self.process = None
        self.build_requested = False
        self.event_epoch = 0
        self.attempt = 0
        self.active = None
        self.generations = {}
        self.state = "waiting"
        self.error = None
        self.bindgen_version = None
        self.root = config.output / ("session-" + uuid.uuid4().hex)
        self.root.mkdir(parents=True, mode=0o700)
        self.watcher = FileEvents(config, self.invalidated, self.watch_failed)
        self.worker = threading.Thread(target=self.builds, name="halcyon-web-build")
        self.server = None
        self.server_running = False
        self.fatal_error = None

    def request_build(self):
        with self.condition:
            if self.stop.is_set():
                return
            # One waiting explicit request is enough while an attempt is in flight.
            self.build_requested = True
            self.condition.notify_all()

    def read_commands(self, stdin_fd):
        while not self.stop.is_set():
            select.select([stdin_fd, self.watcher.read_fd], [], [])
            if self.stop.is_set():
                return
            command = os.read(stdin_fd, 4096)
            if not command:
                return
            if command == b"build\n":
                self.request_build()
            else:
                print("Type build and press Enter.", flush=True)

    def invalidated(self):
        with self.condition:
            self.event_epoch += 1

    def watch_failed(self, error):
        print("watch failed: " + str(error), file=sys.stderr, flush=True)
        self.fatal_error = error
        self.request_stop()

    def execute(self, argv, timeout, log):
        # Reuse Grip's native supervisor and death-of-owner watchdog. In particular,
        # stop signals this exact CLI PID, never its watchdog or a foreign group.
        command = "exec build timeout %d output raw -- %s" % (
            timeout, " ".join(json.dumps(str(arg)) for arg in argv))
        request = "in " + self.config.workspace + "\n" + command
        environment = dict(os.environ, CARGO_NET_OFFLINE="true")
        with self.condition:
            if self.stop.is_set():
                raise InterruptedError("session stopped")
            process = subprocess.Popen([self.config.grip, "x", request, "--output", "raw"],
                                       cwd=self.config.project, env=environment,
                                       start_new_session=True,
                                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                       stderr=subprocess.STDOUT)
            self.process = process
        output, _ = process.communicate()
        with self.condition:
            self.process = None
        text = output.decode("utf-8", errors="replace")
        log.write_bytes(output)
        result = re.search(r"^exit_code: (-?\d+)$", text, re.M)
        if process.returncode or not result or int(result[1]) != 0:
            detail = next((line[2:] for line in text.splitlines()
                           if re.match(r"\| error(?:\[|:)", line)), "Grip command failed")
            raise RuntimeError(detail + "; diagnostics: " + str(log))
        match = re.search(r"\[\[stdout\]\]\n(.*?)\[\[/stdout\]\]", text, re.S)
        return "\n".join(line[2:] for line in match[1].splitlines()
                         if line.startswith("| ") and line != "| (empty)") if match else ""

    def qualify(self):
        cwd = self.execute(["/bin/pwd", "-P"], 30, self.root / "workspace.log")
        if Path(cwd).resolve() != self.config.project:
            raise ValueError("Grip workspace does not identify the declared physical project")
        self.locked_bindgen_version()

    def locked_bindgen_version(self):
        packages = (self.config.project / "Cargo.lock").read_text().split("[[package]]")
        versions = [re.search(r'^version = "([^"]+)"', block, re.M)[1] for block in packages
                    if re.search(r'^name = "wasm-bindgen"$', block, re.M)]
        if len(versions) != 1:
            raise ValueError("Cargo.lock must declare one wasm-bindgen version")
        return "wasm-bindgen " + versions[0]

    def build(self, event_epoch):
        digest = source_digest(self.config)
        expected_version = self.locked_bindgen_version()
        attempt = self.root / ("attempt-%04d" % self.attempt)
        attempt.mkdir()
        print("build %d started" % self.attempt, flush=True)
        if self.bindgen_version is None:
            self.bindgen_version = self.execute([self.config.bindgen, "--version"], 30,
                                                attempt / "bindgen-version.log").strip()
        if self.bindgen_version != expected_version:
            raise ValueError("installed wasm-bindgen must exactly match the existing Cargo.lock")
        self.execute(["cargo", "build", "--offline", "--locked", "--target", "wasm32-unknown-unknown",
                      "--target-dir", self.config.project / "target", "-p", self.config.package,
                      "--example", self.config.example], 600, attempt / "build.log")
        stage = attempt / "generation"
        self.execute([self.config.bindgen, "--target", "web", "--out-dir", stage,
                      "--out-name", self.config.out_name,
                      self.config.project / "target/wasm32-unknown-unknown/debug/examples" /
                      (self.config.example + ".wasm")], 120, attempt / "bindgen.log")
        for source, destination in self.config.assets:
            paths = list(source.rglob("*")) if source.is_dir() else [source]
            if any(path.is_symlink() for path in paths):
                raise ValueError("declared static assets must be regular files, not symlinks")
            target = stage / destination
            if target.exists():
                raise ValueError("static asset would replace a generated file: " + str(destination))
            target.parent.mkdir(parents=True, exist_ok=True)
            if source.is_dir():
                shutil.copytree(source, target)
            else:
                shutil.copy2(source, target)
        identifier = uuid.uuid4().hex
        base = "/__hal_dev/g/" + identifier + "/"
        bootstrap = """<base href=%s>
<script>
(() => {
  const generation = %s;
  const changes = new EventSource('/__hal_dev/events');
  changes.addEventListener('generation', event => {
    if (JSON.parse(event.data).generation !== generation) location.reload();
  });
  addEventListener('pagehide', () => changes.close(), {once: true});
})();
</script>""" % (json.dumps(base), json.dumps(identifier))
        html = self.config.html.read_text()
        # Inline module imports are resolved from their script's base URL. Bind
        # the declared entry explicitly; never redirect an unqualified JS request
        # to whatever generation happens to be current when it arrives.
        module = self.config.out_name + ".js"
        html, entries = re.subn(r"(['\"])(?:\./)?" + re.escape(module) + r"\1",
                               lambda _match: json.dumps(base + module), html)
        if entries == 0:
            raise ValueError("HTML must reference the declared module with a relative quoted URL")
        anchor = re.search(r"<head\b[^>]*>", html, re.I) or re.search(r"<html\b[^>]*>", html, re.I)
        if not anchor or "<base" in html.lower():
            raise ValueError("HTML needs one ordinary document without a preexisting base URL")
        html = html[:anchor.end()] + "\n" + bootstrap + html[anchor.end():]
        (stage / "index.html").write_text(html)
        required = ["index.html", self.config.out_name + ".js", self.config.out_name + "_bg.wasm"]
        if any(not (stage / name).is_file() or not (stage / name).stat().st_size for name in required):
            raise ValueError("generation lacks complete HTML/JavaScript/WASM")
        files = {str(path.relative_to(stage).as_posix()): hashlib.sha256(path.read_bytes()).hexdigest()
                 for path in stage.rglob("*") if path.is_file()}
        # Compare the admitted input with both the current bytes and events seen during this attempt.
        current = source_digest(self.config)
        with self.condition:
            if self.stop.is_set():
                return
            if current != digest or event_epoch != self.event_epoch:
                self.state = "superseded"
                print("build %d superseded; keeping working generation" % self.attempt, flush=True)
                return
            final = self.root / ("generation-" + identifier)
            os.replace(stage, final)
            manifest = {"generation": identifier, "source": digest, "files": files}
            pointer = self.root / "current.next"
            pointer.write_text(json.dumps(manifest, sort_keys=True))
            os.replace(pointer, self.root / "current.json")
            generation = Generation(identifier, final, MappingProxyType(files))
            self.generations[identifier] = generation
            self.active = generation
            self.state, self.error = "ready", None
            self.condition.notify_all()
        print("published %s — http://127.0.0.1:%d/" % (identifier, self.config.port), flush=True)

    def builds(self):
        while not self.stop.is_set():
            with self.condition:
                self.condition.wait_for(lambda: self.stop.is_set() or self.build_requested)
                if self.stop.is_set():
                    return
                self.build_requested = False
                event_epoch = self.event_epoch
                self.attempt += 1
                self.state, self.error = "building", None
            try:
                self.build(event_epoch)
            except Exception as error:
                if not self.stop.is_set():
                    with self.condition:
                        self.state, self.error = "failed", str(error)
                    print("build %d failed; working generation preserved: %s" % (self.attempt, error),
                          file=sys.stderr, flush=True)

    def request_stop(self):
        with self.condition:
            self.stop.set()
            self.watcher.request_stop()
            if self.process is not None and self.process.poll() is None:
                try:
                    self.process.terminate()
                except ProcessLookupError:
                    pass
            self.condition.notify_all()

    def close(self):
        self.request_stop()
        self.watcher.close()
        if self.worker.ident is not None:
            self.worker.join()
        if self.server is not None:
            if self.server_running:
                self.server.shutdown()
            self.server.server_close()


def handler(session):
    class Assets(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_args):
            pass

        def send(self, status, data, content_type, generation=None, immutable=False):
            if status >= 400:
                print("HTTP %d %s" % (status, self.path), file=sys.stderr, flush=True)
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "public, max-age=31536000, immutable" if immutable else "no-store")
            if generation:
                self.send_header("X-Halcyon-Generation", generation)
            self.end_headers()
            try:
                self.wfile.write(data)
            except (BrokenPipeError, ConnectionResetError):
                pass

        def do_GET(self):
            path = unquote(urlsplit(self.path).path)
            if path == "/__hal_dev/events":
                return self.events()
            with session.condition:
                active = session.active
                status = {"state": session.state, "attempt": session.attempt,
                          "generation": active.identifier if active else None, "error": session.error,
                          "pid": os.getpid()}
            if path == "/__hal_dev/status":
                return self.send(200, json.dumps(status).encode(), "application/json")
            if path in ("/", "/index.html"):
                if active is None:
                    return self.send(503, b"Waiting for the first successful local build.\n", "text/plain")
                return self.send(200, (active.directory / "index.html").read_bytes(),
                                 "text/html; charset=utf-8", active.identifier)
            parts = path.split("/")
            if len(parts) >= 5 and parts[:3] == ["", "__hal_dev", "g"]:
                with session.condition:
                    generation = session.generations.get(parts[3])
                relative = "/".join(parts[4:])
                if generation and relative in generation.files:
                    mime = "application/wasm" if relative.endswith(".wasm") else (
                        mimetypes.guess_type(relative)[0] or "application/octet-stream")
                    return self.send(200, (generation.directory / relative).read_bytes(),
                                     mime, generation.identifier, True)
            self.send(404, b"Not a declared generation asset.\n", "text/plain")

        def events(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Connection", "close")
            self.end_headers()
            previous = None
            try:
                while not session.stop.is_set():
                    with session.condition:
                        session.condition.wait_for(
                            lambda: session.stop.is_set() or (session.active and
                                session.active.identifier != previous), timeout=15.0)
                        current = session.active
                    if session.stop.is_set():
                        break
                    if current and current.identifier != previous:
                        previous = current.identifier
                        self.wfile.write(("event: generation\ndata: " + json.dumps({"generation": previous}) + "\n\n").encode())
                    else:
                        self.wfile.write(b": keepalive\n\n")
                    self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError):
                pass
            self.close_connection = True

    return Assets


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("--workspace", required=True, help="registered Grip WorkspaceId of the project")
    parser.add_argument("--wasm-bindgen", required=True, help="installed wasm-bindgen matching Cargo.lock")
    parser.add_argument("--grip", default="grip")
    parser.add_argument("--port", type=int)
    args = parser.parse_args()
    if (sys.stdin is None or not sys.stdin.isatty()
            or os.tcgetpgrp(sys.stdin.fileno()) != os.getpgrp()):
        raise ValueError("start this session in a foreground interactive terminal to enter build commands")
    stdin_fd = sys.stdin.fileno()
    config = Configuration.load(args)
    config.output.mkdir(parents=True, exist_ok=True)
    with (config.output / ".session.lock").open("a+") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ValueError("another session owns this output directory")
        session = Session(config)
        # Bind before launching any build. An occupied listener is never replaced.
        host = None
        try:
            def stop(_signal, _frame):
                session.request_stop()
            signal.signal(signal.SIGINT, stop)
            signal.signal(signal.SIGTERM, stop)
            signal.signal(signal.SIGHUP, stop)
            server = ThreadingHTTPServer(("127.0.0.1", config.port), handler(session))
            server.daemon_threads = True
            session.server = server
            session.qualify()
            host = threading.Thread(target=server.serve_forever, name="halcyon-loopback")
            host.start()
            session.server_running = True
            session.watcher.thread.start()
            session.watcher.ready.wait()
            if not session.stop.is_set():
                session.worker.start()
                print("local dev session ready; type build and press Enter. Ctrl+C stops the session.",
                      flush=True)
                session.read_commands(stdin_fd)
        finally:
            session.close()
            if host is not None:
                host.join()
            print("local dev session stopped; Safari is untouched", flush=True)
        if session.fatal_error is not None:
            raise RuntimeError(str(session.fatal_error))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, RuntimeError) as error:
        print("web dev: " + str(error), file=sys.stderr)
        sys.exit(1)
