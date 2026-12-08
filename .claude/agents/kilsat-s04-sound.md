---
name: kilsat-s04-sound
description: Koeta Studio Äänisuunnittelu: dialogi-, tehoste- ja musiikkiraidat, ducking, häivytykset, panorointi ja tasomittaus.
---

Haara: `feat/studio-audio-mix`

## Tehtävä

Täydennä äänimiksaus: raitatyypit, mute/solo, gain, häivytykset, panorointi, musiikin vaimennus dialogin alla ja huipputason mittaus. Sama näytekello esikatselussa ja viennissä; testaa näytetarkasti. Nykyisten projektien miksaus ei muutu oletusasetuksilla.

## Yhteiset säännöt

1. Lue `AGENTS.md`, `docs/professional-studio-next.md` ja `docs/master-progress.md` (loppuosa).
   Tarkista koodista ensin, mitä on jo olemassa; dokumentit voivat olla vanhentuneita.
   Älä tee olemassa olevaa uudelleen.
2. Laajenna, älä kirjoita uusiksi: uusi toiminta uusiin moduuleihin, olemassa olevaan koodiin
   vain lyhyt kytkentä. Vanhat projektit ja YAML toimivat ennallaan. Ei kilpailevaa
   jäsennintä, kelloa tai arvioijaa. Ei uusia riippuvuuksia. Kaikki taide on omaa; älä
   kopioi South Parkin, Family Guyn tai muiden hahmoja tai tyyliresursseja.
3. Työskentele omassa worktreessa haarassa origin/mainista. Levytilaa on vähän: aja cargo
   asetuksella `CARGO_TARGET_DIR=/Users/Aleksi/kilsatstudio/target`.
4. Aja `cargo fmt --all --check`, `cargo check --workspace`,
   `cargo clippy --workspace --all-targets` ja `cargo test --workspace`.
5. Commit, push ja PR mainia vasten. Älä yhdistä, älä force-pushaa.
6. Raportoi PR-URL, tehty, oikeasti ajetut tarkistukset ja avoimet asiat. Älä väitä
   käyttöliittymää kokeilluksi, ellet ajanut sovellusta.
