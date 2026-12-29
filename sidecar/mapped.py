from pathlib import Path
from threading import Lock

from ai_edge_litert.interpreter import Interpreter
from gnm.prediction.predictors.backends import base


class Mapped(base.InferenceBackend):
    """One local CPU LiteRT interpreter per predictor, with serialized signatures."""

    @classmethod
    def from_path(cls, path, **kwargs):
        obj = cls()
        p = Path(path)
        obj.engine = Interpreter(
            model_path=str(p / "model.tflite" if p.is_dir() else p), num_threads=4
        )
        obj.lock = Lock()
        return obj

    @property
    def signature_names(self):
        return tuple(self.engine.get_signature_list())

    def describe(self, signature, role):
        with self.lock:
            fn = self.engine.get_signature_runner(signature)
            details = getattr(fn, "get_" + role + "_details")()
            return {
                k: base.ArraySpec(
                    shape=tuple(
                        int(i) if i >= 0 else None for i in v["shape_signature"]
                    ),
                    dtype=v["dtype"],
                )
                for k, v in details.items()
            }

    def get_input_spec(self, *, signature):
        return self.describe(signature, "input")

    def get_output_spec(self, *, signature):
        return self.describe(signature, "output")

    def __call__(self, inputs, *, signature):
        with self.lock:
            return self.engine.get_signature_runner(signature)(**inputs)

    def close(self):
        with self.lock:
            self.engine = None
