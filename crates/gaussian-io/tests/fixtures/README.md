# SPZ fixtures

`generate.py` writes `synthetic.ply`: 100 random splats with degree-3 colour.
[nianticlabs/spz](https://github.com/nianticlabs/spz) at `467602e` then produced the rest:

- `v2.spz`, `v3.spz`, `v4.spz`: `saveSpz` with `PackOptions::version` set to 2, 3 and 4.
- `v*.expected.ply`: each file above decoded with `spz_to_ply`.

The tests compare this crate's SPZ decoder with that reference output.
