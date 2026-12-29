"""One-time, opt-in installer for the local Chinese encoder, Python 3.9 to 3.12."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import urllib.request
import venv

ORIGIN = "https://huggingface.co/Xenova/bge-small-zh-v1.5/resolve/75c43b069aac4d136ba6bc1122f995fedcfd2781/"
WEIGHTS = [
    ("tokenizer.json", "tokenizer.json", "48cea5d44424912a6fd1ea647bf4fe50b55ab8b1e5879c3275f80e339e8fae26"),
    ("onnx/model_quantized.onnx", "model.onnx", "15b717c382bcb518ba457b93ea6850ede7f4f1cd8937454aa06972366cd19bcc"),
]


def main():
    if not (3, 9) <= sys.version_info[:2] <= (3, 12):
        sys.exit("请使用 Python 3.9 至 3.12 安装可选向量模型。")
    target = Path(__file__).resolve().parents[1] / ".tools" / "embedding"
    target.mkdir(exist_ok=True, parents=True)
    for key, filename, expected in WEIGHTS:
        file = target / filename
        if file.is_file() and hashlib.sha256(file.read_bytes()).hexdigest() == expected:
            continue
        with tempfile.TemporaryDirectory(dir=target) as temp:
            tmp = Path(temp) / filename
            urllib.request.urlretrieve(ORIGIN + key, tmp)
            if hashlib.sha256(tmp.read_bytes()).hexdigest() != expected:
                sys.exit("模型校验未通过，未覆盖原文件")
            os.replace(tmp, file)
    runtime = target / "runtime"
    python = runtime / ("Scripts/python.exe" if os.name == "nt" else "bin/python3")
    if not python.exists():
        venv.create(runtime, with_pip=True)
    subprocess.check_call([str(python), "-m", "pip", "install", "--disable-pip-version-check",
                           "--only-binary=:all:", "onnxruntime==1.19.2", "tokenizers==0.20.3", "numpy==1.26.4"])
    subprocess.check_call([str(python), "-I", "-c", "import onnxruntime, tokenizers, numpy"])
    print("本地语义检索已就绪。模型目录", target)


if __name__ == "__main__":
    main()
