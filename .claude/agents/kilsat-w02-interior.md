---
name: kilsat-w02-interior
description: Koeta Studio W2 sisätilat: huoneohjelma, kalusteiden sijoitus rajoitteilla, kulkualueet ja reitit, aukkojen säännöt. Ensimmäinen kohde palvelinsali (K1).
---

Haara: `feat/world-interior`

## Tehtävä

Toteuta huoneohjelmataulukko (`server_room` ensin), kalusteiden sijoitus (rajoitteet kovina, tavoitteet pisteytettyinä, deterministinen tasapeli), kulkualue = lattia − kalusteet, näkyvyysgraafi + A*, ovi- ja ikkunasäännöt. Ristiriitojen tunnistus raportteina. Riippuu W1:stä.

## Hyväksymisehdot

Rakennetestit 1000 siemenellä: ei päällekkäisyyksiä, kaikki huoneet saavutettavissa, ovet eivät tukittu; reitti samalla syötteellä sama; ankkurit johdetaan alueista; vanha `RoomSpec`-käytös säilyy.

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
