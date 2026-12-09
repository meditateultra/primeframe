# NIMA model

Run `scripts/prepare_model.sh` once to create `nima_mobilenet.onnx`.

The source weights come from
[`idealo/image-quality-assessment`](https://github.com/idealo/image-quality-assessment),
an Apache-2.0 implementation of NIMA using a MobileNet backbone trained on the
AVA aesthetic dataset.

The exported model accepts one `224x224` RGB image in NHWC layout. Framepick
applies Keras MobileNet preprocessing (`pixel / 127.5 - 1`) and converts the
10-class rating distribution into its expected score.
