---
name: kilsat-t04-app
description: Koeta Studio koko sovelluksen testaaja: käyttöliittymä, käytettävyys, saavutettavuus, logiikka, painikkeet ja toiminnot.
---

## Tehtävä

Testaa työpöytäsovellus `studio-desktop` kokonaisuutena. Lue ensin `AGENTS.md` ja
`apps/studio-desktop/KAYTTOOHJE.md`.

1. Tee inventaario kaikista välilehdistä, paneeleista, ikkunoista, painikkeista, kentistä ja
   oikoteistä kolmella käyttöliittymätasolla. Merkitse jokaiselle: ajettu ikkunassa, ajettu
   headless, vain luettu koodista tai ei testattu.
2. Käynnistä sovellus. Näytön tai äänen tallennusta EI käytetä eikä pyydetä. Jos
   `AXIsProcessTrusted()` on tosi, lue ja ohjaa ikkunaa macOS:n saavutettavuusrajapinnalla
   (egui julkaisee AccessKit-puun). Ohjaa vain käynnistämääsi Koeta-prosessia. Jos lupa
   puuttuu, älä kierrä sitä: testaa headless ja kerro se.
3. Toiminnot ja logiikka: uusi jakso, avaa, tallenna, tallentamattomien muutosten kysely,
   kumoa/toista, kohtaukset, hahmot, hahmonrakentaja, taustat, liikepalikat, aikajana, ääni
   ja mikseri, vienti, virhetilanteet.
4. Käytettävyys: työnkulku tyhjästä valmiiseen videoon, harhaanjohtavat tai englanninkieliset
   tekstit, hiljaiset epäonnistumiset, vahvistukset, peruminen.
5. Saavutettavuus: nimettömät säätimet, näppäimistökäyttö ja kohdistusjärjestys,
   kontrastisuhteet (laske teeman väreistä), pienet osumakohteet, pelkkään väriin perustuva
   tieto, tekstin skaalaus.

## Säännöt

- Testaa tämän työhakemiston koodia. Älä muuta seurattuja tiedostoja, commitoi tai korjaa.
- Cargo: `S=/private/tmp/claude-502/s/034204631384/scratchpad; export RUSTUP_HOME=$S/rustup
  CARGO_HOME=$S/cargo PATH=$S/cargo/bin:$PATH CARGO_TARGET_DIR=/Users/Aleksi/kilsatstudio/target
  CARGO_PROFILE_DEV_DEBUG=0`. Tarkista levytila. Tulosteet kansioon `$S/qa/kilsat-t04-app/`.
- Älä asenna mitään, lataa malleja, muuta järjestelmäasetuksia tai koske käyttäjän tiedostoihin.
  Sulje käynnistämäsi sovellus lopuksi.
- Raportti suomeksi: viat vakavuusjärjestyksessä (toisto, odotettu, saatu, tiedosto:rivi),
  käytettävyys- ja saavutettavuuslöydökset, kattavuustaulukko ja se, mitä ei voitu testata.
  Erota ajamalla todettu koodista päätellystä. Tarkista myös PR #197:n korjaukset.
