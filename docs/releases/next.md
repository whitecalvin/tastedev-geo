# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- PostGIS 기본키 탐색에서 INCLUDE 열을 올바르게 구분하고, 자동 탐색에서 복합키 일부를 피처 ID로 사용하는 문제를 막았습니다.

- 서버 트리와 연결 요약에서 연결을 삭제할 수 있습니다. 최신 설정을 확인하고 삭제하며 서버 데이터와 기존 초안은 보존합니다.

- 기본·구버전·XML 요청의 OWS 오류 형식을 개선하고, 본문과 URL이 충돌할 때 잘못된 쓰기 실행을 차단했습니다.

- 혼합·다중 저장소에서 편집 대상을 구분하고, 원자적으로 처리할 수 없는 DB 간 변경은 실행 전에 차단합니다.

- 복구 저장의 최초 응답과 재시도 결과를 일치시켰습니다. 기존 키 보호를 위해 복구 저장·조회는 쓰기 백엔드가 하나일 때 지원합니다.

## What's new [en]

- PostGIS primary key discovery now ignores INCLUDE columns and prevents automatic discovery from using part of a composite key as a feature ID.

- Delete connections from the server tree or connection summary after reviewing current settings. Server data and existing drafts are preserved.

- Improved default, legacy and XML OWS errors and blocked unintended writes when request bodies conflict with URLs.

- Edits select their target in mixed and multiple stores. Changes spanning independent databases are rejected before execution.

- Recoverable saves return consistent initial and retry results. To protect existing keys, recoverable execution and lookup require one writable backend.

## What's new [ja]

- PostGISの主キー検出でINCLUDE列を正しく除外し、自動検出で複合キーの一部がフィーチャIDに使われる問題を防ぎました。

- サーバーツリーや接続概要から最新設定を確認して接続を削除できます。サーバーデータと既存の下書きは保持されます。

- 既定・旧バージョン・XMLのOWSエラーを改善し、本文とURLの競合による意図しない書き込みを防止しました。

- 混在する複数のストアから編集対象を選択し、単一のトランザクションで処理できないデータベース間の変更は実行前に拒否します。

- 復旧可能な保存の初回応答と再試行結果を一致させました。既存キーを保護するため、復旧保存と結果照会には書き込みバックエンドが1つ必要です。

## What's new [zh]

- PostGIS 主键识别现已正确排除 INCLUDE 列，并防止自动发现将复合键的一部分用作要素 ID。

- 可从服务器树或连接摘要确认最新设置后删除连接，保留服务器数据和现有草稿。

- 改善默认版本、旧版本和XML的OWS错误，防止正文与URL冲突时意外写入。

- 编辑时区分混合及多个存储源中的目标，在执行前拒绝无法原子处理的跨数据库更改。

- 可恢复保存的首次响应与重试结果保持一致。为保护现有键，可恢复执行和结果查询要求只有一个可写后端。

## What's new [zh-hant]

- PostGIS 主鍵識別現已正確排除 INCLUDE 欄位，並防止自動探索將複合鍵的一部分用作圖徵 ID。

- 可從伺服器樹或連線摘要確認最新設定後刪除連線，保留伺服器資料與既有草稿。

- 改善預設版本、舊版本及XML的OWS錯誤，防止本文與URL衝突時意外寫入。

- 編輯時區分混合及多個儲存來源中的目標，在執行前拒絕無法以單一交易處理的跨資料庫變更。

- 可復原儲存的首次回應與重試結果保持一致。為保護現有索引鍵，可復原執行與結果查詢要求只有一個可寫入後端。

## What's new [de]

- Die PostGIS-Primärschlüsselerkennung schließt INCLUDE-Spalten korrekt aus und verhindert, dass die automatische Erkennung einen Teil eines zusammengesetzten Schlüssels als Feature-ID verwendet.

- Verbindungen lassen sich nach Prüfung der aktuellen Einstellungen im Serverbaum oder in der Übersicht löschen. Serverdaten und Entwürfe bleiben erhalten.

- Verbesserte OWS-Fehler für Standard-, ältere und XML-Anfragen; keine unbeabsichtigten Schreibvorgänge bei Konflikten zwischen Inhalt und URL.

- Bearbeitungen wählen ihr Ziel aus gemischten und mehreren Datenspeichern. Änderungen über unabhängige Datenbanken werden vor der Ausführung abgewiesen.

- Wiederherstellbare Speichervorgänge liefern bei Erstausführung und Wiederholung konsistente Ergebnisse. Zum Schutz vorhandener Schlüssel benötigen Ausführung und Ergebnisabfrage genau ein schreibbares Backend.

## What's new [fr]

- La détection des clés primaires PostGIS exclut correctement les colonnes INCLUDE et empêche la détection automatique d’utiliser une partie d’une clé composée comme identifiant d’entité.

- Supprimez les connexions depuis l’arborescence ou le résumé après vérification des paramètres actuels. Les données du serveur et les brouillons sont conservés.

- Erreurs OWS améliorées pour les requêtes par défaut, anciennes et XML ; écritures involontaires bloquées en cas de conflit entre corps et URL.

- Les modifications sélectionnent leur cible parmi plusieurs sources mixtes. Les changements entre bases indépendantes sont refusés avant exécution.

- Les sauvegardes récupérables donnent des résultats cohérents au premier appel et aux tentatives suivantes. Pour protéger les clés existantes, leur exécution et leur consultation exigent un seul backend accessible en écriture.

## What's new [es]

- La detección de claves primarias de PostGIS excluye correctamente las columnas INCLUDE y evita usar parte de una clave compuesta como ID de entidad en la detección automática.

- Elimine conexiones desde el árbol de servidores o el resumen tras revisar la configuración actual. Se conservan los datos del servidor y los borradores.

- Mejorados los errores OWS predeterminados, antiguos y XML; bloqueadas escrituras involuntarias al contradecirse el cuerpo y la URL.

- La edición selecciona su destino entre almacenes mixtos o múltiples. Los cambios entre bases de datos independientes se rechazan antes de ejecutarse.

- Los guardados recuperables ofrecen resultados coherentes en el primer intento y los reintentos. Para proteger las claves existentes, su ejecución y consulta requieren un único backend de escritura.

## What's new [it]

- Il rilevamento delle chiavi primarie PostGIS esclude correttamente le colonne INCLUDE e impedisce al rilevamento automatico di usare parte di una chiave composta come ID della geometria.

- Elimina connessioni dall’albero dei server o dal riepilogo dopo aver verificato le impostazioni attuali. Dati del server e bozze vengono conservati.

- Migliorati gli errori OWS predefiniti, precedenti e XML; bloccate scritture involontarie nei conflitti tra corpo e URL.

- Le modifiche selezionano la destinazione tra archivi misti e multipli. Le operazioni tra database indipendenti vengono rifiutate prima dell’esecuzione.

- I salvataggi recuperabili restituiscono risultati coerenti al primo tentativo e ai successivi. Per proteggere le chiavi esistenti, esecuzione e consultazione richiedono un solo backend scrivibile.

## What's new [pt]

- A descoberta de chaves primárias do PostGIS agora exclui corretamente as colunas INCLUDE e impede o uso de parte de uma chave composta como ID de feição na descoberta automática.

- Exclua conexões pela árvore de servidores ou pelo resumo após conferir as configurações atuais. Dados do servidor e rascunhos são preservados.

- Melhorados os erros OWS padrão, antigos e XML; bloqueadas gravações involuntárias em conflitos entre corpo e URL.

- A edição seleciona o destino entre armazenamentos mistos ou múltiplos. Alterações entre bancos de dados independentes são rejeitadas antes da execução.

- Salvamentos recuperáveis retornam resultados consistentes na primeira execução e nas novas tentativas. Para proteger as chaves existentes, execução e consulta exigem um único backend gravável.

## What's new [nl]

- PostGIS sluit INCLUDE-kolommen nu correct uit bij het herkennen van primaire sleutels en voorkomt dat automatische detectie een deel van een samengestelde sleutel als object-ID gebruikt.

- Verwijder verbindingen via de serverboom of het overzicht na controle van de actuele instellingen. Servergegevens en concepten blijven behouden.

- Verbeterde standaard-, oudere en XML-OWS-fouten; onbedoelde schrijfbewerkingen bij conflicten tussen inhoud en URL geblokkeerd.

- Bewerkingen kiezen hun doel in gemengde en meerdere gegevensopslagen. Wijzigingen tussen onafhankelijke databases worden vóór uitvoering geweigerd.

- Herstelbare opslagacties geven bij de eerste poging en herhaling consistente resultaten. Om bestaande sleutels te beschermen vereisen uitvoering en opvragen één schrijfbare backend.

## What's new [sv]

- Identifiering av primärnycklar i PostGIS utesluter nu INCLUDE-kolumner korrekt och hindrar automatisk identifiering från att använda en del av en sammansatt nyckel som objekt-ID.

- Ta bort anslutningar i serverträdet eller översikten efter kontroll av aktuella inställningar. Serverdata och utkast bevaras.

- Förbättrade standard-, äldre och XML-OWS-fel; oavsiktliga skrivningar vid konflikt mellan innehåll och URL blockeras.

- Redigering väljer rätt mål bland blandade och flera datalager. Ändringar mellan oberoende databaser avvisas före körning.

- Återställbara sparningar ger samma resultat vid första försöket och återförsök. För att skydda befintliga nycklar kräver körning och resultatuppslag en enda skrivbar backend.

## What's new [da]

- PostGIS udelader nu INCLUDE-kolonner korrekt ved registrering af primærnøgler og forhindrer automatisk registrering i at bruge en del af en sammensat nøgle som objekt-ID.

- Slet forbindelser fra servertræet eller oversigten efter kontrol af aktuelle indstillinger. Serverdata og kladder bevares.

- Forbedrede standard-, ældre og XML-OWS-fejl; utilsigtede skrivninger ved konflikt mellem indhold og URL blokeres.

- Redigering vælger sit mål blandt blandede og flere datalagre. Ændringer mellem uafhængige databaser afvises før udførelse.

- Gendannelige gemninger giver ensartede resultater ved første forsøg og gentagelse. For at beskytte eksisterende nøgler kræver udførelse og opslag én skrivbar backend.

## What's new [nb]

- PostGIS utelater nå INCLUDE-kolonner korrekt ved gjenkjenning av primærnøkler og hindrer automatisk gjenkjenning i å bruke en del av en sammensatt nøkkel som objekt-ID.

- Slett forbindelser fra servertreet eller oversikten etter kontroll av gjeldende innstillinger. Serverdata og utkast bevares.

- Forbedrede standard-, eldre og XML-OWS-feil; utilsiktet skriving ved konflikt mellom innhold og URL blokkeres.

- Redigering velger riktig mål blant blandede og flere datalagre. Endringer mellom uavhengige databaser avvises før kjøring.

- Gjenopprettbare lagringer gir samme resultat ved første forsøk og nye forsøk. For å beskytte eksisterende nøkler krever kjøring og resultatoppslag én skrivbar backend.

## What's new [fi]

- PostGIS jättää INCLUDE-sarakkeet oikein pois pääavaimen tunnistuksesta ja estää automaattista tunnistusta käyttämästä yhdistelmäavaimen osaa kohteen tunnisteena.

- Poista yhteyksiä palvelinpuusta tai yhteenvedosta nykyisten asetusten tarkistuksen jälkeen. Palvelintiedot ja luonnokset säilyvät.

- Parannetut oletus-, vanhojen ja XML-pyyntöjen OWS-virheet; sisällön ja URL:n ristiriidat eivät aiheuta tahattomia kirjoituksia.

- Muokkaukset valitsevat kohteen useista ja erilaisista tietovarastoista. Riippumattomien tietokantojen väliset muutokset estetään ennen suoritusta.

- Palautettavat tallennukset antavat yhtenäisen tuloksen ensi- ja uusintayrityksillä. Nykyisten avainten suojaamiseksi suoritus ja tuloksen haku edellyttävät yhtä kirjoitettavaa taustajärjestelmää.

## What's new [pl]

- Wykrywanie kluczy głównych PostGIS prawidłowo pomija kolumny INCLUDE i zapobiega używaniu części klucza złożonego jako identyfikatora obiektu podczas automatycznego wykrywania.

- Usuwaj połączenia z drzewa serwerów lub podsumowania po sprawdzeniu aktualnych ustawień. Dane serwera i szkice pozostają zachowane.

- Poprawiono domyślne, starsze i XML błędy OWS; zablokowano niezamierzone zapisy przy sprzeczności treści i URL.

- Edycja wybiera cel spośród mieszanych i wielu magazynów danych. Zmiany między niezależnymi bazami są odrzucane przed wykonaniem.

- Zapisy z możliwością odzyskania zwracają spójne wyniki pierwszego wykonania i ponowień. Aby chronić istniejące klucze, wykonanie i odczyt wyniku wymagają jednego zapisywalnego backendu.

## What's new [cs]

- Vyhledávání primárních klíčů PostGIS nyní správně vylučuje sloupce INCLUDE a brání automatickému použití části složeného klíče jako ID prvku.

- Odstraňujte připojení ze stromu serverů nebo přehledu po kontrole aktuálních nastavení. Data serveru a koncepty zůstanou zachovány.

- Vylepšeny výchozí, starší a XML chyby OWS; rozpor těla a URL nespustí nechtěný zápis.

- Úpravy vybírají cíl ve smíšených a více úložištích. Změny mezi nezávislými databázemi se odmítnou před provedením.

- Obnovitelné ukládání vrací shodné výsledky při prvním pokusu i opakování. Kvůli ochraně stávajících klíčů vyžaduje provedení a vyhledání výsledku jeden zapisovatelný backend.

## What's new [hu]

- A PostGIS elsődlegeskulcs-felismerése helyesen kizárja az INCLUDE oszlopokat, és megakadályozza, hogy az automatikus felismerés egy összetett kulcs részét használja elemAzonosítóként.

- A kapcsolatok a kiszolgálófából vagy az összegzésből törölhetők az aktuális beállítások ellenőrzése után. Az adatok és piszkozatok megmaradnak.

- Javultak az alapértelmezett, régi és XML OWS-hibák; a törzs és az URL ütközése nem indít nem kívánt írást.

- A szerkesztés kiválasztja a célját a vegyes és több adattár közül. A független adatbázisok közötti módosításokat végrehajtás előtt elutasítja.

- A helyreállítható mentések első és ismételt válaszai egyeznek. A meglévő kulcsok védelméhez a végrehajtás és az eredmény lekérése egyetlen írható háttérrendszert igényel.

## What's new [ro]

- Detectarea cheilor primare PostGIS exclude corect coloanele INCLUDE și împiedică folosirea automată a unei părți dintr-o cheie compusă ca ID de obiect.

- Ștergeți conexiunile din arborele serverelor sau din rezumat după verificarea setărilor actuale. Datele serverului și ciornele sunt păstrate.

- Erori OWS implicite, vechi și XML îmbunătățite; scrieri neintenționate blocate la conflicte între corp și URL.

- Editarea selectează ținta dintre surse mixte și multiple. Modificările între baze de date independente sunt respinse înainte de executare.

- Salvările recuperabile returnează rezultate consecvente la prima încercare și la repetare. Pentru protejarea cheilor existente, executarea și consultarea rezultatului necesită un singur backend cu drept de scriere.

## What's new [el]

- Ο εντοπισμός πρωτεύοντος κλειδιού PostGIS εξαιρεί σωστά τις στήλες INCLUDE και εμποδίζει την αυτόματη χρήση μέρους σύνθετου κλειδιού ως αναγνωριστικού στοιχείου.

- Διαγράψτε συνδέσεις από το δέντρο διακομιστών ή τη σύνοψη αφού ελέγξετε τις τρέχουσες ρυθμίσεις. Τα δεδομένα και τα πρόχειρα διατηρούνται.

- Βελτιώθηκαν τα προεπιλεγμένα, παλαιότερα και XML σφάλματα OWS· αποκλείστηκαν ακούσιες εγγραφές σε σύγκρουση σώματος και URL.

- Η επεξεργασία επιλέγει στόχο ανάμεσα σε μικτές και πολλαπλές πηγές. Αλλαγές μεταξύ ανεξάρτητων βάσεων απορρίπτονται πριν εκτελεστούν.

- Οι ανακτήσιμες αποθηκεύσεις δίνουν συνεπή αποτελέσματα στην πρώτη και στις επόμενες προσπάθειες. Για προστασία των υπαρχόντων κλειδιών, η εκτέλεση και η ανάκτηση αποτελέσματος απαιτούν ένα μόνο εγγράψιμο backend.

## What's new [ru]

- Определение первичных ключей PostGIS корректно исключает столбцы INCLUDE и не позволяет автоматически использовать часть составного ключа как идентификатор объекта.

- Удаляйте подключения из дерева серверов или сводки после проверки текущих настроек. Данные сервера и черновики сохраняются.

- Улучшены ошибки OWS по умолчанию, старых версий и XML; конфликт тела с URL не вызывает непреднамеренную запись.

- Редактирование выбирает цель среди смешанных и нескольких хранилищ. Изменения между независимыми базами отклоняются до выполнения.

- Восстанавливаемые сохранения возвращают согласованные результаты первого и повторных запросов. Для защиты существующих ключей выполнение и получение результата требуют одного доступного для записи бэкенда.

## What's new [uk]

- Визначення первинних ключів PostGIS коректно виключає стовпці INCLUDE та запобігає автоматичному використанню частини складеного ключа як ідентифікатора об’єкта.

- Видаляйте підключення з дерева серверів або зведення після перевірки поточних налаштувань. Дані сервера та чернетки зберігаються.

- Поліпшено типові, старі та XML помилки OWS; конфлікт тіла з URL не спричиняє ненавмисний запис.

- Редагування вибирає ціль серед змішаних і кількох сховищ. Зміни між незалежними базами відхиляються до виконання.

- Відновлювані збереження повертають узгоджені результати першого й повторних запитів. Для захисту наявних ключів виконання й отримання результату потребують одного доступного для запису бекенда.

## What's new [tr]

- PostGIS birincil anahtar keşfi artık INCLUDE sütunlarını doğru biçimde dışlar ve otomatik keşifte bileşik anahtarın bir bölümünün unsur kimliği olarak kullanılmasını önler.

- Güncel ayarları kontrol ettikten sonra sunucu ağacından veya bağlantı özetinden bağlantıları silin. Sunucu verileri ve taslaklar korunur.

- Varsayılan, eski ve XML OWS hataları iyileştirildi; gövde ile URL çeliştiğinde istenmeyen yazmalar engellendi.

- Düzenlemeler karma ve birden çok depoda hedefini seçer. Bağımsız veritabanları arasındaki değişiklikler yürütülmeden reddedilir.

- Kurtarılabilir kayıtların ilk yanıtı ve yeniden deneme sonucu tutarlıdır. Mevcut anahtarları korumak için yürütme ve sonuç sorgulama tek bir yazılabilir arka uç gerektirir.

## What's new [id]

- Penemuan kunci utama PostGIS kini mengecualikan kolom INCLUDE dengan benar dan mencegah penemuan otomatis memakai sebagian kunci gabungan sebagai ID fitur.

- Hapus koneksi dari pohon server atau ringkasan setelah memeriksa pengaturan terbaru. Data server dan draf tetap tersimpan.

- Kesalahan OWS bawaan, lama, dan XML diperbaiki; penulisan tidak disengaja diblokir saat isi bertentangan dengan URL.

- Penyuntingan memilih target di penyimpanan campuran dan beberapa penyimpanan. Perubahan antar basis data independen ditolak sebelum dijalankan.

- Penyimpanan yang dapat dipulihkan memberikan hasil awal dan percobaan ulang yang konsisten. Untuk melindungi kunci yang ada, eksekusi dan pencarian hasil memerlukan satu backend yang dapat ditulis.

## What's new [vi]

- Việc nhận diện khóa chính PostGIS hiện loại trừ đúng các cột INCLUDE và ngăn tự động dùng một phần khóa tổng hợp làm ID đối tượng.

- Xóa kết nối từ cây máy chủ hoặc phần tóm tắt sau khi kiểm tra thiết lập hiện tại. Dữ liệu máy chủ và bản nháp được giữ lại.

- Cải thiện lỗi OWS mặc định, phiên bản cũ và XML; chặn ghi ngoài ý muốn khi nội dung mâu thuẫn với URL.

- Thao tác chỉnh sửa chọn đúng đích trong các kho hỗn hợp và nhiều kho dữ liệu. Thay đổi giữa các cơ sở dữ liệu độc lập bị từ chối trước khi thực thi.

- Lưu có khả năng khôi phục trả về kết quả nhất quán ở lần đầu và khi thử lại. Để bảo vệ khóa hiện có, việc thực thi và tra cứu kết quả yêu cầu một hệ thống lưu trữ có quyền ghi duy nhất.
