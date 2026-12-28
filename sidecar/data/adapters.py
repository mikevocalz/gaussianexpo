"""No dataset access. Applications must provide licensed, subject-disjoint inputs."""
from typing import Protocol, Iterable, TypedDict

from torch import Tensor


class Capture(TypedDict):
    subject: str
    rgb: Tensor
    calibrated_cameras: Tensor
    neutral_vertices_m: Tensor
    expression: Tensor
    region_visibility: Tensor


class FaceCap(Protocol):
    # TODO(EXTERNAL) calibrated synchronized RGB, geometry and visibility labels.
    def subjects(self, split: str) -> Iterable[Capture]: ...


class FaceGen(Protocol):
    # TODO(EXTERNAL) approved identity-preserving pseudo-4D generator.
    def generate(self, identity: Tensor, poses: Tensor) -> Iterable[Capture]: ...


class TrainingHooks(Protocol):
    def losses(self, predicted: Tensor, held_out: Capture) -> dict[str, Tensor]: ...
    def after_step(self, step: int, metrics: dict[str, float]) -> None: ...
