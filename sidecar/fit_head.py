import gc
import hashlib
import sys
from pathlib import Path

import numpy as np
from gnm.prediction import gnm_loader
from gnm.prediction.fitter import collection, first_order_fitter, forward, parameters
from gnm.prediction.fitter.losses import face_losses
from gnm.prediction.fitter.processors import (
    box,
    gmr,
    image_io,
    intrinsics,
    landmark_weights,
    landmarks,
    pipeline,
    pnp_initializer,
)
from gnm.prediction.fitter.scenarios import collection_builder, presets, scenario
from gnm.prediction.predictors import gmr as mesh
from gnm.prediction.predictors import landmarks as glr
from gnm.prediction.predictors.detectors import iterative_detector
from gnm.shape import gnm_jax, gnm_numpy
from PIL import Image, ImageOps

from gnm_head import verify_archives
from mapped import Mapped


def check(folder):
    digests = {
        "glr_head_large": "78a9d416fa61f290d0c1a22be8a60626e0b6ce4befab048b8f8ba0e5039459cc",
        "gmr_head": "6ad55f8ce0404940b7ac1da758ec7a663f7b433de20f6d3146c41506ddf7e877",
        "gnm_head_pca_to_openxr": "3ad858ea7c74dc6f01af3a76f442717d99de555d19616254a2271d0b5df97ea1",
    }
    metadata = {
        "glr_head_large": "6e3426d4e9d84eeef0fc6fd29b00ed01ce7ea57d7da85e729a00c16bf41102b2",
        "gmr_head": "2f5a27643cbf29a6d534668f2228aa8b86e2d701e61c9c78d19225025dad15e8",
        "gnm_head_pca_to_openxr": "d331bceff88edda9d328d1fc5cb475f98cbacd958048ee989dd0df0cfb95f367",
    }
    verify_archives(folder)
    for name, digest in metadata.items():
        if (
            hashlib.sha256((folder / name / "metadata.json").read_bytes()).hexdigest()
            != digest
        ):
            raise ValueError(name + " metadata mismatch")
    for name, expected in digests.items():
        with (folder / name / "model.tflite").open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError(name + " checksum mismatch")


def run(folder, paths, out):
    check(folder)
    images = [
        np.asarray(ImageOps.exif_transpose(Image.open(p)).convert("RGB")) for p in paths
    ]
    if not images or len({im.shape for im in images}) != 1:
        raise ValueError("Provide one or more aligned-size portraits of one person")
    head = gnm_numpy.GNM.from_custom_file(folder / "gnm_head.npz")
    gnm_loader.register_fitter_vertex_groups(head)
    builder = collection_builder.CollectionBuilder.from_scenario(
        scenario.Scenario.SINGLE_PERSON_IMAGE if len(images) == 1 else scenario.Scenario.SINGLE_PERSON_IMAGES,
        gnm_np=head,
        image_processor=image_io.ImageProcessor.from_images(images),
    )
    print("GLR")
    detector = glr.LandmarkModel.from_custom_dir(
        folder / "glr_head_large", backend_cls=Mapped
    )
    data, params = pipeline.ProcessorPipeline(
        processors=(
            builder.processors[0],
            box.IndependentImageBoxProcessor(
                detector=iterative_detector.IterativeDetector(model=detector)
            ),
            landmarks.DenseLandmarksProcessor(model=detector, refinement_steps=0),
            *builder.processors[1:],
            landmark_weights.OutOfFrameWeightsProcessor(),
            intrinsics.IntrinsicsFromImageSizeProcessor(),
        )
    ).process(collection.Collection(), parameters.FittingParameters())
    del detector
    gc.collect()
    print("GMR")
    predictor = mesh.GMRModel.from_custom_dir(
        folder / "gmr_head",
        backend_cls=Mapped,
        signature="inference_with_camera_to_image",
    )
    data, params = pipeline.ProcessorPipeline(
        processors=(
            gmr.GMRProcessor(model=predictor, gnm_np=head),
            pnp_initializer.GNMPnPInitializer(gnm_np=head),
        )
    ).process(data, params)
    del predictor
    gc.collect()
    print("Fitting")
    jhead = gnm_jax.GNM.from_gnm(head)

    def evaluate(parameters, collection):
        return forward.landmark_fitting_forward(parameters, collection, gnm_jnp=jhead)

    fitter = first_order_fitter.FirstOrderFitter(
        stages=presets.single_image_preset() if len(images) == 1 else presets.same_person_preset(),
        forward_fn=evaluate,
        losses=face_losses.build_face_loss(gnm_np=head),
        verbose=True,
    )
    data, params = fitter.process(data, params)
    result = evaluate(params, data)
    values = {
        k: np.asarray(v)
        for k, v in params.gnm.as_dict(broadcast_identity=False).items()
    }
    print({k: v.shape for k, v in values.items()})
    values.update(
        xy=np.asarray(result.camera.project(result.vertices)),
        xyz=np.asarray(result.vertices),
    )
    if not all(np.isfinite(v).all() for v in values.values()):
        raise ValueError("nonfinite fit")
    from mapper import map_poses

    values["openxr"] = map_poses(folder, values["expression"])
    values["landmarks"] = np.asarray(data.landmarks.points)
    values["projected"] = np.asarray(result.landmarks_2d)
    values["mask"] = np.asarray(data.landmarks.mask)
    values["sources"] = np.array(
        [hashlib.sha256(a.tobytes()).hexdigest() for a in images]
    )
    np.savez_compressed(out, **values)


if __name__ == "__main__":
    run(Path(sys.argv[1]), sys.argv[3:], sys.argv[2])
