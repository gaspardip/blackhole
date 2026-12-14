import json
import os
from contextlib import closing
from http.client import HTTPException, HTTPSConnection
from urllib.parse import parse_qs, urlsplit


REGISTRY = "registry.npmjs.org"
EXCHANGE = "/-/npm/v1/oidc/token/exchange/package/@gaspardip%2fblackhole"


def credential(value: object) -> str:
    if not isinstance(value, str) or not value or not all("!" <= c <= "~" for c in value):
        raise ValueError("invalid credential")
    return value


class Rejected(Exception):
    pass


def request(host: str, method: str, path: str, bearer: str, key: str) -> str:
    with closing(HTTPSConnection(host, timeout=10)) as connection:
        connection.request(method, path, headers={
            "Accept": "application/json",
            "Authorization": f"Bearer {bearer}",
        })
        with connection.getresponse() as result:
            if not 200 <= result.status < 300:
                raise Rejected(result.status)
            body = result.read(65537)
            if len(body) > 65536 or result.length:
                raise ValueError("large or incomplete response")
        data = json.loads(body)
        if not isinstance(data, dict):
            raise ValueError("expected object")
        return credential(data.get(key))


def identity() -> str:
    url = urlsplit(os.environ["ACTIONS_ID_TOKEN_REQUEST_URL"])
    if (url.scheme != "https" or not url.netloc.endswith(".actions.githubusercontent.com")
            or url.netloc != url.hostname or not url.path.startswith("/") or url.fragment
            or "audience" in parse_qs(url.query, keep_blank_values=True)):
        raise ValueError("invalid identity endpoint")
    query = url.query + "&" if url.query else ""
    path = f"{url.path}?{query}audience=npm%3A{REGISTRY}"
    return request(url.netloc, "GET", path, credential(os.environ.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN")), "value")


def main() -> int:
    stage = "GitHub identity"
    try:
        token = identity()
        print(f"{stage} succeeded")
        stage = "npm exchange"
        request(REGISTRY, "POST", EXCHANGE, token, "token")
        print(f"{stage} succeeded")
        return 0
    except Rejected as error:
        print(f"{stage} failed (HTTP {error})")
    except (KeyError, ValueError, OSError, HTTPException, RecursionError):
        print(f"{stage} failed")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
