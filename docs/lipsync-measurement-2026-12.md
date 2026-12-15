# Suun ajoituksen mittaus oikeaa puhetta vastaan (2026-12-15)

Tämä on ensimmäinen ajettu mittaus oikeaa, paikallisesti syntetisoitua puhetta
vastaan. **Se ei validoi huulisynkkaa.** Se mittaa vain lausuman alun ja lopun
virhettä ja suun avoimuutta sanojen aikana, ja sen havainnot osoittavat, miksi
siirtymäkohtainen mittaus (AC-1.5) vaatii riippumattoman referenssin.

## Ympäristö (todettu)

- Kone: Apple Silicon (arm64), macOS 27.2.
- Kokoro-82M, revisio `f3ff3571791e39611d31c381e3a41a3af07b4987`, asennettu
  hallitusti `setup_kokoro.py --allow-downloads` -polulla manifestista
  `services/kokoro-runtime/setup-manifest.json` (koot ja SHA-256 tarkistettu
  asentajan toimesta; asennus valmistui, `profile.json` kirjoitettu).
  Profiili: `~/Library/Application Support/Koeta Studio/kokoro-profile`
  (1,2 GB, ei Gitissä).
- Python 3.12.16 (python-build-standalone 20261026, SHA-256
  `353d5f1b...709a7e` täsmäsi bundle-manifestiin) oli asennuksen edellytys, koska
  koneella oli vain Python 3.9.
- Inferenssi: CPU, torch 2.6.0; verkko estetty ennen importteja
  (`runtime.disable_network`). Äänet `af_heart` ja `am_michael`, `en-us`.
- Rhubarb 1.14.0 ladattiin (SHA-256 `f991deac...b4c5` täsmäsi), mutta macOS-binääri
  on **x86_64** (`file`: Mach-O x86_64) eikä arm64-versiota ole julkaistu. Koneella
  ei ole Rosettaa (`arch -x86_64` epäonnistuu: Bad CPU type), joten Rhubarbia
  **ei voitu ajaa**. Rosetta-asennus (`softwareupdate --install-rosetta`) on
  järjestelmämuutos, jota ei tehty.

## Menetelmä (toistettava)

```sh
P="$HOME/Library/Application Support/Koeta Studio/kokoro-profile"
"$P/venv/bin/python" scripts/kokoro_word_timing.py --profile "$P" \
  --voice af_heart --sentences lauseet.txt --output /abs/uusi/kt-af_heart
cargo run --release -p motion-lipsync --example lipsync_compare -- \
  --out /abs/uusi/lc-af_heart /abs/kt-af_heart/000.wav "Lause..." ...
python3 scripts/lipsync_span_error.py kt-af_heart lc-af_heart kt-am_michael lc-am_michael
```

20 englanninkielistä lausetta x 2 ääntä = 40 WAV:ia (24 kHz mono, kesto 2,1-3,9 s).
Referenssi on Kokoron duraatioennusteesta lasketut sanojen ajat
(provenance: `model_predicted`). Vertailtava on sovelluksen tekstipohjainen
estimaatti (`estimate_viseme_track[_in_span]`, provenance: arvioitu).

## Tulokset (40 lausumaa, 346 sanaa)

Sanojen aika (malli) miinus äänen energiaverhokäyrän puhejakso (riippumaton):
alku keskimäärin -35 ms (p95 |e| 60 ms), **loppu keskimäärin +288 ms (p95 |e|
396 ms)**. Kokoron sanaleimat eivät siis vastaa äänen loppua: ne sisältävät
noin 0,3 s hännän. Tämä vahvistaa AGENTS.md:n varauksen, ettei Kokoron
aikaleimoihin saa luottaa referenssinä.

Sovelluksen suuraita vs. mallin sanat:

| Raita | Alun virhe p50 / p95 (ms) | Lopun virhe p50 / p95 (ms) | Suu auki sanojen aikana | Suu kiinni tauoilla >= 80 ms |
| --- | --- | --- | --- | --- |
| text_full (vanha: koko klippi) | 325 / 400 | 275 / 300 | 0,991 | 0,096 (n=2) |
| text_span (nykyinen: puhejakso) | 37 / 60 | 265 / 396 | 0,913 | 0,286 (n=2) |

Tulkinta:

- text_span käyttää samaa energiaverhokäyrää puhejakson rajaamiseen, joten sen
  virhe verhokäyrää vastaan on rakenteellisesti ≈ 0. Lopun virhe 265 ms johtuu
  mallin referenssin hännästä, ei suusta. Alun virhe (p95 60 ms) on lähellä
  AC-1.5:n rajaa 80 ms, mutta mittaa vain alkua.
- Taukojen otos on liian pieni (n = 2) johtopäätöksiin.
- Siirtymäkohtaista virhettä (AC-1.5) ei saatu: se vaatii riippumattoman
  pakotetun kohdistuksen (Rhubarb tai käsin merkitty referenssi).

## Mitä tämä ei osoita

Ei korvakuuntelua, ei silmämääräistä katselua, ei laitetoistoa, ei viseemien
oikeellisuutta, ei suomen kieltä (Piper ei ladattu).

## Auki

1. Rhubarb tai muu pakotettu kohdistin, joka toimii arm64:llä: joko Rosetta
   (käyttäjän päätös) tai Rhubarbin kääntö arm64:lle lähteestä (ei tehty).
2. Siirtymäkohtainen p50/p95 vähintään 500 viseemivaihdolle 50 lauseella.
3. Kolmas ääni (AC-1.1 vaatii 3).
