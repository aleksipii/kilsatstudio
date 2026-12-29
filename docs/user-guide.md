# Koeta Studio: käyttöopas

Tämä opas kuvaa, miten Koeta Studio asennetaan ja otetaan käyttöön macOS:llä. Se perustuu
repositoryn dokumentteihin ja koodiin ([release-1.0.md](release-1.0.md),
[practical-testing.md](practical-testing.md), [managed-kokoro.md](managed-kokoro.md),
[first-run-test.md](first-run-test.md)). Opasta ei ole testattu ulkopuolisella käyttäjällä,
eikä jokaista tässä mainittua painiketta ole ajettu oikeassa ikkunassa tämän dokumentin
kirjoittamisen yhteydessä. Sovelluksen sisäiset **Ohjeet** ovat ensisijainen lähde, jos
tämä ja sovellus eroavat.

## 1. Asennus

Sovellus on macOS-työpöytäsovellus (**Koeta Studio.app**, universal-paketti Apple Siliconille ja Intelille, macOS 13 tai uudempi).

1. Lataa julkaisupaketti (`Koeta-Studio-1.0.0-universal.zip`). Tällä hetkellä paketti tulee
   GitHub Actionsin työnkulun artefaktina (`macos-release-app.yml`); virallista
   GitHub Release -julkaisua ei vielä ole.
2. Pura ZIP. Pidä `Koeta Studio.app` ehjänä: älä siirrä sen sisältä tiedostoja.
3. Siirrä sovellus halutessasi Ohjelmat-kansioon ja käynnistä se.
4. Tiedosto `Contents/Resources/BUILD-INFO.txt` kertoo, mistä commitista paketti on rakennettu.

### Gatekeeper: "Avaa silti"

Paketti on ad-hoc-allekirjoitettu, **ei Developer ID -allekirjoitettu eikä notarisoitu**.
Siksi macOS varoittaa ensimmäisellä käynnistyksellä, ettei se voi varmistaa kehittäjää.

1. Yritä avata sovellus. Sulje varoitus.
2. Avaa **Järjestelmäasetukset → Tietosuoja ja turvallisuus** (System Settings →
   Privacy & Security).
3. Vieritä alas kohtaan, jossa mainitaan Koeta Studio, ja valitse **Avaa silti** (Open Anyway).
4. Tunnistaudu ja vahvista **Avaa**.

Tämä koskee vain tätä sovellusta; se ei poista Gatekeeperiä käytöstä. Tee tämä vain paketille,
jonka lähteeseen luotat. Jos macOS sanoo, että sovellus on **vaurioitunut** tai että siinä on
**haittaohjelma**, älä avaa sitä: se on eri tilanne ja vaatii selvityksen.

## 2. Ensimmäinen käynnistys

Tyhjällä asetuksella sovellus näyttää tervetuloikkunan, jossa on kolme valintaa, mm.
**Tee uusi animaatio**. Opastus vie läpi ensimmäisen animaation: hahmon valinta
Hahmot-listasta, liike (esim. Vilkutus) aikajanalle, **Toista liike**, repliikki
(**+ Tapahtuma**, Repliikki, Käytä), tallennus ja vienti. Opastettu polku on suunniteltu
tehtäväksi alle viidessä minuutissa; sitä ei ole mitattu vierailla käyttäjillä
([first-run-test.md](first-run-test.md)).

Ilman ääntä pääset pitkälle: kaikki liike, aikajana ja vienti toimivat ilman puhemallia.

## 3. Kokoro-puhe: lupa ja lataus

Englanninkielinen puhe tehdään paikallisesti Kokoro-82M-mallilla. Mallia, ääniä tai
Python-ympäristöä **ei ole paketissa**, eikä mitään ladata ilman lupaasi.

Vaatimukset: Python 3.10–3.12 asennettuna ja internetyhteys vain asennuksen ajaksi.

1. Avaa puheen asetukset ja kohta Kokoro-asennus.
2. Valitse asennuskansio (sen on oltava uusi; olemassa olevaa kansiota ei koskaan ylikirjoiteta).
3. Rastita lupa: *"Sallin Python-riippuvuuksien, Kokoro-mallin, äänten ja englannin
   kieliresurssien lataamisen tätä asennusta varten."* Ilman rastia painike ei aktivoidu.
4. Paina **Asenna paikallinen Kokoro**. Lataus ja asennus tapahtuvat taustalla; sovellus ei jäädy,
   ja asennuksen voi keskeyttää. Virhetilanteessa vain tämän yrityksen luoma kansio poistetaan.
5. Kun asennus on valmis, aja sovelluksen puhetesti.

Lataukset tulevat Hugging Facesta (malli ja äänet), PyPI:stä (Python-paketit) ja kiinnitetystä
englannin kielipaketista. Tiedostojen eheys tarkistetaan SHA-256-tiivisteillä. Asennuksen jälkeen
päättely ajetaan paikallisesti suorittimella (CPU); puhetta tai käsikirjoitusta ei lähetetä minnekään.
Paketti- ja mallilisenssit on tarkistamatta jakelua varten ([release-checklist.md](release-checklist.md)).

## 4. Käyttö ilman verkkoa

- Sovellus toimii ilman verkkoa: käsikirjoitus, aikajana, esikatselu, tallennus ja vienti
  eivät tarvitse verkkoa.
- Kokoro tarvitsee verkon vain asennukseen. Asennuksen jälkeinen puhe on paikallista.
- Jos Kokoroa ei ole asennettu, sovellus antaa selkeän virheen. Se ei keksi puhetta eikä käytä
  pilvipalvelua. Vaihtoehdot: tuo oma WAV-äänitiedosto, aseta suun ajoitus käsin tai vie
  äänettömänä (**Vie pelkkä liike**).
- Suomenkielinen puhe käyttää Piper-ääntä, jos se on asennettu ja sen käyttöoikeudet on hyväksytty.
- Todellisen äänen ja suun ajoituksen laatua ei ole mitattu validoiduksi oikeaa puhetta vastaan;
  pidä ajoitusta arvioina ([status-audit-2026-12-23.md](status-audit-2026-12-23.md) kohta 3.3).

## 5. Tallennus ja palautus

- **Tallenna** (Cmd+S) kirjoittaa projektin valittuun kansioon. **Tallenna nimellä** sitoo
  projektin uuteen kansioon. Projektitiedosto on versioitu.
- Jos sovellus sammuu tai suljet sen tallentamatta, siitä tehdään **palautuskopio**
  (`recovery.json` sovelluksen tukikansioon), ja seuraava käynnistys tarjoaa sen palautusta.
  Suojaikkunassa on valinta **Tallenna ja jatka**.
- Valinta "Hylkää muutokset" poistaa palautuskopion ja estää sen uudelleenkirjoituksen
  sulkemisen yhteydessä, joten hylättyjä muutoksia ei tarjota uudelleen (koodi:
  `unsaved_guard.rs`; testi `discard_and_close_leaves_no_recovery_copy_but_a_crash_does`).
  Sovelluksen kaatuminen jättää kopion edelleen. Käyttöliittymää ei tässä päivityksessä
  kokeiltu käsin. Myös Dock > Quit ja järjestelmän lopetuspyyntö kysyvät tallentamattomista
  muutoksista; Dockin valikkoa, Cmd+Q:ta, uloskirjautumista ja sammutusta ei ole kokeiltu käsin.
- **Kumoa / Tee uudelleen** toimii muokkauksissa; Esc peruu vahvistusikkunat.

### Kameran lukitus

"Lukitse kamera" (kohdassa Kamera ja kuvakoko) säilyttää valitun kohtauksen kaikkien otosten rajauksen. Kuvakokopainikkeet, automaattiset kamerasäännöt ja uuden animaation luonti käsikirjoituksesta eivät muuta sitä. Jos uudessa käsikirjoituksessa ei ole samaa kohtausta tai kohtaus on liian lyhyt lukituille avaimille, animaatiota ei oteta käyttöön ja saat syyn näkyviin. "Avaa kameran lukitus" palauttaa muokkauksen, ja Kumoa peruu kummankin. Lukittu projekti ei aukea sovelluksen vanhemmalla versiolla.

## 6. Vienti

Valitse **Vie video** -välilehti.

- **Vie pelkkä liike** tekee äänettömän viennin; sopii ensimmäiseksi kokeeksi.
- Vientimuotoja: kuvasarjat (PNG/SVG), MP4, GIF ja WebM. Videokoodaus käyttää FFmpegiä, jota paketti
  ei sisällä ([release-1.0.md](release-1.0.md)); koodaus tapahtuu taustalla edistymisen ja
  keskeytyksen kanssa.
- Käynnistyksessä sovellus etsii FFmpegin kansioista `/opt/homebrew/bin`, `/usr/local/bin` ja
  `/usr/bin` sekä `PATH`-muuttujan kansioista, ja täyttää polun vain jos kyseinen tiedosto on
  olemassa ja suoritettava. Jos FFmpegiä ei löydy, oletusmuoto on PNG-kuvasarja ja Vie video
  -välilehti neuvoo asentamaan FFmpegin (esim. `brew install ffmpeg`) tai valitsemaan sen
  **Valitse FFmpeg…** -painikkeella (näkyy macOS-sovelluksessa). Voit myös kirjoittaa polun käsin.
- Esikatselu ja vienti käyttävät samaa aikaa ja samaa 24 kHz:n äänikelloa.
- Koodausvaiheen aikaraja skaalautuu tuloksen kestoon: vähintään 300 s, lisäksi 30 s jokaista
  tulosvideon sekuntia kohti, enintään 4 tuntia (`crates/motion-export/src/encode_progress.rs`).
  Äärimmäisen pitkät työt voivat silti keskeytyä.

## 7. Jos jokin ei toimi

- Tietoja-ikkuna näyttää version ja tekee offline-virheraportin; mitään ei lähetetä automaattisesti.
- Virheilmoitukset ovat suomeksi ja kertovat, mikä kohta on virheellinen.
- Tunnetut avoimet asiat: [status-audit-2026-12-23.md](status-audit-2026-12-23.md).
