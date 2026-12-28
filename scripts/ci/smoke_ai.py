"""Offline end-to-end smoke of the experimental CLI with a local synthetic API.

No real inference, account, provider, prompt or credential is used.
"""
import http.server
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading


ROOT = Path(__file__).resolve().parents[2]
SOURCE = "project/programa.abs"
KEY = "SYNTHETIC_ONLY_NOT_A_REAL_KEY"
KEY_ENV = "ABSOLUTA_CI_AI_KEY"
MODEL = "synthetic/model"
INPUT = b"id,texto\n0001,invoice\n0002,technical\n0003,\n"
EXPECTED = (
    b"id,texto,categoria,categoria_status,categoria_reason\n"
    b"0001,invoice,Financeiro,valid,none\n"
    b"0002,technical,Suporte,valid,none\n"
    b"0003,,Outros,fallback,empty_input\n"
)
PROGRAM = '''read chamados from: "entrada/chamados.csv" columns:
    text id
    text texto
classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
save classificados to: "saida/classificados.csv"
'''
GRANTS = ("-r", "entrada", "-w", "saida")


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        server = self.server
        try:
            require(self.path == "/v1/chat/completions", "unexpected API path")
            require(self.headers.get("Authorization") == "Bearer " + KEY, "wrong authorization")
            require(self.headers.get("Content-Type") == "application/json", "wrong content type")
            length = int(self.headers["Content-Length"])
            require(0 < length < 65536, "unbounded request")
            raw = self.rfile.read(length)
            request = json.loads(raw)
            require(request["model"] == MODEL, "wrong model")
            require(request["stream"] is False, "unexpected streaming")
            require(request["response_format"] == {"type": "json_object"}, "wrong response format")
            require("tools" not in request, "unexpected tool access")
            require(KEY not in raw.decode() and "0001" not in raw.decode()
                    and "0002" not in raw.decode() and "0003" not in raw.decode(),
                    "unexpected outgoing data")
            messages = request["messages"]
            require(len(messages) == 2 and messages[1]["role"] == "user", "unexpected messages")
            text = messages[1]["content"]
            require(text in ("invoice", "technical"), "unexpected text")
            server.calls.append(text)
            if server.fail:
                self.send_response(429)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            category = "Financeiro" if text == "invoice" else "Suporte"
            payload = json.dumps({
                "object": "chat.completion",
                "model": MODEL,
                "choices": [{"index": 0, "finish_reason": "stop", "message": {
                    "role": "assistant", "content": json.dumps({"category": category})
                }}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15},
            }).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
        except Exception:
            server.wire_error = True
            self.send_response(400)
            self.send_header("Content-Length", "0")
            self.end_headers()


def fixture(root, name):
    anchor = root / name
    (anchor / "project/entrada").mkdir(parents=True)
    (anchor / "project/saida").mkdir()
    (anchor / SOURCE).write_text(PROGRAM, encoding="utf-8")
    (anchor / "project/entrada/chamados.csv").write_bytes(INPUT)
    return anchor


def run(binary, anchor, env, *args, expected=0):
    result = subprocess.run(
        [str(binary), *args], cwd=anchor, env=env, capture_output=True,
        encoding="utf-8", errors="replace", timeout=35, check=False,
    )
    require(KEY not in result.stdout and KEY not in result.stderr, "credential leaked")
    require(result.returncode == expected,
            f"exit {result.returncode}, expected {expected}, stderr={result.stderr!r}")
    if expected:
        require(not result.stdout, "rejected run emitted output")
        return result.stderr
    require(not result.stderr, "successful run emitted stderr")
    return result.stdout


def main():
    binary = ROOT / "target/release" / ("absoluta.exe" if os.name == "nt" else "absoluta")
    require(binary.is_file(), "Build the experimental release executable first")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.calls = []
    server.fail = False
    server.wire_error = False
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        with tempfile.TemporaryDirectory(prefix="absoluta-ai-smoke-") as tmp:
            root = Path(tmp)
            config = root / "config"
            config.mkdir()
            env = os.environ.copy()
            for name in ("APPDATA", "XDG_CONFIG_HOME", "HOME"):
                env[name] = str(config)
            env[KEY_ENV] = KEY
            anchor = fixture(root, "success")
            url = f"http://127.0.0.1:{server.server_port}/v1"
            run(binary, anchor, env, "set", "ai", "custom", "--model", MODEL,
                "--url", url, "--key-env", KEY_ENV)
            run(binary, anchor, env, "files", "init", SOURCE)
            output = anchor / "project/saida/classificados.csv"
            require("ABS-CAP-001" in run(binary, anchor, env, SOURCE, *GRANTS,
                "--ai", "local", expected=4), "profile mismatch was not denied")
            missing = env.copy()
            del missing[KEY_ENV]
            require("ABS-CAP-001" in run(binary, anchor, missing, SOURCE, *GRANTS,
                "--ai", "custom", expected=4), "missing credential was not denied")
            run(binary, anchor, env, SOURCE, "-r", "entrada", "--ai", "custom", expected=4)
            policy = anchor / "policy.toml"
            base = 'policy_version = 1\n[fs]\nread_roots = ["entrada"]\nwrite_roots = ["saida"]\n'
            policy.write_text(base, encoding="utf-8")
            run(binary, anchor, env, SOURCE, *GRANTS, "--ai", "custom", "--policy",
                "policy.toml", expected=4)
            require(not server.calls and not output.exists(), "denial caused an effect")
            require("Runs: 0/16" in run(binary, anchor, env, "files", "status", SOURCE),
                    "denial reserved a run")
            policy.write_text(base + '[ai]\nproviders = ["custom"]\n', encoding="utf-8")
            run(binary, anchor, env, SOURCE, *GRANTS, "--ai", "custom", "--policy", "policy.toml")
            require(output.read_bytes() == EXPECTED, "wrong typed CSV output")
            require(server.calls == ["invoice", "technical"], "wrong call sequence")
            require((anchor / "project/entrada/chamados.csv").read_bytes() == INPUT, "input changed")
            status = run(binary, anchor, env, "files", "status", SOURCE)
            require("sealed-completed" in status and "fs.write.new: confirmed" in status,
                    "run was not sealed")
            run(binary, anchor, env, SOURCE, *GRANTS, "--ai", "custom", expected=3)
            require(output.read_bytes() == EXPECTED, "no-clobber violated")
            require(server.calls == ["invoice", "technical"] * 2, "unexpected retry or calls")

            failed = fixture(root, "failure")
            run(binary, failed, env, "files", "init", SOURCE)
            server.fail = True
            error = run(binary, failed, env, SOURCE, *GRANTS, "--ai", "custom", expected=3)
            require("ABS-" in error and not server.wire_error, "unexpected protocol failure")
            require(server.calls == ["invoice", "technical"] * 2 + ["invoice"],
                    "transport failure retried or continued")
            require(not (failed / "project/saida/classificados.csv").exists(), "failure published output")
            status = run(binary, failed, env, "files", "status", SOURCE)
            require("sealed-stopped" in status and "fs.write.new" not in status,
                    "failed run journal did not match")
            require(KEY not in (config / "absoluta/ai-profile.toml").read_text(),
                    "credential persisted")
            print("PASS: custom CLI loopback, policy, grants, output, failure, no retry, no-clobber and journal")
    finally:
        server.shutdown()
        thread.join(timeout=2)
        server.server_close()


if __name__ == "__main__":
    main()
