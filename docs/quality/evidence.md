# Hyväksymisnäyttö ja työn siirto

Kopioi tämä pohja PR-kuvaukseen. Liitä vain omaa tai jaettavaksi hyväksyttyä aineistoa. Pidä käyttäjän projektit, puhetallenteet, tunnukset ja allekirjoitusavaimet paikallisina.

| Kenttä | Täytettävä tieto |
|---|---|
| Tehtävä | K-tunnus, agentti, rajaus, työhaara ja lähtöcommit |
| Tila | Avoin, työn alla, PR avoin, yhdistetty, odottaa koetta, estynyt tai hyväksytty |
| Lähtötilanne | Toisto-ohje, odotus, havainto ja tiedostot |
| Muutos | Käyttäjälle näkyvä tulos ja yhteensopivuus |
| Tarkistukset | Komennot, commit, tulokset, ohitukset, CI-linkit |
| Hyväksymiskoe | Laitteisto, sovellusversio, aineisto, mitatut arvot ja vertailu tavoitteeseen |
| Avoin | Mitä ei testattu, syy ja seuraava konkreettinen askel |

## Tarkistukset

Rust-muutoksissa aja työtilan juuressa seuraavat komennot. Aja myös muutetun palvelun omat testit.

```sh
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
```

Kokoro-palvelua muutettaessa aja myös `python3 -m unittest discover -s services/kokoro-runtime/tests -v`. Erottele CI-jonoon jäänyt työ, peruutus ja todellinen testivirhe. Merkitse jokainen ajamatta jäänyt koe avoimeksi. Älä muuta hyväksymisehtoa saadaksesi testin läpi.

## Yhteinen tuotantokoe

1. Avaa erillinen testiprojekti. Kirjoita Ainon ja Ranen keskustelu. Tallenna, muuta yksi rivi ja kumoa. Tarkista tallennuspolku, muistiinpanot ja hyväksynnät.
2. Valmistele ensin oma WAV, sitten asennetut FI- ja EN-äänet erikseen. Älä lataa malleja ilman lupaa. Kirjaa synteesin, ajoituksen ja kuuntelun tulokset erikseen.
3. Lukitse otos, muuta taukoa ja tarkista käsin tehdyt eleet. Vertaa esikatselua ja vientiä alussa, leikkauksessa ja lopussa.
4. Avaa MP4 ulkoisessa soittimessa. Tarkista ääni, suun liike, tekstitys ja rajaus. Toista asennetulla paketilla ilman verkkoa. Kirjaa epäonnistumiset aikakoodeineen.
5. Noudata [käyttäjäkokeen](../research/product-review.fi.md) ryhmiä ja aikatavoitteita. Erota havaittu käyttäjäkokemus automatisoidun kokeen tuloksesta.
