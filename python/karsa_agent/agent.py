"""Loop LLM berbasis JSON Lines. Tool selalu dieksekusi oleh proses Rust."""
import json
import re
import sys
import threading
from html.parser import HTMLParser
import time
import urllib.error
import urllib.request

TOOLS = [
    ("read_file", "Baca isi file dengan nomor baris", {"path": {"type": "string"}}, ["path"]),
    ("write_file", "Buat atau timpa file teks", {"path": {"type": "string"}, "content": {"type": "string"}}, ["path", "content"]),
    ("edit_file", "Ganti satu potong teks unik di file", {"path": {"type": "string"}, "old": {"type": "string"}, "new": {"type": "string"}}, ["path", "old", "new"]),
    ("list_files", "Daftar file/folder dalam direktori", {"path": {"type": "string"}, "recursive": {"type": "boolean"}}, ["path"]),
    ("search_files", "Cari teks dalam file proyek", {"query": {"type": "string"}, "path": {"type": "string"}}, ["query"]),
    ("bash", "Jalankan perintah shell di working directory", {"command": {"type": "string"}, "timeout": {"type": "integer"}}, ["command"]),
]


def tool_schemas():
    out = []
    for name, desc, props, required in TOOLS:
        out.append({
            "type": "function",
            "function": {
                "name": name, "description": desc,
                "parameters": {"type": "object", "properties": props, "required": required},
            },
        })
    return out


_OUT_LOCK = threading.Lock()


def emit(kind, **kw):
    obj = {"type": kind}
    obj.update(kw)
    with _OUT_LOCK:
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()


def get_json(url, headers):
    req = urllib.request.Request(url, method="GET", headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:600]
        raise RuntimeError(f"HTTP {e.code}: {detail}") from e


def list_models(p):
    base = p.get("base_url", "").rstrip("/")
    key = p.get("api_key") or ""
    if p.get("provider_kind") == "anthropic":
        headers = {"anthropic-version": "2023-06-01"}
        if key:
            headers["x-api-key"] = key
        data = get_json(base + "/models?limit=1000", headers)
    else:
        headers = {"Authorization": "Bearer " + key} if key else {}
        data = get_json(base + "/models", headers)
    ids = sorted({str(x.get("id")) for x in data.get("data", []) if isinstance(x, dict) and x.get("id")})
    return ids


class _TextHTML(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts = []
        self.skip = 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style", "noscript"):
            self.skip += 1
        if not self.skip and tag in ("p", "div", "br", "li", "tr", "section", "article", "h1", "h2", "h3"):
            self.parts.append("\n")

    def handle_endtag(self, tag):
        if tag in ("script", "style", "noscript") and self.skip:
            self.skip -= 1

    def handle_data(self, data):
        if not self.skip and data.strip():
            self.parts.append(data.strip() + " ")

    def text(self):
        raw = "".join(self.parts)
        lines = [" ".join(line.split()) for line in raw.splitlines()]
        return "\n".join(line for line in lines if line)


def fetch_url(url):
    if not (url.startswith("http://") or url.startswith("https://")):
        raise ValueError("URL harus diawali http:// atau https://")
    req = urllib.request.Request(url, headers={"User-Agent": "Karsa/0.3 (+terminal coding agent)"})
    with urllib.request.urlopen(req, timeout=20) as resp:
        content_type = resp.headers.get("Content-Type", "")
        chunks = []
        total = 0
        while True:
            chunk = resp.read(min(65536, 2_000_000 - total))
            if not chunk:
                break
            chunks.append(chunk)
            total += len(chunk)
            if total >= 2_000_000:
                break
    raw = b"".join(chunks).decode("utf-8", "replace")
    if "html" in content_type.lower() or "<html" in raw[:1000].lower():
        parser = _TextHTML()
        parser.feed(raw)
        text = parser.text()
    else:
        text = raw
    limit = 40_000
    return text[:limit] + ("\n...[dipotong setelah 40.000 karakter]" if len(text) > limit else "")


def run_fetch(msg):
    url = str(msg.get("url", ""))
    try:
        text = fetch_url(url)
        emit("fetch_result", url=url, text=text, ok=True, error="")
    except Exception as e:
        emit("fetch_result", url=url, text="", ok=False, error=str(e))


def post_json(url, payload, headers):
    data = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(url, data=data, method="POST", headers={"Content-Type": "application/json", **headers})
    try:
        with urllib.request.urlopen(req, timeout=180) as resp:
            return json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:1200]
        raise RuntimeError(f"HTTP {e.code}: {detail}") from e


def user_content(text, images):
    """Format OpenAI untuk pesan berisi foto; tanpa foto tetap string biasa."""
    if not images:
        return text
    return [{"type": "text", "text": text}] + [{"type": "image_url", "image_url": {"url": u}} for u in images]


def plain_text(content):
    if isinstance(content, list):
        return "".join(x.get("text", "") for x in content if isinstance(x, dict))
    return str(content or "")


def anthropic_content(content):
    if not isinstance(content, list):
        return content
    blocks = []
    for part in content:
        if part.get("type") == "image_url":
            head, data = part["image_url"]["url"].split(";base64,", 1)
            blocks.append({"type": "image", "source": {"type": "base64", "media_type": head[5:], "data": data}})
        else:
            blocks.append({"type": "text", "text": part.get("text", "")})
    return blocks


def anthropic_messages(messages):
    out = []
    for m in messages:
        role = m.get("role")
        if role == "tool":
            block = {"type": "tool_result", "tool_use_id": m.get("tool_call_id", ""), "content": m.get("content", "")}
            if out and out[-1]["role"] == "user" and isinstance(out[-1]["content"], list):
                out[-1]["content"].append(block)
            else:
                out.append({"role": "user", "content": [block]})
            continue
        if role == "assistant" and m.get("tool_calls"):
            blocks = []
            if m.get("content"):
                blocks.append({"type": "text", "text": m["content"]})
            for call in m["tool_calls"]:
                fn = call.get("function", {})
                try:
                    inp = json.loads(fn.get("arguments") or "{}")
                except ValueError:
                    inp = {}
                blocks.append({"type": "tool_use", "id": call.get("id", ""), "name": fn.get("name", ""), "input": inp})
            out.append({"role": "assistant", "content": blocks})
        else:
            content = m.get("content") or ""
            out.append({"role": role, "content": anthropic_content(content)})
    return out


class Agent:
    def __init__(self):
        self.messages = []
        self.cancelled = False
        self.last_raw_assistant = {}
        self.usage = {"input": 0, "output": 0, "requests": 0}

    def record_usage(self, usage):
        if not isinstance(usage, dict):
            return
        inp = usage.get("input_tokens", usage.get("prompt_tokens", 0)) or 0
        out = usage.get("output_tokens", usage.get("completion_tokens", 0)) or 0
        self.usage["input"] += int(inp)
        self.usage["output"] += int(out)
        self.usage["requests"] += 1

    def call_llm(self, p, use_tools=True):
        kind = p.get("provider_kind", "openai")
        base = p.get("base_url", "").rstrip("/")
        model = p.get("model", "")
        key = p.get("api_key") or ""
        system = p.get("system", "")
        if kind == "anthropic":
            payload = {
                "model": model, "max_tokens": 4096, "system": system,
                "messages": anthropic_messages(self.messages),
            }
            if use_tools:
                payload["tools"] = [
                    {"name": t["function"]["name"], "description": t["function"]["description"], "input_schema": t["function"]["parameters"]}
                    for t in tool_schemas()
                ]
            headers = {"anthropic-version": "2023-06-01"}
            if key:
                headers["x-api-key"] = key
            data = post_json(base + "/messages", payload, headers)
            self.record_usage(data.get("usage"))
            text_parts, calls = [], []
            for b in data.get("content", []):
                if b.get("type") == "text":
                    text_parts.append(b.get("text", ""))
                elif b.get("type") == "tool_use":
                    calls.append({"id": b.get("id", ""), "type": "function", "function": {"name": b.get("name", ""), "arguments": json.dumps(b.get("input", {}))}})
            return "\n".join(text_parts), calls
        body = {
            "model": model,
            "messages": [{"role": "system", "content": system}] + self.messages,
        }
        if p.get("temperature") is not None:
            body["temperature"] = p["temperature"]
        if use_tools:
            body["tools"] = tool_schemas()
            body["tool_choice"] = "auto"
        headers = {"Authorization": "Bearer " + key} if key else {}
        data = post_json(base + "/chat/completions", body, headers)
        self.record_usage(data.get("usage"))
        choices = data.get("choices") or []
        if not choices:
            raise RuntimeError("respons provider tidak berisi choices")
        msg = choices[0].get("message") or {}
        content = msg.get("content") or ""
        if isinstance(content, list):
            content = "".join(x.get("text", "") for x in content if isinstance(x, dict))
        calls = msg.get("tool_calls") or []
        self.last_raw_assistant = msg if isinstance(msg, dict) else {}
        return content, calls

    def wait_tool(self, call_id):
        while True:
            line = sys.stdin.readline()
            if not line:
                raise RuntimeError("koneksi Rust tertutup")
            try:
                msg = json.loads(line)
            except ValueError:
                continue
            t = msg.get("type")
            if t == "tool_result" and msg.get("id") == call_id:
                return str(msg.get("result", ""))
            if t == "cancel":
                self.cancelled = True
                raise RuntimeError("dibatalkan pengguna")
            if t == "shutdown":
                raise SystemExit(0)

    def chat(self, p):
        text = p.get("text", "")
        images = p.get("images") or []
        self.cancelled = False
        if p.get("provider_kind") == "mock":
            reply = (
                "Mode **Mock** aktif, jadi belum ada model sungguhan yang dipanggil.\n\n"
                "Pesanmu: `" + text.replace("`", "'")[:300] + "`\n\n"
                "Gunakan `/connect` untuk memilih provider dan menyimpan API key, lalu `/models` untuk memilih model."
            )
            if images:
                reply += f"\n\nFoto diterima: {len(images)}"
            self.messages.append({"role": "user", "content": user_content(text, images)})
            self.messages.append({"role": "assistant", "content": reply})
            emit("assistant", text=reply)
            emit("turn_done", reply=reply, messages=self.messages, usage=self.usage)
            return
        sent = {"role": "user", "content": user_content(text, images)}
        self.messages.append(sent)
        reply = ""
        try:
            max_turns = int(p.get("max_tool_turns") or 24)
            for _ in range(max(1, min(max_turns, 100))):
                content, calls = self.call_llm(p)
                if not calls:
                    # Model reasoning kadang menyertakan <think> atau tidak mengirim teks sama sekali.
                    content = re.sub(r"(?s)^\s*<think>.*?</think>", "", content).strip()
                    if not content:
                        content = "(Model tidak mengirim teks balasan. Kirim \"lanjutkan\" atau ganti model lewat /models.)"
                    reply = content
                    self.messages.append({"role": "assistant", "content": content})
                    emit("assistant", text=content)
                    break
                stored = dict(self.last_raw_assistant)
                stored["role"] = "assistant"
                stored["content"] = content
                stored["tool_calls"] = calls
                self.messages.append(stored)
                for call in calls:
                    call_id = call.get("id") or str(time.time_ns())
                    fn = call.get("function", {})
                    name = fn.get("name", "")
                    try:
                        args = json.loads(fn.get("arguments") or "{}")
                    except ValueError:
                        args = {}
                    emit("tool_call", id=call_id, name=name, args=args)
                    result = self.wait_tool(call_id)
                    self.messages.append({"role": "tool", "tool_call_id": call_id, "name": name, "content": result[:60000]})
            else:
                raise RuntimeError(f"batas {max_turns} putaran tool tercapai; pecah tugas menjadi lebih kecil")
        except SystemExit:
            raise
        except Exception as e:
            reply = ""
            error = str(e)
            if images:
                # Buang fotonya agar percakapan tidak macet di model yang tidak bisa melihat gambar.
                sent["content"] = text
                error += "\nFoto dikeluarkan dari riwayat. Pastikan model aktif mendukung gambar (/models)."
            emit("turn_error", error=error)
            emit("turn_done", reply="", messages=self.messages)
            return
        emit("turn_done", reply=reply, messages=self.messages, usage=self.usage)

    def compact(self, p):
        if not self.messages:
            emit("compact_done", messages=[], text="Tidak ada percakapan untuk diringkas.")
            return
        old, tail = self.messages[:-6], self.messages[-6:]
        transcript = "\n".join(f"{m.get('role')}: {plain_text(m.get('content'))[:1500]}" for m in old)[-24000:]
        prompt = "Ringkas konteks percakapan coding ini secara padat. Pertahankan keputusan, path file, error, dan pekerjaan yang belum selesai.\n\n" + transcript
        saved = self.messages
        self.messages = [{"role": "user", "content": prompt}]
        try:
            if p.get("provider_kind") == "mock":
                summary = prompt[:8000]
            else:
                summary, _ = self.call_llm(p, use_tools=False)
        except Exception:
            summary = transcript[-10000:]
        finally:
            self.messages = saved
        self.messages = [{"role": "user", "content": "[Ringkasan konteks sebelumnya]\n" + summary}] + tail
        emit("compact_done", messages=self.messages, text=f"Konteks diringkas ({len(saved)} → {len(self.messages)} pesan).")


def main():
    agent = Agent()
    emit("ready")
    for line in sys.stdin:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        t = msg.get("type")
        try:
            if t == "chat.send":
                agent.chat(msg)
            elif t == "session.set":
                agent.messages = list(msg.get("messages") or [])
                u = msg.get("usage")
                if isinstance(u, dict):
                    agent.usage = {"input": int(u.get("input", 0) or 0), "output": int(u.get("output", 0) or 0), "requests": int(u.get("requests", 0) or 0)}
            elif t == "compact":
                agent.compact(msg)
            elif t == "models.list":
                try:
                    emit("models_result", provider=msg.get("request_provider", ""), models=list_models(msg), error="")
                except Exception as e:
                    emit("models_result", provider=msg.get("request_provider", ""), models=[], error=str(e))
            elif t == "web.fetch":
                threading.Thread(target=run_fetch, args=(msg,), daemon=True).start()
            elif t == "shutdown":
                break
        except SystemExit:
            break
        except Exception as e:
            emit("turn_error", error=str(e))
            emit("turn_done", reply="", messages=agent.messages)
