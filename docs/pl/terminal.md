---
title: W terminalu
parent: Polski
nav_order: 6
permalink: /pl/terminal/
lang: pl
---

# W terminalu

`notenwart tui` wyświetla bibliotekę w terminalu – do szybkiej pracy na serwerze bez przeglądarki albo z własnego komputera:

- **Przegląd**: kim jesteś oraz (dla administratorów) możliwości serwera, statystyki biblioteki i kroki konfiguracji
- **Osoby**: wyszukiwanie; administratorzy mogą dodać osobę, zmienić rolę, wygenerować nowy link do ustawienia hasła oraz
  usunąć osobę
- **Zespoły**: członkowie wraz z instrumentami oraz repertuar
- **Utwory**: wyszukiwanie, szczegóły, pliki i głosy – a dla członka **Moja muzyka** z jego głosami

Program ma dokładnie te same uprawnienia co Twoje konto w aplikacji webowej: niedozwolone akcje nie są proponowane. Samych
nut nie wyświetla, a reszta funkcji – wgrywanie, dzielenie na głosy, programy, wypożyczenia – pozostaje w przeglądarce.

## Uruchamianie

```sh
notenwart tui --server https://music.example.org
```

To ten sam plik wykonywalny co serwer; nie potrzebuje niczego poza adresem, więc działa na dowolnym komputerze z macOS lub
Linuksem. Obok serwera można pominąć `--server` – adres jest odczytywany z konfiguracji. W kontenerze (który musi mieć
dostęp do swojego publicznego adresu) albo z obrazu na innej maszynie:

```sh
docker compose exec notenwart notenwart tui
docker run --rm -it ghcr.io/notenwart/notenwart:0.3.0 tui --server https://music.example.org
```

Program pyta o adres e-mail i hasło oraz – jeśli konto ma weryfikację dwuetapową – o kod z aplikacji uwierzytelniającej lub kod
zapasowy. Hasło i kod nie są wyświetlane ani zapisywane, a wyjście wylogowuje sesję. Konto mające **wyłącznie klucz dostępu
(passkey) lub logowanie jednokrotne (SSO)** nie zaloguje się tutaj: użyj aplikacji webowej albo najpierw ustaw hasło na
koncie. Jeśli metodą weryfikacji dwuetapowej jest klucz dostępu, dodaj aplikację uwierzytelniającą.

Hasło jest wysyłane wyłącznie przez HTTPS; `http://` działa dla serwera na tym samym komputerze.

## Klawisze i mysz

Aktywne skróty są wypisane na dole ekranu. Kliknięcie wykonuje akcję skrótu lub zaznacza wiersz, a drugie kliknięcie
otwiera wiersz.

| Klawisz | Działanie |
|---|---|
| `1` … `4`, Tab | przełącza zakładkę i odświeża dane z serwera |
| ↑ ↓, Page Up, Page Down, Home, End | poruszanie się po liście lub stronie |
| Enter, Esc | otwórz, wróć |
| `/` | wyszukiwanie |
| `n`, `r`, `l`, `d` | nowa osoba, zmiana roli, link do ustawienia hasła, usunięcie z biblioteki |
| `m` | oddaje mysz terminalowi (do zaznaczenia i skopiowania linku); ponowne naciśnięcie przejmuje ją z powrotem |
| `q`, Ctrl+C | wyjście |

Nikt nie jest usuwany bez potwierdzenia z podaniem jego nazwiska.

Interfejs mówi po polsku lub niemiecku, jeśli ustawiony jest taki język terminala (`LANG=pl_PL.UTF-8`, `LANG=de_DE.UTF-8`),
a w przeciwnym razie po angielsku. `NO_COLOR=1` wyłącza kolory.
