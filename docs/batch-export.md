# Vientijono (K28)

Vie-näkymän **Vientijono: useita jaksoja** vie tallennetut `.kilsat`-projektit
kokonaisina, yksi kerrallaan, omalla säikeellään. Vienti on sama kuin
kohtauskoosteen (`sequence_worker`), eikä toista viejää ole.

- Muoto (MP4, MP4 Full HD, PNG, SVG), FFmpeg-polku ja puheasetukset otetaan
  Vie-näkymästä; tekstitysvalinta, puheen ajoitukset, suun muokkaukset ja
  mallikäytäntö kustakin projektista. Vain tallennettu projekti viedään.
- Tuloskansion `vientijono.json` kirjaa valmiin jakson syötteiden tiivisteen
  (projektitiedosto, sen viittaamat tiedostot, muoto, FFmpeg, puheasetukset,
  sovellusversio) sekä jokaisen tulostiedoston koon ja SHA-256:n.
- Uusi ajo samaan kansioon ohittaa jakson vain, kun kaikki nämä täsmäävät.
  Muuttunut syöte tai vaurioitunut tulos viedään uuteen kansioon
  (`nimi 2`); vanhaa ei korvata eikä poisteta.
- Jakso kirjoitetaan piilotettuun `.kesken-N`-kansioon ja nimetään paikalleen
  valmiina. Keskeytyksen jäänteet poistetaan seuraavassa ajossa. Viennin aikana
  muuttunutta projektia ei kirjata.
- Epäonnistunut jakso ei pysäytä muita. **Peruuta jono** pysäyttää koko jonon.

Rajat: enintään 64 jaksoa; kohtauskoosteen omat rajat (kymmenen minuuttia, ei
näyttövideoita) koskevat jokaista jaksoa. Puheäänien tiedostoista tarkistetaan
koko ja muokkausaika, ei sisältöä. Kehitysversion renderöintimuutos samalla
versionumerolla ei mitätöi valmiita jaksoja. Jonon jaksoluetteloa ei tallenneta
sovelluksen sulkemisen yli; lisää samat projektit ja valitse sama kansio.
