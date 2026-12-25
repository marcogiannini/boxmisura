<p align="center"><img src="assets/boxmisura-512.png" width="128" alt="BoxMisura"></p>

<h1 align="center">BoxMisura</h1>

<p align="center"><a href="README.md">Italiano</a> · <b>English</b></p>

**Measure the size and area of a building facade from a photo**, on Windows, macOS and Linux. There is an [Android version](https://github.com/marcogiannini/boxmisura-android) too, and projects open on both.

By **Marco Giannini** – [Marco's Box](https://www.marcosbox.com)

![Elements drawn on the photo](docs/elementi.png)

1. **Photo.** Open a photo of the facade.
2. **Plane.** Click the 4 corners of something that is a rectangle in reality, ideally the whole facade.
3. **Known lengths.** Mark and type two lengths taken on site, one horizontal and one vertical.
4. **Elements.** Draw the facade, windows, doors and balconies: two clicks per rectangle, even in perspective.
5. **Results.** Gross area, openings and net area. Export to **DXF** (metres), **PDF**, **CSV** and **PNG**.

The perspective maths is exact, so accuracy depends on the photo and on the lengths you type. Measurements are valid on one plane: for projecting parts, enter the projection and the shooting distance. **Not a substitute for an on-site survey** when accuracy matters.

BoxMisura never connects to the internet. Build it with `cargo run --release`. [MIT](LICENSE) licence.
