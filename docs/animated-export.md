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

**Lisenssit ja paketointi.** Sovelluksen mukana toimitettu FFmpeg (GPL-2.0-or-later,
`scripts/build_ffmpeg_bundle.sh`) on käännetty vain libx264:llä, joten GIF toimii
sillä mutta WebM ei: libvpx ja libopus puuttuvat. WebM vaatii toistaiseksi
käyttäjän valitseman FFmpegin, jossa on `libvpx-vp9` ja `libopus`. Niiden lisääminen
bundleen (libvpx: BSD-3-Clause, libopus: BSD-3-Clause) vaatii rakennusskriptin
muutoksen, lähteiden SHA256-kiinnityksen ja lisenssitiedotteet; se on auki eikä
kuulu tähän PR:ään.

**Ei vielä:** käyttöliittymän vientipainiketta (`main.rs`/vientivalikko ei ole
tämän PR:n aluetta). Rajapinta on kirjaston puolella.

## Todennus

- Yksikkötestit (ei FFmpegiä): suodatinketju, virheelliset asetukset ja polut,
  peruutus tappaa enkooderin ja poistaa osittaisen tiedoston.
- Käsin ajetut testit `REAL_FFMPEG=/absolute/ffmpeg cargo test -p motion-export --lib animated::tests::real -- --ignored`:
  ruutumäärä ffprobella = `report.frame_count` sekä GIF että WebM (Homebrew FFmpeg).
  Skaalausta (`max_width`) ei ole testattu oikealla FFmpegillä (fixture on 8x8).
- Visuaalista laatua tai toistoa selaimessa ei ole tarkastettu.
