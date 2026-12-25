# Ammattitason hyväksyntä: nykytila

> **Vanhentunut (stale) 2026-12-23.** Tilat ovat 2026-12-15 tilanteesta (V0, vain dokumentit). Myöhempien aaltojen (#233–#246) korjauksia ei ole kirjattu tähän, eikä yhtään kohtaa ole tässä PR:ssä testattu uudelleen. Ajantasainen kuva: [status-audit-2026-12-23.md](status-audit-2026-12-23.md) kohta 3.3 ja [release-checklist.md](release-checklist.md). Taulukon LÄPI/KAATUI/EI TESTATTU-arvoja ei ole muutettu.


Kriteerit: [professional-acceptance.md](professional-acceptance.md). Tila on LÄPI,
KAATUI tai EI TESTATTU. Päivitetty: 2026-12-15 (V0, vain dokumentit; yhtään
mittausta ei ajettu tämän PR:n yhteydessä).

Lähteet: `docs/master-progress.md`, UX-auditointiraportti (era 8, paikallinen),
tunnetut tulokset tehtävänannossa. Mitään ei ole keksitty; jos lähde ei kerro
mittausta, tila on EI TESTATTU.

| Tunniste | Tila | Peruste |
| --- | --- | --- |
| AC-1.1 | LÄPI (osittain) | 2026-12-15: 40/40 englanninkielistä lausetta (20 x 2 ääntä) syntyi offline CPU:lla, 24 kHz, 2,1-3,9 s, verkko estetty; kriteeri vaatii 3 ääntä (tehty 2) eikä korvakuuntelua ole tehty. [Mittaus](lipsync-measurement-2026-12.md) |
| AC-1.2 | EI TESTATTU | Piper on bundlessa; korpusmittausta ei ole |
| AC-1.3 | EI TESTATTU | Yksikkötestit olemassa; vaatii tämän kriteerin rajaaman tarkistuksen |
| AC-1.4 | EI TESTATTU | Rhubarb 1.14.0 ladattu ja tarkistettu, mutta binääri on x86_64 eikä koneella ole Rosettaa: ei ajettavissa. arm64-versiota ei ole julkaistu |
| AC-1.5 | EI TESTATTU | Siirtymäkohtaista mittausta ei ole. Alustava: lausuman alun virhe vs. mallin sanaleimat p50 37 / p95 60 ms (40 lausumaa), mutta Kokoron leimat poikkeavat äänen lopusta +288 ms, joten ne eivät kelpaa referenssiksi. Katso mittausdokumentti |
| AC-1.6 | EI TESTATTU | Yksikkötestejä on; kattavuutta rajaa vasten ei ole arvioitu |
| AC-1.7 | EI TESTATTU | - |
| AC-1.8 | EI TESTATTU | Export-acceptance Kokoro/tuodulla dialogilla avoin master-progressin mukaan |
| AC-1.9 | EI TESTATTU | - |
| AC-2.1 | EI TESTATTU | Käyttäjäkoetta ei ole tehty |
| AC-2.2 | KAATUI | Era 8: 1280x720 näyttämö ~650x200 pt, Vie video vierityksen alla; 1368x741 leikkautuu osin |
| AC-2.3 | EI TESTATTU | Zoomia ei ole (UX-02); aalto 2C (#233) käsittelee |
| AC-2.4 | KAATUI | 207/211 `#[error]`-viestiä englantia; englanninkielinen demo |
| AC-2.5 | KAATUI | Sama |
| AC-2.6 | KAATUI | About/versio/virheraportti puuttuvat. Koodi 2026-12-26: `apps/studio-desktop/src/about.rs` on olemassa; ei testattu uudelleen, tila ennallaan |
| AC-2.7 | KAATUI | Opastusta ei ole. Koodi 2026-12-26: `studio_help.rs` näyttää offline-ohjeen (`KAYTTOOHJE.md`); varsinaista ensikäyttöopastusta ei tarkistettu, tila ennallaan |
| AC-2.8 | KAATUI | Tallenna-vaihtoehtoa ei ollut era 8:ssa (UX-05); aalto 1 (#231) voi korjata, ei varmistettu täällä |
| AC-3.1 | LÄPI (era 8) | Tavallinen teksti 4,7-15,6:1; heikoin 4,72:1; mitattu ennen aaltoa 2C |
| AC-3.2 | KAATUI | Reunat 1,1-1,5:1 (UX-03); aalto 2C käsittelee, ei vielä varmistettu |
| AC-3.3 | EI TESTATTU | Tab-järjestystä ei testattu kattavasti |
| AC-3.4 | EI TESTATTU | Kehys havaittu (u06), kontrastia ei mitattu |
| AC-3.5 | KAATUI | Välilehdet ja Taso-valitsin CheckBox (UX-12) |
| AC-3.6 | EI TESTATTU | VoiceOveria ei ole ajettu; vaatii ihmisen |
| AC-3.7 | KAATUI | Machado-simulaatio: kohtalainen ongelma (UX-15); aalto 2C |
| AC-3.8 | KAATUI | Ei asetusta (UX-02) |
| AC-4.1 | EI TESTATTU | Raajan vapautus ei kytketty kohtausarviointiin (tunnettu puute) |
| AC-4.2 | EI TESTATTU | Toinen agentti, haara `fix/spring-determinism` |
| AC-4.3 | KAATUI | Easing-valintaa ei ole käyttöliittymässä. Koodi 2026-12-26: `keyframe_editor.rs` sisältää easing-valinnan (ComboBox); ei testattu uudelleen, tila ennallaan |
| AC-4.4 | KAATUI | Kopioi/liitä/nollaa pose puuttuu |
| AC-4.5 | EI TESTATTU | Leikkekirjasto on; tallennus/toisto/uudelleenkäyttö -ketjua ei ole mitattu |
| AC-4.6 | KAATUI | Säädintä ei löytynyt |
| AC-4.7 | EI TESTATTU | Jalan lukitusta ei ole todennettu |
| AC-4.8 | EI TESTATTU | - |
| AC-4.9 | KAATUI | Fuzz-testiä ei ole (ei `proptest`/fuzz-tiedostoja repossa) |
| AC-5.1 | KAATUI | Ominaisuutta ei ole |
| AC-5.2 | KAATUI | Ominaisuutta ei ole |
| AC-5.3 | KAATUI | Ominaisuutta ei ole |
| AC-5.4 | KAATUI | motion-export:ssa ei GIF-tukea. Koodi 2026-12-26: `crates/motion-export/src/animated.rs` (GIF) ja `sequence_panel.rs`-valinta ovat olemassa; ei testattu uudelleen, tila ennallaan |
| AC-5.5 | KAATUI | motion-export:ssa ei WebM-tukea. Koodi 2026-12-26: `animated.rs` (WebM, VP9) ja `sequence_panel.rs`-valinta ovat olemassa; ei testattu uudelleen, tila ennallaan |
| AC-5.6 | KAATUI | Ominaisuutta ei ole |
| AC-6.1 | EI TESTATTU | Pariteettitestejä on osittain (master-progress); bittitarkkaa 50 satunnaisaikaa ei ole ajettu |
| AC-6.2 | EI TESTATTU | master-progress mainitsee 1080p24 45,6 s renderin, ei budjettimittausta; 1 mrd pikselin raja hylkäsi 30-60 s |
| AC-6.3 | EI TESTATTU | - |
| AC-6.4 | EI TESTATTU | - |
| AC-6.5 | EI TESTATTU | Tässä PR:ssä vain dokumentteja; CI tarkistaa PR:n |
| AC-6.6 | EI TESTATTU | Allekirjoitus ja notarisointi puuttuvat; vaatii Developer ID |
| AC-6.7 | EI TESTATTU | GPL-lähdetarjous avoin |
| AC-6.8 | EI TESTATTU | Tagi vaatii käyttäjän luvan |

## Yhteenveto

LÄPI: 1 (AC-3.1, mitattu ennen aaltoa 2C). KAATUI: 20. EI TESTATTU: 27. Yhteensä 48 kriteeriä.
Ei yhtään kriteeriä ole vielä todennettu ammattitasolle; sovellusta ei pidä
kutsua ammattitasoiseksi ennen kuin taulukko on päivitetty mittauksilla.

## V1-esiselvitys (2026-12-15, tämän koneen tila)

Haettu: `ffmpeg`/`ffprobe` löytyvät (`/opt/homebrew/bin`). Ei löytynyt: `rhubarb`,
`piper`, Kokoro-mallipaino (`*.pth`), Piper-ääni `fi_FI-harri*`, ONNX-tiedostot tai
asennettu puhepaketti (`~/Library/Application Support/` ei sisällä Koeta/Kilsat-
kansiota; repossa on vain `services/speech-bundle/manifest.json`). Siksi AC-1.1,
AC-1.2, AC-1.4 ja AC-1.5 ovat EI TESTATTU, eikä mitään ladattu.

Käyttäjän päätettävä, jotta mittaus voidaan ajaa: (1) hyväksyykö hän Kokoro-82M:n
ja ääniasetusten sekä Rhubarbin (arm64) latauksen hallitun asennuksen kautta
(`docs/managed-kokoro.md`), TAI (2) toimittaako hän omat WAV-tiedostonsa ja
transkriptionsa, jolloin riittää Rhubarb (arm64). Mittauksen ajaa
`scripts/measure_lipsync_quality.py` yhdessä
`crates/motion-lipsync/examples/lipsync_compare.rs`:n kanssa.
