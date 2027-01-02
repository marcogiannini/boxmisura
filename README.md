<p align="center"><img src="assets/boxmisura-512.png" width="128" alt="BoxMisura"></p>

<h1 align="center">BoxMisura</h1>

<p align="center"><b>Italiano</b> · <a href="README.en.md">English</a></p>

**Fotografa una facciata, scrivi due misure e ottieni tutte le altre.** BoxMisura raddrizza la foto, trova finestre, porte e balconi e calcola superfici lorde e nette. Funziona su Windows, macOS e Linux, senza Internet. Esiste anche [per Android](https://github.com/marcogiannini/boxmisura-android): i progetti si aprono su entrambi.

Creato da **Marco Giannini** – [Marco's Box](https://www.marcosbox.com) · [info@marcosbox.com](mailto:info@marcosbox.com)

![Elementi disegnati sulla foto](docs/elementi.png)

## Come si usa

1. **Foto.** Apri la foto della facciata (JPEG, PNG, WebP, TIFF, BMP).
2. **Piano.** Fai clic sui 4 angoli di qualcosa che nella realtà è un rettangolo: meglio l'intera facciata.
3. **Misure note.** Indica dove hai misurato sul posto e scrivi la lunghezza. Servono due misure, una orizzontale e una verticale.
4. **Elementi.** «Trova gli elementi» propone finestre, porte e balconi: togli con un clic quelli sbagliati e disegna quello che manca. Per un rettangolo bastano due clic, anche in prospettiva.
5. **Risultati.** Superficie lorda, aperture e superficie netta, con la soglia per il «vuoto per pieno» e le spallette.

**Più lati dello stesso edificio:** con «+» in cima ai comandi aggiungi la foto di un altro prospetto. I totali si sommano.

**Finestre tutte uguali:** disegnane una e premi «Ripeti in fila»: le copie sono allineate e hanno le stesse dimensioni.

**Computo:** aggiungi ponteggio, intonaco, pittura, cappotto o altre voci e scrivi i tuoi prezzi. Le quantità arrivano dalle misure.

![Risultati, totale dell'edificio e computo](docs/risultati.png)

Si esporta in **DXF** (metri, un layer per tipo), **PDF**, **CSV** e **PNG** (fotopiano). Il PDF contiene foto, disegno quotato in scala (1:50, 1:100…), tabelle e computo, con il nome e il logo del tuo studio.

![Disegno quotato in scala, dal PDF](docs/disegno.png)

## Quanto è preciso

BoxMisura calcola la prospettiva in modo esatto, quindi la precisione dipende dalla foto e dalle misure inserite:

- **Vale per un solo piano.** Ciò che sporge appare più grande: indica la sporgenza e la distanza di scatto, e BoxMisura la corregge.
- **Misure di riferimento lunghe.** Accanto a ogni misura c'è l'errore che provocherebbe un clic impreciso di 2 pixel.
- **Con più di due misure** il programma mostra lo scarto di ciascuna: è il modo più semplice per controllare il lavoro.
- **Con una sola misura** il rapporto tra altezze e larghezze è stimato, e il programma lo segnala.

Le misure servono per computi preliminari, preventivi e controlli. **Non sostituiscono il rilievo sul posto** quando serve precisione, per esempio per ordinare gli infissi.

## Riconoscimento automatico

Una piccola rete neurale (2 MB) cerca finestre, porte e balconi sulla foto raddrizzata. Gira sul computer o sul telefono, senza Internet. Su 90 facciate mai usate per l'addestramento:

| | Trovati | Proposte giuste |
|---|---|---|
| Finestre | 84% | 91% |
| Porte | 65% | 78% |
| Balconi | 59% | 68% |

Sulle stesse foto la 0.2.1 trovava l'80% delle finestre, il 64% delle porte e il 50% dei balconi.

I bordi proposti hanno un errore tipico del 5% circa su larghezza e altezza: **controllali e correggili** prima di usare le superfici. La rete è stata addestrata anche con persiane e tapparelle chiuse simulate. Le finestre larghe possono essere divise in due.

Il modello è addestrato con [CMP Facade Database](https://cmp.felk.cvut.cz/~tylecr1/facade/) (R. Tyleček, R. Šára, CC BY-SA, parti «base» ed «extended») e con le [facciate di San Pietroburgo](https://github.com/Urban-Research-Lab/building-facades-advertising-dataset) di Urban Research Lab (CC0), partendo da MobileNetV2 di [timm](https://github.com/huggingface/pytorch-image-models) (Apache 2.0). Il file `riconoscimento.bin` è distribuito con licenza CC BY-SA. Gli script sono in `tools/riconoscimento` del [repository Android](https://github.com/marcogiannini/boxmisura-android).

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
| `src/net.rs`, `src/detect.rs` | riconoscimento automatico (uguale a `Net.kt` e `Detect.kt` su Android) |
| `src/export.rs` | DXF, CSV, PDF |
| `src/app.rs`, `src/app/` | interfaccia grafica (egui) |
| `tools/esempio.py` | crea la foto di esempio, con misure vere note |

## Sostieni il progetto

BoxMisura è gratuito e open source. Se ti è utile puoi sostenerlo su [Ko-fi](https://ko-fi.com/marcosbox).

## Licenza

[MIT](LICENSE) © 2026 Marco Giannini - Marco's Box
