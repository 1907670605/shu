"""Embedded in both binaries. No web client. No raw text is cached."""
import json
import hashlib
from pathlib import Path
import sqlite3
import sys

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer


def checked(path, expected):
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError("invalid encoder file")
    return str(path)


def run():
    root = Path(sys.argv[1])
    cache = Path(sys.argv[2])
    if cache.is_symlink():
        raise ValueError("invalid cache path")
    request = json.load(sys.stdin)
    tokenizer = Tokenizer.from_file(checked(root / "tokenizer.json", "48cea5d44424912a6fd1ea647bf4fe50b55ab8b1e5879c3275f80e339e8fae26"))
    tokenizer.enable_truncation(max_length=512)
    tokenizer.enable_padding()
    opt = ort.SessionOptions()
    opt.intra_op_num_threads = 3
    opt.inter_op_num_threads = 1
    session = ort.InferenceSession(
        checked(root / "model.onnx", "15b717c382bcb518ba457b93ea6850ede7f4f1cd8937454aa06972366cd19bcc"),
        sess_options=opt, providers=["CPUExecutionProvider"]
    )

    def embed(texts):
        tokens = tokenizer.encode_batch(texts)
        feed = {name: np.array([getattr(t, key) for t in tokens], dtype=np.int64)
                for name, key in (("input_ids", "ids"), ("attention_mask", "attention_mask"),
                                  ("token_type_ids", "type_ids"))}
        cls = session.run(None, feed)[0][:, 0, :]
        return cls / np.maximum(np.linalg.norm(cls, axis=1, keepdims=True), 1e-9)

    db = sqlite3.connect(str(cache), timeout=3)
    db.execute("pragma trusted_schema=off")
    db.execute("create table if not exists bge_small_1 (hash blob primary key, embedding blob not null)")
    docs = request["chunks"]
    hashes = [hashlib.sha256(d.encode()).digest() for d in docs]
    vectors = {k: np.frombuffer(v, dtype="<f4") for k, v in db.execute(
        "select hash, embedding from bge_small_1 where length(embedding)=2048")}
    unique = dict(zip(hashes, docs))
    queue = [k for k in unique if k not in vectors][:request['max_new']]
    for start in range(0, len(queue), 8):
        batch = queue[start:start+8]
        values = embed([unique[k] for k in batch])
        with db:
            db.executemany("insert or replace into bge_small_1 values (?,?)",
                           [(k, v.astype("<f4").tobytes()) for k, v in zip(batch, values)])
        vectors.update(zip(batch, values))
    # Scores only address chunks from this exact read snapshot.
    scores = []
    if request["query"]:
        query = embed(["为这个句子生成表示以用于检索相关文章：" + request["query"]])[0]
        scores = [round(float(query @ vectors[k]), 5) if k in vectors else None for k in hashes]
    if request.get("prune"):
        with db:
            db.executemany("delete from bge_small_1 where hash=?", [(k,) for k in vectors if k not in unique])
    print(json.dumps(dict(scores=scores, indexed=sum(k in vectors for k in hashes),
                          total=len(hashes), new=len(queue)), allow_nan=False))


run()
