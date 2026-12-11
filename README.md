# Dartscheme

Native Android-app voor het PDC WK darts 2026/27, geschreven in Rust (UI met Slint, geen WebView).

- **Vandaag** – aftellen/voortgang, live partijen, jouw gevolgde partijen, sessies van vandaag, laatste uitslagen
- **Schema** – alle speeldagen en sessies (NL-tijd), verwachte aanvangstijden per partij
- **Nieuws** – WK-nieuws (Google Nieuws, NL + EN)
- **Spelers** – alle 128 darters, zoeken, volgen met de ster, status (door / uitgeschakeld / volgende partij)
- **Meer** – meldingen, toernooi-info, format, prijzengeld, waar kijken
- Tik op een partij: scorebord, legs, statistieken (gemiddelde, 180's, finishes), partij volgen

## Meldingen
Herinnering vooraf (5/15/30/60 min), "begonnen", optioneel elke setstand, en de uitslag – voor gevolgde
darters en partijen, of desgewenst alle uitslagen. Werkt ook als de app dicht is: een exact alarm wekt
`AlarmReceiver`, die de Rust-functie `nativeCheck` aanroept. Rust haalt de stand op, bepaalt welke
meldingen nodig zijn en wanneer de volgende controle moet.

## Opbouw
- `src/` – Rust: `schedule.rs` (vast schema + 1e-ronde-loting), `wiki.rs` (uitslagen), `live.rs` (live standen: BBC-liveblog + live-score-dienst van Dartsnieuws.com), `news.rs`,
  `core.rs` (opslag + meldingslogica), `platform.rs` (JNI), `lib.rs` (UI-koppeling)
- `ui/` – Slint-interface (`app.slint`, `theme.slint`), fonts Barlow Condensed + Instrument Sans
- `android/` – NativeActivity-schil + twee kleine Java-klassen voor meldingen/alarmen (Android-API's)

## Publiceren
`./publiceer.sh` maakt de openbare repo aan, zet de Agenda-sleutel in de secrets en pusht.

## Bouwen
Push naar `main` → GitHub Actions bouwt `Dartscheme.apk` en zet die in Releases. Met de secrets
`AGENDA_KEYSTORE_BASE64`, `AGENDA_KEYSTORE_PASSWORD`, `AGENDA_KEY_ALIAS`, `AGENDA_KEY_PASSWORD`
wordt hij ondertekend (zelfde sleutel als Agenda, dan werken updates over elkaar heen).

Lokaal (Mac):
```sh
rustup target add aarch64-linux-android && cargo install cargo-ndk
export ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/<versie>
cargo ndk -t arm64-v8a -P 28 -o android/app/src/main/jniLibs build --release --lib
# daarna android/ openen in Android Studio en Run
```
Desktopvoorbeeld: `cargo run` (met `WKDARTS_DEMO=1` voor nepstanden).
