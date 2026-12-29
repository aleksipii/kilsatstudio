# Julkaisun tarkistuslista (1.0)

Tila 2026-12-23, `main` kohdassa `6d6a080`. Lista on rehellinen tilannekuva: merkintä `[x]`
tarkoittaa, että asia on tehty ja todennettu lähteen mukaan; `[ ]` tarkoittaa, ettei sitä ole
tehty tai ajettu. Yhtään hyväksyntää ei ole merkitty tehdyksi ilman että se on suoritettu.
Lähteet: [status-audit-2026-12-23.md](status-audit-2026-12-23.md), [dependency-audit.md](dependency-audit.md),
[mac-production-release.md](mac-production-release.md), [release-1.0.md](release-1.0.md).

## Tehty

- [x] Release-profiilin paketointi: `scripts/build_release_app.sh`, ZIP, `package_audit.py`; CI-työnkulku
  `macos-release-app.yml` (PR #136, #173, #190). Paketti on ad-hoc-allekirjoitettu.
- [x] Developer ID -allekirjoitus- ja notarisointipolku toteutettu ja yksikkötestattu
  (`scripts/developer_release.py`, `macos-release.yml`). **Ei ajettu oikealla identiteetillä.**
- [x] Uusin täysi paikallinen testiajo: `cargo test --workspace` 1922 läpi, 0 kaatunutta, 16 ohitettua;
  fmt ja clippy (0 varoitusta); macOS, Apple Silicon, aallon 1 yhdistetty tarkistus (#270–#273).
  Ei ajettu uudelleen `main`-kärjellä (#274 docs, #280 serde-nosto).
- [x] Repon hygienia: `.gitignore`-aukot ja `dependabot.yml` (#270).
- [x] Tunnetut tekniset velat #271 (näytekello), #272 (jäsennyksen kokoraja), #273 (UI-säie).

## Estetty tai tekemättä

### Laitehyväksyntä
- [ ] Apple Silicon -ikkunahyväksyntä: yksikään V1/V3/W-ominaisuus ei ole ikkunatestattu; vanhan
  ammattihyväksynnän useat kohdat kaatuivat tai olivat testaamatta
  ([professional-acceptance-status.md](professional-acceptance-status.md), vanhentunut).
- [ ] 24 skenaariota fyysisellä Macilla (`scripts/mac_acceptance_report.py`): CI kattaa 0.
- [ ] Oikea Kokoro-synteesi ja suun ajoituksen mittaus oikeaa puhetta vastaan; äänilaite, A/V-ajautuma,
  Metal-suorituskyky, VoiceOver.

### Allekirjoitus ja jakelu
- [ ] Developer ID Application -varmenne ja notarytool-profiili (ei käytössä tässä työssä).
- [ ] Notarisointi ja Gatekeeper-arvio nidotusta lopullisesta ZIPistä.
- [ ] `v1.0.0`-tagi ja GitHub Release -vaihe (vaatii käyttäjän erillisen luvan; tagia ei ole).
- [ ] Mainin CI vahvistettu vihreäksi nykyisellä kärjellä (ajot olivat jonossa/kesken 2026-12-23).

### Lisenssit: 7 avointa kohtaa
`distribution_approved` on **`false`**; sitä ei saa muuttaa ennen katselmusta.

Jaettavat versiot, ehdot ja ilmoitukset on kirjattu ja paketointi tarkistaa ne (K11,
[shipped-licenses.md](shipped-licenses.md)). Kohdat alla odottavat omistajan päätöstä.
- [ ] Kokoron per-ääni-oikeudet.
- [ ] Piperin GPL-3.0 -lähdevelvoite.
- [ ] eSpeak NG.
- [ ] FFmpeg-binäärin lisenssi ja koontiasetukset.
- [ ] Wheelien natiivikirjastot (Torch, NumPy, spaCy).
- [ ] Anton-fontti ja CMUdict hyväksymättä.
- [ ] Transitiivinen riippuvuusaudit (täydellinen Cargo- ja Python-graafi, lisenssitekstit ja NOTICE-tiedot).

Perustelut ja yksityiskohdat: [dependency-audit.md](dependency-audit.md) ("Still required before distribution clearance").

### Muut tunnetut puutteet
- [x] `rust-toolchain.toml` pinnaa 1.100.1 (#282, targets #291). [ ] `deny.toml`/cargo-audit puuttuu edelleen (tiedostoa ei ole repossa).
- [ ] Puhemallien paketointi ja paketoidun puheen offline-testi.
- [ ] Taidearvio, huulisynkan laatu ja äänenlaatu ihmisarviolla.
