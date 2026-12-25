<p align="center"><img src="assets/boxmisura-512.png" width="128" alt="BoxMisura"></p>

<h1 align="center">BoxMisura</h1>

<p align="center"><b>Italiano</b> · <a href="README.en.md">English</a></p>

**Misura superfici e dimensioni di una facciata a partire da una foto**, su Windows, macOS e Linux. Esiste anche [per Android](https://github.com/marcogiannini/boxmisura-android): i progetti si aprono su entrambi.

Creato da **Marco Giannini** – [Marco's Box](https://www.marcosbox.com) · [info@marcosbox.com](mailto:info@marcosbox.com)

![Elementi disegnati sulla foto](docs/elementi.png)

## Come si usa

1. **Foto.** Apri la foto della facciata (JPEG, PNG, WebP, TIFF, BMP).
2. **Piano.** Fai clic sui 4 angoli di qualcosa che nella realtà è un rettangolo: meglio l'intera facciata.
3. **Misure note.** Indica dove hai misurato sul posto e scrivi la lunghezza. Servono due misure, una orizzontale e una verticale.
4. **Elementi.** Disegna facciata, finestre, porte e balconi: per un rettangolo bastano due clic, anche in prospettiva.
5. **Risultati.** Superficie lorda, aperture e superficie netta, con la soglia per il «vuoto per pieno».

Si esporta in **DXF** (metri, un layer per tipo), **PDF**, **CSV** e **PNG** (fotopiano).

## Quanto è preciso

BoxMisura calcola la prospettiva in modo esatto, quindi la precisione dipende dalla foto e dalle misure inserite:

- **Vale per un solo piano.** Ciò che sporge appare più grande: indica la sporgenza e la distanza di scatto, e BoxMisura la corregge.
- **Misure di riferimento lunghe.** Accanto a ogni misura c'è l'errore che provocherebbe un clic impreciso di 2 pixel.
- **Con più di due misure** il programma mostra lo scarto di ciascuna: è il modo più semplice per controllare il lavoro.
- **Con una sola misura** il rapporto tra altezze e larghezze è stimato, e il programma lo segnala.

Le misure servono per computi preliminari, preventivi e controlli. **Non sostituiscono il rilievo sul posto** quando serve precisione, per esempio per ordinare gli infissi.

## Privacy

BoxMisura non si collega a Internet: foto e progetti restano sul computer.

## Compilare

```
cargo run --release
```

Su Linux servono `libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev`.

A ogni push su `main` GitHub Actions compila tutti i pacchetti. Se la versione in `Cargo.toml` è nuova, pubblica anche la Release, con le note in `.github/release-notes/vX.Y.Z.md`.

| File | Contenuto |
|---|---|
| `src/geom.rs` | omografia, scala, distorsione dell'obiettivo (uguale a `Geom.kt` su Android) |
| `src/project.rs` | progetto, misure, superfici, file `.boxmisura` |
| `src/rectify.rs` | fotopiano |
| `src/export.rs` | DXF, CSV, PDF |
| `src/app.rs`, `src/app/` | interfaccia grafica (egui) |
| `tools/esempio.py` | crea la foto di esempio, con misure vere note |

## Sostieni il progetto

BoxMisura è gratuito e open source. Se ti è utile puoi sostenerlo su [Ko-fi](https://ko-fi.com/marcosbox).

## Licenza

[MIT](LICENSE) © 2026 Marco Giannini - Marco's Box
