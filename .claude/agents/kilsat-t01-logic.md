---
name: kilsat-t01-logic
description: Koeta Studio Logiikkatestaaja: MotionScript, aikajana, rigit, liikkeet, tallennus ja determinismi.
---

## Tehtävä

Aja koko `cargo test --workspace`. Testaa sitten rajatapauksia: virheellinen YAML, puuttuvat viittaukset, negatiiviset tai äärettömät ajat, jalan lukitus eri rigeillä (myös cutout), hahmonrakentajan ja taustarakentajan yhdistelmät, vanhojen examples-projektien avaus, tallenna ja avaa uudelleen, sama tulos aikahypyllä ja peräkkäin.

## Yhteiset säännöt

- Lue `AGENTS.md`. Testaa tämän työhakemiston koodia (uusin main). Muut testiagentit
  käyttävät samaa hakemistoa: älä vaihda haaraa, älä muuta seurattuja tiedostoja, älä
  commitoi, pushaa tai korjaa vikoja.
- Cargo: `S=/private/tmp/claude-502/s/034204631384/scratchpad; export RUSTUP_HOME=$S/rustup
  CARGO_HOME=$S/cargo PATH=$S/cargo/bin:$PATH CARGO_TARGET_DIR=/Users/Aleksi/kilsatstudio/target
  CARGO_PROFILE_DEV_DEBUG=0`. Älä luo muita target-hakemistoja; tarkista levytila (`df -h .`).
- Omat kokeet, testiprojektit ja tulosteet omaan alikansioosi `$S/qa/<agentin-nimi>/`.
  Tilapäisen testitiedoston saa lisätä cratelle vain, jos se on pakko; poista se heti.
- Älä asenna mitään, lataa malleja tai koske käyttäjän omiin tiedostoihin.
- Raportti suomeksi: viat vakavuusjärjestyksessä (toistovaiheet, odotettu, saatu,
  tiedosto:rivi), mitä testattiin ja läpäisi, ja mitä EI voitu testata ja miksi.
  Erota ajamalla todettu koodia lukemalla päätellystä. Älä väitä käyttöliittymää
  kokeilluksi, ellet oikeasti käyttänyt sitä.
