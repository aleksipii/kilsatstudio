# Ensikäynnistyksen tehtäväkoe ("5 minuutin koe")

Mittaa kriteeriä AC-2.1 ([professional-acceptance.md](professional-acceptance.md)):
uusi käyttäjä pääsee ensimmäisellä käynnistyksellä ilman ulkopuolista ohjetta
animaatioon, tallennukseen ja vientiin. Tämä tiedosto kuvaa tehtävän, mitattavat
vaiheet ja sen, mikä on mitattu koneella ja mikä vaatii oikean ihmisen.

Tila on aina **LÄPI**, **KAATUI** tai **EI TESTATTU** (syy kirjataan). Ajettu
ikkunatesti ei ole käyttäjätutkimus: se osoittaa, että polku on mahdollinen ja
kuinka monta toimenpidettä se vaatii, ei sitä, että vieras ihminen löytää sen.

## Lähtötila

- Tyhjä HOME (ei `settings.json`-tiedostoa, ei palautustiedostoa).
- Sovellus käynnistetään ilman tiedostoargumenttia.
- Ei ääntä, TTS:ää eikä kameraa. Vienti tehdään äänettömänä (Vie pelkkä liike).
- Käyttäjälle ei anneta ohjetta. Koehenkilön ainoa tehtävänanto:

  > Tee animaatio, jossa hahmo vilkuttaa ja sanoo jotakin. Tallenna se ja vie siitä video.

## Mitattavat vaiheet

Kukin vaihe kirjataan: onnistuiko (kyllä/ei), toimenpiteiden määrä
(napsautus, näppäinpainallus, tekstin kirjoitus = 1 kappale kutakin) ja kulunut aika.
"Odotettu polku" on se, jonka opastus ohjaa; koehenkilö saa löytää muunkin.

| # | Vaihe | Hyväksymisehto | Odotettu polku |
| --- | --- | --- | --- |
| 1 | Tervetuloikkuna näkyy | Ikkuna näkyy ilman toimenpidettä; kolme valintaa luettavissa | käynnistys |
| 2 | Opastettu animaatio alkaa | Uusi projekti ja opastuspalkki näkyvät | Tee uusi animaatio |
| 3 | Hahmo valittu | Opastus etenee vaiheeseen 2/7 | napsauta hahmoa Hahmot-listasta |
| 4 | Liike lisätty | Aikajanalle ilmestyy palkki | napsauta palikkaa (Vilkutus) |
| 5 | Toisto | Toista liike painettu, opastus etenee | Toista liike |
| 6 | Repliikki lisätty | Kohtaukseen tulee tekstirepliikki | + Tapahtuma, Repliikki, Käytä |
| 7 | Tallennus | Tiedosto syntyy levylle | Tallenna, nimi, kansio |
| 8 | Vientivälilehti | Vie video -välilehti auki | Vie video |
| 9 | Vienti | Kuvat (tai video) tuloskansiossa | Vie pelkkä liike (äänetön) |

Läpäisyraja (ehdotus, käyttäjä voi muuttaa): vaiheet 1-9 onnistuvat ja koko polku
on tehtävissä enintään 5 minuutissa ilman ohjetta.

## Koneella ajettu osa

### Yksikkötason polku (cargo test)

`welcome::tests::the_guided_animation_runs_from_real_actions_to_an_export`
ajaa opastuksen oikeilla napsautuksilla (egui-tapahtumat ilman ikkunaa):
hahmon valinta, palikka, toisto, repliikki, tallennus, vientivälilehti, vienti
(PNG-kuvasarja). Testi laskee napsautukset. Se ei avaa natiivia dialogia: tallennuspolku
asetetaan koodista, koska tiedostopaneeli on järjestelmän ikkuna.

### Ikkunatesti (drv, oikea ikkuna)

**EI TESTATTU (osittain).** Ajossa 2026-12-17 macOS:n näyttö oli lukittu
(`CGSSessionScreenIsLocked`, etualalla `loginwindow`), joten `drv` ei saanut
syötettä ikkunaan (`NOT FRONTMOST: loginwindow`). Vaiheita 2-9 ei ajettu oikeassa
ikkunassa, eikä toimenpiteitä tai kulunutta aikaa mitattu ikkunasta.

Ajettiin ja katsottiin vain ikkunakohtaiset kuvakaappaukset (kuvaus ei tarvitse etualaa),
HOME tyhjä:

- `testi-era15/g01-tervetuloa.png`: tyhjä HOME, ensikäynnistys. Tervetuloikkuna
  näkyy keskellä ilman toimenpiteitä, kolme isoa valintaa ja "Älä näytä enää"
  luettavissa; taustalla suomenkielinen esimerkki "Tervetuloa" (2 kohtausta,
  4 repliikkiä). Vaihe 1: LÄPI (silmämääräinen katselmus kuvasta).
- `testi-era15/g02-esimerkki-ilman-tervetuloa.png`: `welcome_dismissed: true`
  asetuksissa, ikkuna ei avaudu. Havainto: kapealla ikkunalla (1408x778) palikat
  ovat aikajanan pienen alueen alla ja vaativat vieritystä; opastus vierittää
  korostettavan palikan näkyviin, mutta tätä ei ole nähty oikeassa ikkunassa.

Uusinta: aja sama ajuri, kun näyttö ei ole lukittu, ja täytä alla oleva taulukko.

## Tulokset

| # | Vaihe | Tila | Toimenpiteitä | Huomio |
| --- | --- | --- | --- | --- |
| 1 | Tervetuloikkuna näkyy | LÄPI (kuvasta) | 0 | g01-kuva |
| 2 | Opastus alkaa | LÄPI (cargo test) / ikkuna EI TESTATTU | 1 | |
| 3-9 | Hahmo, palikka, toisto, repliikki, tallennus, vientivälilehti, vienti | LÄPI (cargo test, egui-tapahtumat) / ikkuna EI TESTATTU | 9 napsautusta yhteensä (EMMA, väärä painike Toista liike, Vilkutus, + Tapahtuma, Repliikki, Käytä, Tallenna, Vie video, Vie pelkkä liike) | Ilman väärää painallusta 8. Aikaa ei mitattu: testi ei mittaa ihmisen aikaa. Tekstikenttää ei kirjoitettu (oletusrepliikki). Vienti PNG-kuvina, MP4 ei testattu |

## Mitä tämä ei todista

- Ei todista, että vieras ihminen ymmärtää tekstit: AC-2.1 vaatii edelleen moderoidun
  kokeilun 5 hengellä (`docs/usability-trial.md`).
- Ääntä, puhesynteesiä, huulisynkkaa ja kameraa ei testattu.
- MP4-vienti vaatii FFmpegin; ajossa käytetty muoto on kirjattu tuloksiin.
