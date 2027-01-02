---
title: Administracja
parent: Polski
nav_order: 5
permalink: /pl/administracja/
lang: pl
---

# Administracja

Administratorzy konfigurują bibliotekę, dodają osoby i nadają im role. Instalację serwera opisuje strona
[Running a server]({{ '/operations/' | relative_url }}).

## Pierwsze uruchomienie

Operator serwera przekazuje pierwszemu administratorowi link do ustawienia hasła. Po zalogowaniu zobaczysz ekran
*Skonfiguruj bibliotekę*: jej nazwę oraz język wbudowanego katalogu instrumentów. Zostajesz jej pierwszym administratorem.

## Konfiguracja

Strona *System* (dla administratorów) pokazuje kolejne kroki i które z nich są już gotowe; *Moja muzyka* przypomina
administratorom o tym, co jeszcze zostało do zrobienia.

1. **Logo** (opcjonalnie) – w sekcji *Ustawienia*. Pojawia się u góry każdej strony.
2. **Sprawdź instrumenty** – zobacz [Instrumenty]({{ '/pl/biblioteka/' | relative_url }}#instrumenty); odhacz samodzielnie.
3. **Utwórz zespoły** – chóry, orkiestry, klasy, grupy.
4. **Dodaj osoby** – opis poniżej.
5. **Wgraj nuty** – zobacz [Importowanie folderu]({{ '/pl/biblioteka/' | relative_url }}#importowanie-folderu).
6. **E-mail** – dla powiadomień pocztą; konfiguruje operator po stronie serwera.
7. **Przetestuj powiadomienie** – wysyła próbne powiadomienie do Ciebie.
8. **Regularne kopie zapasowe** – uruchamia operator; odhacz dopiero, gdy działają *oraz* przynajmniej raz przećwiczono
   odtworzenie z kopii.

Poniżej sekcja *Ten serwer* podaje wersję, czy wysyłana jest poczta, maksymalny rozmiar pliku oraz statystyki biblioteki.

![Strona System z krokami konfiguracji]({{ '/assets/screenshots/system-en.png' | relative_url }})

**Biblioteka z pojedynczego komputera:** kto zaczął pracę z notenwart na
[własnym komputerze]({{ '/pl/wlasny-komputer/' | relative_url }}), przekazuje ci wyeksportowany plik; *Ustawienia* → *Importuj
bibliotekę* wczytuje go, dopóki nie ma tu jeszcze utworów ani zespołów.

**Zdjęcia osób:** w sekcji *Ustawienia* decydujesz, czy prowadzący i bibliotekarze widzą zdjęcia wybrane przez użytkowników
na ich kontach. Warto to rozważyć, jeśli w organizacji jest wiele osób niepełnoletnich.

## Osoby

*Osoby* to lista wszystkich użytkowników biblioteki wraz z ich rolami i zespołami.

**Jedna osoba:** podaj imię i nazwisko, adres e-mail, rolę i kliknij *Dodaj*. Jeśli dla tego adresu nie ma jeszcze konta,
zostanie utworzone, a Ty dostaniesz link do ustawienia hasła. Przekaż go wyłącznie tej osobie: kto ma link, ten ma dostęp
do konta. Działa raz i jest ważny przez dobę; ikona linku w wierszu generuje nowy. notenwart nie wysyła go e-mailem.

**Wiele osób naraz:** *Import z tabeli* przyjmuje plik CSV z Excela, LibreOffice lub Numbers z kolumnami Imię i nazwisko
(Name) oraz E-mail, a opcjonalnie Rola, Zespół, Instrument i Głos – po polsku, angielsku lub niemiecku; *Pobierz szablon*
daje gotowy plik. Jeden wiersz na osobę i zespół, maksymalnie 2000 wierszy. Najpierw sprawdzany jest każdy wiersz i nic nie
jest importowane, dopóki wszystkie nie są poprawne. Brakujące zespoły są tworzone automatycznie. Linki pobierasz jako plik –
tylko w tym momencie, więc od razu go zapisz.

**Kilka osób w tabeli:** zaznacz je, aby zbiorczo dodać je do zespołu (z instrumentem) lub z niego usunąć, zmienić im rolę,
wygenerować nowe linki albo usunąć z biblioteki.

**Role** opisano w [przeglądzie]({{ '/pl/' | relative_url }}). Nikt nie może odebrać sobie roli administratora ani usunąć
siebie samego – biblioteka zawsze ma co najmniej jednego administratora.

**Po zakończeniu roku szkolnego:** *Zaznacz członków bez zespołu* zaznacza osoby, które odeszły z zespołów, aby je przejrzeć
i usunąć.

## Konta

Usunięcie osoby z biblioteki zabiera ją ze wszystkich zespołów, ale jej konto pozostaje – należy ono do organizacji.
**Administratorzy organizacji** zarządzają kontami pod adresem `/app/` (pierwszy administrator ma te uprawnienia). Mogą:

- wygenerować nowy link osobie, która zapomniała hasła,
- dezaktywować i usuwać konta,
- obsługiwać wnioski dotyczące danych osobowych.

Administrator biblioteki, który nie jest administratorem organizacji, może zakładać konta nowym osobom oraz generować nowe
linki osobom, które jeszcze nigdy się nie logowały – nic poza tym.

## Dane osobowe

- Każdy może pobrać kopię swoich danych lub poprosić o ich usunięcie na stronie swojego konta w sekcji *Prywatność*. W
  imieniu innej osoby robi to administrator organizacji. Oba linki znajdują się na stronie *System*.
- Wniosek o usunięcie konta zostanie odrzucony, jeśli osoba ma wypożyczone nuty drukowane albo jest jedynym administratorem
  biblioteki. Administrator usuwający dezaktywowane konto **nie** jest przez to blokowany – sprawdź najpierw ten stan.
- notenwart przechowuje imiona i nazwiska, adresy e-mail, role, zespoły, instrumenty, wypożyczenia oraz notatki na głosach.
  Nie ma żadnego śledzenia ani telemetrii.

Osoba prowadząca serwer odpowiada za przechowywane na nim dane oraz za prawa do udostępnianych nut.
