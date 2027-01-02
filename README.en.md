<p align="center"><img src="assets/boxmisura-512.png" width="128" alt="BoxMisura"></p>

<h1 align="center">BoxMisura</h1>

<p align="center"><a href="README.md">Italiano</a> · <b>English</b></p>

**Photograph a facade, type two lengths and get all the others.** BoxMisura straightens the photo, finds windows, doors and balconies and works out gross and net areas. It runs on Windows, macOS and Linux, without the internet. There is an [Android version](https://github.com/marcogiannini/boxmisura-android) too, and projects open on both.

By **Marco Giannini** – [Marco's Box](https://www.marcosbox.com)

![Elements drawn on the photo](docs/elementi.png)

1. **Photo.** Open a photo of the facade.
2. **Plane.** Click the 4 corners of something that is a rectangle in reality, ideally the whole facade.
3. **Known lengths.** Mark and type two lengths taken on site, one horizontal and one vertical.
4. **Elements.** “Find elements” proposes windows, doors and balconies: remove wrong ones with a click and draw what is missing. A rectangle needs just two clicks, even in perspective.
5. **Results.** Gross area, openings, reveals and net area. Export to **DXF** (metres), **PDF**, **CSV** and **PNG**.

A project can hold **several elevations** of the same building, with summed totals. **Repeat in rows** copies a window along its row and across floors. The **cost estimate** takes its quantities from the measurements and uses your own prices. The PDF includes the photo, a dimensioned scale drawing (1:50, 1:100…), tables and costs, with your practice name and logo.

The perspective maths is exact, so accuracy depends on the photo and on the lengths you type. Measurements are valid on one plane: for projecting parts, enter the projection and the shooting distance. **Not a substitute for an on-site survey** when accuracy matters.

## Automatic recognition

A small neural network (2 MB) looks for windows, doors and balconies on the straightened photo. It runs on the computer or phone, without the internet. On 90 facades never used for training it found 84% of windows (91% of proposals correct), 65% of doors (78%) and 59% of balconies (68%). Proposed edges are typically off by about 5% in width and height: **check and correct them** before using the areas.

The model was trained on the [CMP Facade Database](https://cmp.felk.cvut.cz/~tylecr1/facade/) (R. Tyleček, R. Šára, CC BY-SA, “base” and “extended” parts) and on the [Saint Petersburg facades](https://github.com/Urban-Research-Lab/building-facades-advertising-dataset) by Urban Research Lab (CC0), starting from [timm](https://github.com/huggingface/pytorch-image-models)'s MobileNetV2 (Apache 2.0). `riconoscimento.bin` is distributed under CC BY-SA.

## Privacy and licence

BoxMisura never connects to the internet. Build it with `cargo run --release`. [MIT](LICENSE) licence.
