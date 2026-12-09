#!/usr/bin/env python3
"""Export idealo's NIMA MobileNet aesthetic model to ONNX.

This script is only a build-time model preparation tool. The Framepick desktop
application uses ONNX Runtime directly and does not require Python.
"""

from __future__ import annotations

import argparse
import pathlib
import urllib.request

import tensorflow as tf
import tf2onnx


WEIGHTS_URL = (
    "https://raw.githubusercontent.com/idealo/image-quality-assessment/"
    "master/models/MobileNet/weights_mobilenet_aesthetic_0.07.hdf5"
)


def build_model() -> tf.keras.Model:
    base = tf.keras.applications.MobileNet(
        input_shape=(224, 224, 3),
        include_top=False,
        pooling="avg",
        weights=None,
    )
    output = tf.keras.layers.Dropout(0.75, name="dropout")(base.output)
    output = tf.keras.layers.Dense(10, activation="softmax", name="predictions")(output)
    return tf.keras.Model(base.input, output, name="nima_mobilenet")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument(
        "--weights",
        type=pathlib.Path,
        default=pathlib.Path(".model-cache/weights_mobilenet_aesthetic_0.07.hdf5"),
    )
    args = parser.parse_args()

    args.weights.parent.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    if not args.weights.exists():
        print(f"Downloading NIMA weights to {args.weights}")
        urllib.request.urlretrieve(WEIGHTS_URL, args.weights)

    model = build_model()
    model.load_weights(args.weights)
    signature = (
        tf.TensorSpec((1, 224, 224, 3), tf.float32, name="image"),
    )
    tf2onnx.convert.from_keras(
        model,
        input_signature=signature,
        opset=17,
        output_path=str(args.output),
    )
    print(f"Wrote {args.output} ({args.output.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
