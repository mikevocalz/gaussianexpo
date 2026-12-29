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

from checkpoints import check
from mapped import Mapped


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
