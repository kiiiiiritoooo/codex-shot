#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Local app-server fixture. Runs entirely inside the test's temporary CODEX_HOME."""
import base64
import json
import os
import sys
from pathlib import Path

root = Path(os.environ["CODEX_HOME"])
assert (root / "test-workspace").is_dir()
cwd = str(root / "test-workspace")
project = {"id": "a", "name": "Demo", "roots": [{"path": cwd}]}
other = {"id": "b", "name": "Demo", "roots": [{"path": str(root / "other")}]}
mode = (root / "mode").read_text()
if mode == "project-index":
    (root / "server-started").touch()
workspace = root / "general chats"
outside = str(workspace / "earlier")
general_id = "22345678-1111-4222-8222-000000000000"
unassigned_id = "32345678-1111-4222-8222-000000000000"
if mode == "capture":
    project["name"] = os.environ.get("SHOT_SAMPLE_PROJECT", "Demo")
template = "12345678-1111-4222-8222-00000000000"
fresh = template + "9"
created = False
saved = False
released = False


def entry(n, name, owner="a", path=cwd):
    return dict(id=template + str(n), name=name, cwd=path, updatedAt=1700000000 + n,
                projectId=owner, canAcceptDirectInput=True)


threads = [entry(1, "Fix toolbar"), entry(2, "Legacy chat", None),
           entry(3, "Wrong assignment", None), entry(4, "Wrong project", "b"),
           entry(5, "Linked folder", None, str(root / "other")),
           {**entry(6, "No input"), "canAcceptDirectInput": False},
           {**entry(7, "Agent"), "parentThreadId": template + "1"},
           {**entry(8, "Archived"), "archived": True}]
if mode == "capture":
    # The capture scenario has two chats and no desktop assignment database.
    threads = threads[:2]
    threads[0]["name"] = os.environ.get("SHOT_SAMPLE_CHAT", "Fix toolbar")
    threads[1]["name"] = os.environ.get("SHOT_SAMPLE_LEGACY", "Legacy chat")

# These rows all lack a server project id. Some still belong to a project.
general = {**entry(0, "General chat", None, outside), "id": general_id}
threads.extend([
    general,
    entry(0, "Inside a subfolder", None, str(root / "test-workspace" / "src")),
    {**entry(6, "Locked", None, outside), "canAcceptDirectInput": False},
    {**entry(7, "Attached", None, outside), "attachedToThreadId": template + "1"},
    {**entry(8, "Archived chat", None, outside), "archived": True},
])
if (root / ".codex-global-state.sqlite").is_file():
    threads.append({**entry(1, "Moved out", None), "id": unassigned_id})


def response(method, params):
    global created, saved, released
    if method == "initialize":
        return {"userAgent": "codex-shot-test"}
    if method == "configRequirements/read":
        folder = str(workspace) if mode != "bad-root" else "relative/path"
        return {"requirements": {"application": {"storage": {"projectlessWorkspaceRoot": folder}}}}
    if method == "project/list":
        if mode == "no-projects":
            return {"data": []}
        if mode == "many":
            return {"data": [{"id": f"p{i}", "name": f"Project {i}",
                              "roots": [{"path": str(root / f"project-{i}")}]}
                             for i in range(18)]}
        if mode == "moved":
            return {"data": [other]}
        if mode == "cycle" or not params.get("cursor"):
            return {"data": [project], "nextCursor": "p2"}
        return {"data": [other]}
    if method == "thread/list":
        assert params["archived"] is False and params["currentAccountOnly"] is True
        if "projectId" in params and params["projectId"] is None:
            assert "cwd" not in params
            (root / "listed-unassigned").touch()
        if mode == "reassigned":
            general["projectId"] = "a"
        rows = [t for t in threads if ("projectId" not in params or t["projectId"] == params["projectId"])
                and ("cwd" not in params or t["cwd"] in params["cwd"])
                and ("includedThreadIds" not in params or t["id"] in params["includedThreadIds"])]
        if mode == "archived":
            rows = []
        if mode == "thread-pages":
            if not params.get("cursor"):
                return {"data": rows[:1], "nextCursor": "more"}
            return {"data": rows[1:]}
        if mode == "thread-cycle":
            return {"data": rows[:1], "nextCursor": "more"}
        return {"data": rows}
    if method == "thread/start":
        assert not params["ephemeral"] and params["threadSource"] == "user"
        created = True
        if params["projectId"] is None:
            folder = Path(params["cwd"])
            assert folder.is_dir() and folder != workspace and workspace in folder.parents
            assert not any(folder.iterdir())
            return {"thread": entry(9, "", "a" if mode == "wrong-project" else None, str(folder))}
        assert params["projectId"] == "a" and params["cwd"] == cwd
        return {"thread": entry(9, "", "b" if mode == "bad-owner" else "a")}
    if method == "thread/name/set":
        assert created and params["threadId"] == fresh and params["name"].strip()
        saved = True
        (root / "saved").write_text(fresh)
        return {}
    if method == "thread/unsubscribe":
        assert saved and params["threadId"] == fresh
        released = True
        (root / "released").write_text(fresh)
        return {"status": "unsubscribed"}
    if method == "thread/read":
        assert not created and (root / "released").read_text() == fresh
        assert params["threadId"] == fresh and not params["includeTurns"]
        row = json.loads((root / "created.json").read_text())
        if mode == "wrong-saved":
            row["projectId"] = "a"
        if mode == "wrong-cwd":
            row["cwd"] = cwd
        return {"thread": row}
    if method == "thread/queue/add":
        assert not created and params["threadId"] in (template + "1", template + "2", fresh,
                                                      general_id, unassigned_id)
        text, image = params["input"]
        assert text["type"] == "text" and text["text"].strip()
        assert image["type"] == "image" and image["url"].startswith("data:image/png;base64,iVBORw")
        if mode in ("capture", "split-receipt"):
            (root / "actual.txt").write_text(text["text"], encoding="utf-8")
            (root / "actual.png").write_bytes(base64.b64decode(image["url"].split(",", 1)[1]))
        with (root / "deliveries").open("a") as output:
            output.write(params["threadId"] + "\n")
        if mode == "disconnect":
            sys.exit(0)
        if mode == "rejected":
            return None
        if mode == "expanded":
            text["text_elements"] = []
            image["detail"] = None
        if mode == "wrong-text":
            text["text"] += " changed"
        if mode == "wrong-png":
            image["url"] += "AAAA"
        if mode == "damaged-png":
            url = image["url"]
            pos = len(url) // 2
            image["url"] = url[:pos] + ("A" if url[pos] != "A" else "B") + url[pos+1:]
        return {"queuedSubmission": {
            "id": "test-queue", "clientUserMessageId": "wrong" if mode == "wrong-id" else params["clientUserMessageId"],
            "input": [] if mode == "missing-image" else params["input"]}}
    raise AssertionError(method)


for line in sys.stdin:
    request = json.loads(line)
    if request["method"] == "initialized":
        continue
    r = response(request["method"], request["params"])
    if request["method"] == "thread/start":
        (root / "created.json").write_text(json.dumps(r["thread"]))
    reply = {"id": request["id"]}
    if r is None:
        reply["error"] = {"code": -32602, "message": "fixture"}
    else:
        reply["result"] = r
    if mode == "split-receipt" and request["method"] == "thread/queue/add":
        data = json.dumps({"method": "progress"}) + "\n" + json.dumps(reply) + "\n"
        for start in range(0, len(data), 997):
            sys.stdout.write(data[start:start + 997])
            sys.stdout.flush()
    else:
        print(json.dumps(reply), flush=True)
