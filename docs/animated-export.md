# GIF- ja WebM-vienti

`motion_export::export_animated_sequence` renderöi saman PNG-ruutusarjan kuin
MP4-/ProRes-vienti (sama deterministinen evaluointi ja kello) ja koodaa sen
käyttäjän valitsemalla paikallisella FFmpegillä. FFmpegiä ei etsitä PATHista,
ladata eikä ajeta shellin kautta. Koodaus tapahtuu työsäikeessä, ja se on
peruutettavissa ja aikarajattu.

| Muoto | Enkooderi | Ääni | Huomio |
| --- | --- | --- | --- |
| GIF | FFmpegin natiivi `gif` | ei | Kaksivaiheinen paletti (`palettegen`/`paletteuse`, kiinteä Bayer-dither). Ruutuviiveet ovat sadasosasekunteja, joten esim. 24 fps pyöristyy; manifesti kirjaa nimellisnopeuden. |
| WebM | `libvpx-vp9`, ääni `libopus` | kyllä | Yksisäikeinen, `-row-mt 0`, vakiolaatu (`crf`). |

**Lisenssit ja paketointi.** Sovelluksen mukana toimitettava FFmpeg
(`scripts/build_ffmpeg_bundle.sh`, GPL-2.0-or-later) käännetään libx264:n lisäksi
libvpx 1.17.0:lla ja libopus 1.6.1:llä (molemmat BSD-3-Clause; lähteet SHA-256-
kiinnitetty, samat tarkistesummat kuin Homebrew-kaavoissa) sekä zlibillä (macOS:n
järjestelmäkirjasto). `--enable-zlib` oli puuttunut: `--disable-autodetect` poistaa
sen, ja ilman sitä FFmpegissä ei ole PNG-dekooderia, jota kaikki vientipolut
tarvitsevat. Skripti epäonnistuu nyt, jos PNG-dekooderi, `libvpx-vp9`, `libopus` tai
`gif` puuttuu. Lisenssitekstit (libvpx LICENSE ja PATENTS, opus COPYING) ja
lähteet kirjataan paketin `licenses/`- ja `SOURCES.txt`-tiedostoihin.

**Todennettu paketin FFmpegillä** (rakennettu 2026-12-15 tällä koneella, arm64,
macOS 27.2): `REAL_FFMPEG`/`KILSAT_TEST_FFMPEG`/`KILSAT_TEST_FFPROBE` osoittamassa
paketin binääreihin: kaikki 10 `--ignored real`-testiä läpi (GIF, WebM, ProRes HQ ja
4444, sekvenssi, animatic, streaming, MP4 H.264/AAC, upotettu taide, screen video).
Ennen `--enable-zlib`-korjausta paketin ffmpeg ei tunnistanut PNG:tä
(`Encoder not found`).

**Käyttöliittymä:** työpöytäsovelluksen vientipaneeli
(`apps/studio-desktop/src/sequence_panel.rs`, tausta `sequence_worker.rs`) tarjoaa
GIF- ja WebM-valinnat (`ExportFormat::Animated`). Painikkeiden toimintaa oikealla
FFmpegillä ei ole tässä päivityksessä kokeiltu käsin.

## Todennus

- Yksikkötestit (ei FFmpegiä): suodatinketju, virheelliset asetukset ja polut,
  peruutus tappaa enkooderin ja poistaa osittaisen tiedoston.
- Käsin ajetut testit (Homebrew-FFmpeg ja paketin FFmpeg) `REAL_FFMPEG=/absolute/ffmpeg cargo test -p motion-export --lib animated::tests::real -- --ignored`:
  ruutumäärä ffprobella = `report.frame_count` sekä GIF että WebM (Homebrew FFmpeg).
  Skaalausta (`max_width`) ei ole testattu oikealla FFmpegillä (fixture on 8x8).
- Visuaalista laatua tai toistoa selaimessa ei ole tarkastettu.
