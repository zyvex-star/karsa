import contextlib
import io
import json
import unittest
from unittest.mock import patch

from karsa_agent.agent import Agent, anthropic_messages, fetch_url, list_models, tool_schemas, user_content


class AgentTests(unittest.TestCase):
    def test_mock_chat_preserves_messages(self):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            Agent().chat({"text": "halo", "provider_kind": "mock"})
        lines = [json.loads(line) for line in buf.getvalue().splitlines()]
        kinds = [x["type"] for x in lines]
        self.assertIn("assistant", kinds)
        self.assertEqual(lines[-1]["type"], "turn_done")
        self.assertEqual(len(lines[-1]["messages"]), 2)

    def test_anthropic_tool_history_converts_to_user_blocks(self):
        history = [
            {"role": "assistant", "content": "cek", "tool_calls": [{"id": "t1", "type": "function", "function": {"name": "read_file", "arguments": '{"path":"a"}'}}]},
            {"role": "tool", "tool_call_id": "t1", "content": "isi"},
        ]
        converted = anthropic_messages(history)
        self.assertEqual(converted[0]["role"], "assistant")
        self.assertEqual(converted[1]["role"], "user")
        self.assertEqual(converted[1]["content"][0]["type"], "tool_result")

    def test_tool_protocol_roundtrip(self):
        a = Agent()
        call = [{"id": "x", "type": "function", "function": {"name": "read_file", "arguments": "{}"}}]
        with patch.object(a, "call_llm", side_effect=[("cek", call), ("selesai", [])]), patch("sys.stdin", io.StringIO('{"type":"tool_result","id":"x","result":"isi file"}\n')):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                a.chat({"provider_kind": "openai"})
        self.assertEqual(a.messages[-1]["content"], "selesai")
        self.assertTrue(any(m.get("content") == "isi file" for m in a.messages if m.get("role") == "tool"))

    def test_tool_schemas_valid(self):
        self.assertEqual(len(tool_schemas()), 6)
        self.assertTrue(all(t["function"]["parameters"]["type"] == "object" for t in tool_schemas()))


    def test_local_openai_call_omits_empty_auth_and_auto_temperature(self):
        captured = {}
        def fake_post(url, body, headers):
            captured.update(url=url, body=body, headers=headers)
            return {"choices": [{"message": {"role": "assistant", "content": "ok"}}]}
        with patch("karsa_agent.agent.post_json", side_effect=fake_post):
            text, calls = Agent().call_llm({"provider_kind": "openai", "base_url": "http://localhost:11434/v1", "model": "qwen", "api_key": ""})
        self.assertEqual(text, "ok")
        self.assertEqual(calls, [])
        self.assertNotIn("Authorization", captured["headers"])
        self.assertNotIn("temperature", captured["body"])

    def test_list_models_sorts_unique_ids(self):
        with patch("karsa_agent.agent.get_json", return_value={"data": [{"id": "b"}, {"id": "a"}, {"id": "b"}]}) as g:
            ids = list_models({"provider_kind": "openai", "base_url": "http://x/v1", "api_key": "k"})
        self.assertEqual(ids, ["a", "b"])
        self.assertEqual(g.call_args[0][1]["Authorization"], "Bearer k")

    def test_usage_aggregates_openai_and_anthropic_shapes(self):
        a = Agent()
        a.record_usage({"prompt_tokens": 100, "completion_tokens": 20})
        a.record_usage({"input_tokens": 30, "output_tokens": 7})
        self.assertEqual(a.usage, {"input": 130, "output": 27, "requests": 2})

    def test_fetch_html_strips_script(self):
        import io
        class Resp(io.BytesIO):
            headers = {"Content-Type": "text/html; charset=utf-8"}
            def __enter__(self): return self
            def __exit__(self, *args): self.close()
        payload = b"<html><style>rahasia-css</style><script>rahasia-js</script><body><p>ISI HALAMAN UTAMA</p></body></html>"
        with patch("urllib.request.urlopen", return_value=Resp(payload)):
            text = fetch_url("https://example.test/docs")
        self.assertIn("ISI HALAMAN UTAMA", text)
        self.assertNotIn("rahasia-js", text)
        self.assertNotIn("rahasia-css", text)
        with self.assertRaises(ValueError):
            fetch_url("file:///etc/passwd")



class ImageMessageTest(unittest.TestCase):
    def test_images_are_converted_for_anthropic(self):
        content = user_content("lihat", ["data:image/png;base64,AAAA"])
        blocks = anthropic_messages([{"role": "user", "content": content}])[0]["content"]
        self.assertEqual(blocks[1]["source"], {"type": "base64", "media_type": "image/png", "data": "AAAA"})
        self.assertEqual(user_content("halo", []), "halo")


if __name__ == "__main__":
    unittest.main()
