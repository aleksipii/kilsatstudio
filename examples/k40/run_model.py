#!/usr/bin/env python3
"""Run the K40 cases through a local llama.cpp server and record the raw answers.

Standard library only, no network beyond 127.0.0.1. Nothing here scores the
answers: `cargo test -p motion-script --test k40_eval` does that, without a model.

  python3 -I examples/k40/run_model.py --server <llama-server> --model <gguf> \
      --out examples/k40/model
"""
import argparse, hashlib, json, os, platform, re, signal, socket, subprocess, sys, tempfile, time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SEED = 40
EMOTION = {"type": "string", "enum": ["neutral", "happy", "sad", "surprised", "angry"]}
NAME = {"type": "string"}


def obj(kind, required, optional=None):
    properties = {"kind": {"const": kind}, **required, **(optional or {})}
    return {"type": "object", "properties": properties,
            "required": ["kind", *required], "additionalProperties": False}


SCHEMA = {
    "type": "object", "required": ["items"], "additionalProperties": False,
    "properties": {"items": {"type": "array", "maxItems": 48, "items": {"anyOf": [
        obj("scene", {"set": NAME}),
        obj("line", {"speaker": NAME, "text": NAME}, {"emotion": EMOTION}),
        obj("pause", {"seconds": {"type": "number"}}),
        obj("action", {"actor": NAME}, {"move_to": NAME, "look": NAME, "emotion": EMOTION}),
    ]}}},
}


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def call(url, body=None, timeout=600):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data, {"Content-Type": "application/json"})
    # No proxy: the request must never leave this machine.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=timeout) as response:
        return json.load(response)


def wired_bytes():
    """System-wide wired memory. Metal buffers are not counted in the process RSS."""
    text = subprocess.check_output(["vm_stat"], text=True)
    page = int(re.search(r"page size of (\d+)", text).group(1))
    return int(re.search(r"Pages wired down:\s+(\d+)", text).group(1)) * page


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    with open(os.path.join(HERE, "cases.json"), encoding="utf-8") as handle:
        cases = json.load(handle)["cases"]
    with open(os.path.join(HERE, "prompt.txt"), encoding="utf-8") as handle:
        prompt = handle.read()
    model_hash = sha256(args.model)
    os.makedirs(args.out, exist_ok=True)
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    flags = ["--offline", "--host", "127.0.0.1", "--port", str(port), "-c", "4096",
             "--parallel", "1", "--reasoning", "off", "--jinja", "--no-ui", "--cache-ram", "0",
             "-ngl", "all", "-lv", "4"]
    log = tempfile.NamedTemporaryFile("w+", suffix=".log", delete=False)
    wired_before = wired_bytes()
    started = time.monotonic()
    wrapper = subprocess.Popen(["/usr/bin/time", "-l", args.server, "-m", args.model, *flags],
                               stdout=log, stderr=subprocess.STDOUT)
    server_pid = None
    answers, rss, wired = [], [], []
    try:
        while True:
            if wrapper.poll() is not None or time.monotonic() - started > 300:
                raise SystemExit(f"server did not start, see {log.name}")
            try:
                if call(url + "/health", timeout=5).get("status") == "ok":
                    break
            except OSError:
                time.sleep(0.5)
        load_seconds = time.monotonic() - started
        server_pid = int(subprocess.check_output(["pgrep", "-P", str(wrapper.pid)]).split()[0])
        for case in cases:
            user = f"Characters: {', '.join(case['cast'])}\nText:\n{case['text']}"
            body = {
                "messages": [{"role": "system", "content": prompt},
                             {"role": "user", "content": user}],
                "temperature": 0, "seed": SEED, "max_tokens": 1024, "cache_prompt": False,
                "response_format": {"type": "json_schema",
                                    "json_schema": {"name": "items", "schema": SCHEMA}},
            }
            before = time.monotonic()
            reply = call(url + "/v1/chat/completions", body)
            wall = time.monotonic() - before
            rss.append(int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(server_pid)])))
            wired.append(wired_bytes())
            choice, timings = reply["choices"][0], reply.get("timings", {})
            answers.append({
                "id": case["id"], "finish_reason": choice.get("finish_reason"),
                "content": choice["message"]["content"], "seconds": round(wall, 2),
                "prompt_tokens": timings.get("prompt_n"),
                "output_tokens": timings.get("predicted_n"),
            })
            print(f"{case['id']}: {wall:.1f} s", flush=True)
    finally:
        # Stop only the server started above; `time` then prints its report.
        if wrapper.poll() is None:
            if server_pid is None:
                found = subprocess.run(["pgrep", "-P", str(wrapper.pid)], capture_output=True)
                server_pid = int(found.stdout.split()[0]) if found.stdout else None
            if server_pid:
                os.kill(server_pid, signal.SIGINT)
            try:
                wrapper.wait(timeout=60)
            except subprocess.TimeoutExpired:
                if server_pid:
                    os.kill(server_pid, signal.SIGKILL)
                wrapper.wait()
    log.seek(0)
    text = log.read()

    def reported(label):
        found = re.search(r"(\d+)\s+" + label, text)
        return int(found.group(1)) if found else None

    def sysctl(name):
        return subprocess.check_output(["sysctl", "-n", name], text=True).strip()

    offload = re.search(r"offloaded (\d+/\d+) layers to GPU", text)
    run = {
        "model_file": os.path.basename(args.model), "model_sha256": model_hash,
        "runtime": re.sub(r"\s+", " ", subprocess.run(
            [args.server, "--version"], capture_output=True, text=True).stderr).strip(),
        "flags": " ".join(f for f in flags if f != str(port)).replace("--port ", ""),
        "seed": SEED,
        "machine": sysctl("machdep.cpu.brand_string"),
        "ram_bytes": int(sysctl("hw.memsize")),
        "macos": platform.mac_ver()[0],
        "load_seconds": round(load_seconds, 1),
        "peak_rss_bytes": reported("maximum resident set size"),
        "peak_footprint_bytes": reported("peak memory footprint"),
        "sampled_rss_kib_max": max(rss),
        "gpu_layers": offload.group(1) if offload else None,
        "system_wired_before_bytes": wired_before,
        "system_wired_max_bytes": max(wired),
    }
    for name, value in (("run.json", run), ("answers.json", answers)):
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as handle:
            json.dump(value, handle, ensure_ascii=False, indent=1)
            handle.write("\n")
    print(f"server log: {log.name}")


if __name__ == "__main__":
    sys.exit(main())
