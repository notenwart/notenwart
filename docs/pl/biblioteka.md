---
title: Prowadzenie biblioteki
parent: Polski
nav_order: 4
permalink: /pl/biblioteka/
lang: pl
---

# Prowadzenie biblioteki

Bibliotekarze i administratorzy opiekują się utworami, plikami PDF i głosami, listą instrumentów oraz archiwum papierowym.
Tworzą, zmieniają i usuwają wszystkie zespoły oraz wyznaczają ich prowadzących.

## Utwory

*Biblioteka* wyświetla wszystkie utwory jako tabelę: możesz sortować po dowolnej kolumnie, wybierać widoczne kolumny oraz
filtrować po tytule, kompozytorze lub tagu. Urządzenie zapamiętuje ten układ. Zaznacz kilka utworów, aby użyć akcji
*Przekaż zespołowi …* albo je usunąć.

![Biblioteka jako tabela utworów]({{ '/assets/screenshots/library-en.png' | relative_url }})

Nowy utwór dodajesz wpisując tytuł i klikając *Dodaj utwór*. Na jego stronie przycisk *Edytuj szczegóły* pozwala uzupełnić
kompozytora, aranżera, autora tekstu, obsadę, poziom trudności, czas trwania, tagi, miejsce w archiwum, numer w organizacji
praw autorskich, źródło lub licencję oraz uwagi. Nazwiska i tagi już obecne w bibliotece podpowiadają się podczas pisania.

## Pliki PDF i głosy

Utwór składa się z **plików** – wgranych plików PDF – oraz **głosów**, z których każdy obejmuje wybrane strony pliku.

1. **Wgrywanie:** przeciągnij pliki PDF na stronę utworu albo wybierz je z dysku (można kilka naraz). Ten sam plik nie może
   zostać wgrany do utworu dwa razy. Maksymalny rozmiar pliku to 200 MB, chyba że serwer ma ustawiony inny limit.
2. **Dane z PDF-a:** pierwszy plik utworu jest analizowany pod kątem tytułu, kompozytora, aranżera i wydawcy; *Odczytaj
   szczegóły* uruchamia tę analizę ponownie. Znalezione informacje możesz przejąć lub odrzucić – nic nie jest nadpisywane bez
   Twojego zaznaczenia.
3. **Głosy:** plik zawierający wiele głosów dzieli się na części:
   - *Rozpoznaj głosy* odczytuje górę każdej strony i proponuje głosy, np. „2. Trompete in B”, „Direktion”. Strona bez
     nagłówka trafia do poprzedniego głosu. Sprawdź propozycje, popraw błędy przez *Dostosuj* i utwórz zaznaczone głosy
     jednym kliknięciem.
   - Lub ręcznie: kliknij strony (z klawiszem Shift dla zakresu), wybierz instrument, numer oraz etykietę i kliknij
     *Utwórz głos*.

   Głos bez przypisanego instrumentu, np. partytura, widzą tylko prowadzący.

![Plik z wieloma głosami oraz rozpoznane propozycje podziału]({{ '/assets/screenshots/split-en.png' | relative_url }})

Skany również są rozpoznawane. Zajmuje to serwerowi kilka sekund na stronę i odbywa się w tle – *Rozpoznaj głosy* informuje,
gdy plik jest jeszcze przetwarzany. Rozpoznawanie zawsze tylko proponuje. Jeśli serwer korzysta dodatkowo z AI, strona
importu informuje o tym wprost.

## Importowanie folderu

Aby przenieść cały zbiór – na przykład folder z Dysku Google (prawy przycisk → *Pobierz* daje plik ZIP) – otwórz *Importuj
folder* w bibliotece i upuść tam plik ZIP, pliki PDF lub cały folder.

- Każdy folder z plikami PDF staje się **utworem** o tej nazwie, a foldery nadrzędne stają się **tagami**.
- PDF, którego nazwa wskazuje instrument (np. „Trąbka 2.pdf”), staje się gotowym głosem; plik wyglądający na partyturę
  staje się głosem bez instrumentu; pozostałe są tylko wgrywane do późniejszego podziału na stronie utworu.
- *Rozpoznaj na podstawie zawartości* dodatkowo odczytuje pierwszą stronę każdego PDF-a: tytuł, kompozytora, aranżera,
  wydawcę i głos. Jeśli nazwa pliku określa głos, ma ona pierwszeństwo.
- **Utwory już istniejące** (o tym samym tytule) są pomijane do czasu Twojej decyzji: *Dodaj pliki do istniejącego utworu*
  albo *Utwórz osobny utwór*.
- Przed wysłaniem czegokolwiek widzisz cały podgląd: możesz zmienić tytuły, tagi i głosy lub pominąć wybrane pozycje. Pliki
  zbyt duże albo niebędące PDF-ami trafiają na listę pominiętych.

Nie zamykaj strony, dopóki import się nie zakończy. Po zakończeniu zobaczysz listę utworów, które już istniały, oraz tych
oznaczonych jako *Jeszcze do podzielenia*.

## Instrumenty

*Instrumenty* to własna lista Twojej organizacji, podzielona na rodziny. Możesz zmieniać ich nazwy, dodawać brakujące wraz
z transpozycją i innymi nazwami („Alto Sax, A-Sax” – pomagają w rozpoznawaniu nazw plików) oraz układać kolejność rodzin. Na
starcie lista jest kopią wbudowanego katalogu notenwart. Używanego instrumentu nie da się usunąć, ale dwa zduplikowane
instrumenty można **scalić** w jeden: jego głosy i członkowie przechodzą na docelowy, a jego nazwy stają się dodatkowymi
nazwami. Tej operacji nie da się cofnąć.

## Archiwum papierowe i wypożyczenia

Miejsce przechowywania utworu (np. „szafa 3, półka B”) wpisujesz w jego szczegółach. Aby wypożyczyć nuty drukowane, przejdź
do sekcji *Archiwum papierowe* na stronie utworu: wskaż co – komplet albo konkretny głos – ile egzemplarzy, komu (osobie z
biblioteki lub pod dowolnym nazwiskiem) i do kiedy, a następnie kliknij *Wypożycz*.

Sekcja *Wypożyczenia* w bibliotece pokazuje wszystko, co jest wydane, z zaznaczeniem pozycji po terminie. *Oznacz jako
zwrócone* zamyka jedno lub kilka wypożyczeń naraz. Utworu z wypożyczonymi nutami nie można usunąć przed ich zwrotem. Osoba,
która wypożyczyła nuty, widzi je na stronie *Moja muzyka* i dostaje przypomnienia.

## Usuwanie

Usunięte elementy znikają z biblioteki od razu, a po 30 dniach są kasowane na stałe. Do tego czasu administrator lub
bibliotekarz może jeszcze odzyskać pliki, ale wyłącznie przez [API aktujo]({{ '/operations/' | relative_url }}#files), nie
w przeglądarce.
