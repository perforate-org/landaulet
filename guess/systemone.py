"""Asks a decision model, Jev or any other that is spoken to in the same way: at TypeSafe, at another
provider, or on this machine.

- ``GUESS_URL``: where it is, ``https://api.typesafe.ai/v1/systemone`` if not said. For OpenRouter
  it is ``https://openrouter.ai/api/v1/decisions``, for a server on this machine often
  ``http://localhost:PORT/v1/systemone``.
- ``GUESS_MODEL``: its name there, ``jev-latest`` if not said.
- ``GUESS_KEY``: the key, if one is needed.
- ``GUESS_MOST``: how many options it can choose among, 255 if not said.

The code of the functions goes to that address.
"""

from __future__ import annotations

import json
import os
import urllib.error
import urllib.request
from collections.abc import Mapping

from guessing import QUESTION, main

URL = "https://api.typesafe.ai/v1/systemone"


def ask(code: str, options: Mapping[str, str]) -> Mapping[str, float]:
    question = {"type": "choice", "instructions": QUESTION, "criteria": dict(options)}
    body = {
        "model": os.environ.get("GUESS_MODEL", "jev-latest"),
        "state": code,
        "questions": {"problem": question},
    }
    headers = {"Content-Type": "application/json"}
    if key := os.environ.get("GUESS_KEY"):
        headers["Authorization"] = f"Bearer {key}"
    url = os.environ.get("GUESS_URL", URL)
    request = urllib.request.Request(url, json.dumps(body).encode(), headers)
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            answer = json.load(response)["answers"]["problem"]
    except urllib.error.HTTPError as error:
        raise SystemExit(f"{url}: {error}: {error.read().decode(errors='replace')}") from error
    except urllib.error.URLError as error:
        raise SystemExit(f"{url}: {error.reason}") from error
    probabilities = answer["probabilities"]
    # Some leave out what is not probable at all.
    return {option: probabilities.get(option, 0.0) for option in options}


if __name__ == "__main__":
    main(ask, int(os.environ.get("GUESS_MOST", "255")))
