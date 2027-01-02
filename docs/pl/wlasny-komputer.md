---
title: Na własnym komputerze
parent: Polski
nav_order: 7
permalink: /pl/wlasny-komputer/
lang: pl
---

# Na własnym komputerze

notenwart działa także bez serwera: jako biblioteka na twoim komputerze, tylko dla ciebie. Nie ma konta ani logowania, nie trzeba
Dockera, PostgreSQL ani ustawień. Utwory, głosy, zespoły, programy, nagrania, wypożyczenia i oznaczenia działają jak na serwerze. Nie
ma tego, co wymaga innych osób: dodawania osób, linków dla gości i powiadomień.

## Uruchomienie

Do każdego [wydania](https://github.com/notenwart/notenwart/releases/latest) dołączony jest program w postaci pakietu: dla
komputerów Mac z procesorem Apple (`aarch64-apple-darwin`), dla Windows (`x86_64-pc-windows-msvc`) i dla Linuksa (`x86_64` i
`aarch64`). Rozpakuj go, otwórz terminal w tym folderze i uruchom program:

```sh
./notenwart local
```

Pakiety nie są jeszcze podpisane przez Apple ani Microsoft, dlatego przy pierwszym uruchomieniu Mac i Windows ostrzegają przed
programem albo go blokują. Pochodzenie pakietu można sprawdzić narzędziem `gh` od GitHuba:
`gh attestation verify <pakiet> --repo notenwart/notenwart`. Program można też zbudować samodzielnie za pomocą
[Rusta](https://rustup.rs) i CMake: `cargo install --locked notenwart`.

Program pokazuje **link**. Otwórz go w przeglądarce na tym samym komputerze; działa raz i przez dziesięć minut, a klawisz *Enter*
pokazuje nowy. Następnie nadaj bibliotece nazwę i wybierz język instrumentów. *Ctrl+C* kończy program, a przy następnym uruchomieniu
pojawia się nowy link.

| Opcja | Do czego służy |
|---|---|
| `--dir` | inny folder biblioteki; każdy jest osobną biblioteką |
| `--port` | port inny niż 8049. Głosy zachowane na urządzeniu i ustawienia w przeglądarce należą do portu |
| `--name` | twoje imię i nazwisko w bibliotece |
| `--key-file` | przechowuje klucz w tym pliku zamiast w magazynie kluczy systemu, na przykład w Linuksie, który go nie ma |

## Gdzie są nuty

W jednym folderze na tym komputerze; program podaje go przy uruchomieniu. Wszystko w nim jest zaszyfrowane, a klucz znajduje się w
magazynie kluczy systemu (na Macu w pęku kluczy). Odpowiedź dostaje tylko ten komputer, a na nim tylko przeglądarka otwarta za
pomocą linku.

**Bez klucza nikt nie otworzy folderu.** Sama kopia folderu nie jest więc kopią zapasową: wyeksportuj bibliotekę.

Gdy nowsza wersja notenwart musi zmienić swoje tabele, najpierw zapisuje ich kopię w folderze `copies`, zaszyfrowaną tak jak oryginał;
pozostają trzy najnowsze. Jeśli brakuje na to miejsca, niczego nie zmienia i o tym informuje. Kopie są na wypadek problemów z
aktualizacją i nie zawierają plików PDF ani nagrań.

## Kopia zapasowa i przenoszenie

*Ustawienia* → *Eksportuj bibliotekę* daje wszystko w jednym pliku z końcówką `.notenwart`. W środku jest to archiwum ZIP z plikami PDF i
nagraniami w niezmienionej postaci. **Plik nie jest zaszyfrowany**: trzymaj go tam, gdzie nikt inny nie ma dostępu.

*Ustawienia* → *Importuj bibliotekę* wczytuje taki plik, zarówno do nowej biblioteki na innym komputerze, jak i na serwerze twojego
zespołu lub szkoły. Na serwerze robi to administrator. W tamtejszej bibliotece nie może być jeszcze utworów ani zespołów; jej
instrumenty zostaną zastąpione tymi z pliku. Zanim cokolwiek się zmieni, zobaczysz, ile jest w pliku. Jeśli import się przerwie,
wybierz plik ponownie: to, co już dotarło, nie zostanie wysłane drugi raz.

Potem istnieją **dwie biblioteki, które nic o sobie nie wiedzą**. Pracuj dalej w jednej z nich. W obu miejscach musi działać ta sama
wersja notenwart, inaczej import o tym poinformuje.

Na serwerze należysz do zespołów, w których byłeś lub byłaś wcześniej, a twoje własne wypożyczenia pozostają przypisane do ciebie.
Wypożyczenia dla innych zachowują wpisane nazwisko. Następnie
[dodaj osoby]({{ '/pl/administracja/' | relative_url }}#osoby).
