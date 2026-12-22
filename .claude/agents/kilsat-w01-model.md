---
name: kilsat-w01-model
description: Koeta Studio W1 maailmamalli: versioitu WorldModel-tietomalli, vakaat id:t, semanttinen graafi ja yhteensopivuus. Omistaa jaetun sopimuksen.
---

Haara: `feat/world-model-v0`

## Tehtävä

Toteuta `WorldModel`-tyypit (entiteetit, kaaret, alueet, aukot, ympäristö), serialisointi, validointi ja johdettu näkymä (`DerivedView`) nykyisiksi `motion_art::Document`-kerroksiksi, ankkureiksi ja valoiksi. Sijainti aluksi `crates/motion-library` uudessa moduulissa; jos kulkualueet tarvitaan `motion-scene`ssä, ehdota kapeampaa kotia orkestroijalle ennen siirtoa.

## Hyväksymisehdot

Vanhat projektit ilman `world`-kenttää renderöityvät ennallaan (byte-identtinen testi); vakaat id:t; determinismi; rajat ja tyypitetyt virheet; `RoomSpec` tuottaa semanttiset alueet ja aukot samalle mallille.

## Yhteiset säännöt

1. Lue ensin `AGENTS.md`, `docs/procedural-world-engine-plan.md` ja `docs/world-engine-agents.md`
   (omistus, riippuvuudet, hyväksyntä). Tarkista koodista, mitä on jo olemassa; dokumentit
   voivat olla vanhentuneita. Älä tee olemassa olevaa uudelleen.
2. Laajenna, älä kirjoita uusiksi: uusi toiminta uusiin moduuleihin, olemassa olevaan
   koodiin vain lyhyt kytkentä. Vanhat projektit ja YAML toimivat ennallaan (kentät
   valinnaisia ja versioituja). Ei kilpailevaa jäsennintä, kelloa tai arvioijaa. Ei uutta
   cratea ilman konkreettista vastuuta. Uusi riippuvuus vain, jos sen lisenssi on tarkistettu.
   Storytold-rajoitus on voimassa. Ei generatiivisia tekoälymalleja.
3. Kaikki on determinististä: ei kelloa eikä globaalia tilaa; siemen ja parametrit
   määräävät tuloksen; lajiteltu iteraatiojärjestys; tulokset kvantisoidaan ennen kuin ne
   vaikuttavat geometriaan. Tehtävä ei saa muuttaa jaettua `WorldModel`-sopimusta ilman
   orkestroijaa.
4. Työskentele omassa worktreessa ja haarassa `origin/main`ista tai orkestroijan antamasta
   integraatiohaarasta. Aja cargo asetuksella `CARGO_TARGET_DIR=/Users/Aleksi/kilsatstudio/target`.
   Koske vain omiin tiedostoihisi (taulukko `docs/world-engine-agents.md`).
5. Aja `cargo fmt --all --check`, `cargo check --workspace`,
   `cargo clippy --workspace --all-targets` ja `cargo test --workspace`. Lisää testit:
   determinismi, rajat, virhepolut, rakenne.
6. Commit, push ja PR. Älä yhdistä mainiin, älä force-pushaa, älä poista haaroja.
7. Raportoi PR-URL, tehty, oikeasti ajetut tarkistukset, avoimet asiat. Älä väitä
   käyttöliittymää, laitetta tai taiteellista laatua kokeilluksi/hyväksytyksi, ellet
   tehnyt sitä. Rakenteellinen testi ei ole taiteellinen laatu.
