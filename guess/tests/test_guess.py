from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys
import threading
import unittest
from collections.abc import Mapping
from http.server import BaseHTTPRequestHandler, HTTPServer

HERE = pathlib.Path(__file__).parent.parent
sys.path.insert(0, str(HERE))

import check  # noqa: E402
from guessing import NOTHING, guess  # noqa: E402

PROBLEMS = {f"p{at}": f"does {at}" for at in range(40)}


class Asked:
    """A model that knows the answer, and notes what it was asked."""

    def __init__(self, answer: str) -> None:
        self.answer = answer
        self.options: list[list[str]] = []

    def __call__(self, code: str, options: Mapping[str, str]) -> dict[str, float]:
        self.options.append(list(options))
        known = self.answer if self.answer in options else NOTHING
        return {option: 0.9 if option == known else 0.001 for option in options}


class GuessTest(unittest.TestCase):
    def test_asks_in_both_orders(self) -> None:
        ask = Asked("p7")
        self.assertEqual(guess(ask, "code", PROBLEMS), ("p7", 0.9))
        self.assertEqual(ask.options, [[*PROBLEMS, NOTHING], [NOTHING, *reversed(PROBLEMS)]])

    def test_what_depends_on_the_order_is_no_guess(self) -> None:
        def first(code: str, options: Mapping[str, str]) -> dict[str, float]:
            return {option: 1.0 / (1 + at) for at, option in enumerate(options)}

        self.assertEqual(guess(first, "code", PROBLEMS), (NOTHING, 0.0))

    def test_asks_in_groups_a_model_that_chooses_among_few(self) -> None:
        for answer in ("p0", "p23", "p39", NOTHING):
            ask = Asked(answer)
            self.assertEqual(guess(ask, "code", PROBLEMS, most=10), (answer, 0.9))
            self.assertLessEqual(max(map(len, ask.options)), 10)
            self.assertTrue(all(NOTHING in (each[0], each[-1]) for each in ask.options))

    def test_every_function_to_check_with_has_a_known_problem(self) -> None:
        told = {problem for problem, _ in check.cases()}
        self.assertLessEqual(told, {*check.problems(), NOTHING})
        self.assertGreater(len(check.cases()), 50)


class Server(BaseHTTPRequestHandler):
    def do_POST(self) -> None:
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.seen.append((self.path, self.headers["Authorization"], body))  # type: ignore[attr-defined]
        answer = {"type": "choice", "choice": "two_sum", "probabilities": {"two_sum": 0.97}}
        said = json.dumps({"answers": {"problem": answer}}).encode()
        self.send_response(200)
        self.end_headers()
        self.wfile.write(said)

    def log_message(self, *_: object) -> None:
        pass


class SystemOneTest(unittest.TestCase):
    def test_asks_the_model_at_the_address_given(self) -> None:
        server = HTTPServer(("127.0.0.1", 0), Server)
        server.seen = []  # type: ignore[attr-defined]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        asked = {"problems": {"two_sum": "finds two"}, "functions": {"look": "def look(): ..."}}
        told = subprocess.run(
            [sys.executable, HERE / "systemone.py"],
            input=json.dumps(asked),
            capture_output=True,
            text=True,
            check=True,
            env={
                **os.environ,
                "GUESS_URL": f"http://127.0.0.1:{server.server_port}/v1/systemone",
                "GUESS_MODEL": "some-model",
                "GUESS_KEY": "none",
                "no_proxy": "127.0.0.1",
            },
        )
        self.assertEqual(
            json.loads(told.stdout), {"look": {"problem": "two_sum", "probability": 0.97}}
        )
        path, key, body = server.seen[0]  # type: ignore[attr-defined]
        self.assertEqual((path, key), ("/v1/systemone", "Bearer none"))
        self.assertEqual((body["model"], body["state"]), ("some-model", "def look(): ..."))
        self.assertEqual(list(body["questions"]["problem"]["criteria"]), ["two_sum", NOTHING])


if __name__ == "__main__":
    unittest.main()
