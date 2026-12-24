"""A language server that takes its time to say what a file rename changes."""

import json
import sys
import time


def send(message):
    body = json.dumps({"jsonrpc": "2.0", **message}).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
    sys.stdout.buffer.flush()


while line := sys.stdin.buffer.readline():
    length = int(line.split(b":")[1])
    while sys.stdin.buffer.readline().strip():
        pass
    message = json.loads(sys.stdin.buffer.read(length))
    method = message.get("method")
    result = None
    if method == "initialize":
        every_file = {"filters": [{"pattern": {"glob": "**"}}]}
        operations = {"willRename": every_file}
        result = {"capabilities": {"workspace": {"fileOperations": operations}}}
    elif method == "workspace/willRenameFiles":
        time.sleep(1.5)
        start = {"line": 0, "character": 0}
        edit = {"range": {"start": start, "end": start}, "newText": "from server "}
        uri = message["params"]["files"][0]["oldUri"]
        result = {"changes": {uri: [edit]}}
    elif method == "exit":
        break
    if "id" in message and method:
        send({"id": message["id"], "result": result})
