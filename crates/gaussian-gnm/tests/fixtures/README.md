# GNM golden values

`golden.bin` holds six parameter sets and every 37th vertex that
[google/GNM](https://github.com/google/GNM) at `69a73d4` computes for them:

```sh
python generate.py gnm_body.npz
```

The weights are 79 MB, so they are not in this repository. To run the ignored tests:

```sh
npm run gnm:fetch
GNM_BODY_NPZ=$PWD/.cache/gnm_body.npz cargo test -p gaussian-gnm --features npz -- --include-ignored
```
