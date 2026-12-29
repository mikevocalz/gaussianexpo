"""Fit an offline persona from reviewed frame times in a local recording."""
import argparse
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from export_persona import export_persona


def fit_capture(video, out, times, texture_times=(), exclusions=None, *, refine_shape=False, beard_mm=0., crown_time=None):
    if not 3 <= len(times) <= 7 or len(texture_times) > 2:
        raise ValueError('Choose 3–7 capture frames and up to two extra texture views')
    times = [*times[:3], *texture_times, *times[3:]]
    if crown_time is not None:
        times.append(crown_time)
    if len(set(times)) != len(times):
        raise ValueError('Frame times must be distinct')
    if not all(math.isfinite(time) and time >= 0 for time in times):
        raise ValueError('Frame times must be finite, nonnegative seconds')
    video = Path(video).resolve(strict=True)
    with TemporaryDirectory(prefix='persona-frames-') as directory:
        images = []
        for slot, time in enumerate(times):
            frame = Path(directory) / f'frame-{slot}.jpg'
            subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-ss', str(time), '-i', str(video),
                            '-an', '-frames:v', '1', '-q:v', '2', str(frame)],
                           check=True, timeout=60)
            if not frame.is_file():
                raise ValueError(f'No frame at the timestamp for slot {slot + 1}')
            images.append(frame)
        options = {'texture_count': 3 + len(texture_times), 'preview_turns': True}
        if crown_time is not None:
            options['crown_path'] = images.pop()
        if refine_shape or beard_mm:
            options.update(refine_shape=True,beard_mm=beard_mm)
        if exclusions:
            options['exclusion_paths'] = exclusions
        export_persona(images, Path(out), **options)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('video', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--seconds', required=True, nargs='+', type=float,
                        help='Neutral front, opposing turns, then optional expressions, in role order')
    parser.add_argument('--texture-seconds', nargs='+', type=float, default=[],
                        help='Up to two farther neutral side views for hairline and ear color only')
    parser.add_argument('--texture-exclusion', action='append', default=[], metavar='SLOT=MASK.PNG',
                        help='Mask glasses/glare in a zero-based texture slot; white pixels are excluded')
    parser.add_argument('--refine-shape',action='store_true')
    parser.add_argument('--beard-mm',type=float,default=0.)
    parser.add_argument('--crown-second',type=float)
    options = parser.parse_args()
    masks = {}
    for entry in options.texture_exclusion:
        slot, separator, mask = entry.partition('=')
        if not separator or not slot.isdecimal() or not mask or int(slot) in masks:
            parser.error('Texture exclusions require unique nonnegative SLOT=MASK.PNG entries')
        masks[int(slot)] = Path(mask)
    fit_capture(options.video, options.output, options.seconds, options.texture_seconds, masks,
                refine_shape=options.refine_shape, beard_mm=options.beard_mm, crown_time=options.crown_second)
