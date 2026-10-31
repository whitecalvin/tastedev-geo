# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 혼합·다중 저장소에서 편집 대상을 구분하고, 원자적으로 처리할 수 없는 DB 간 변경은 실행 전에 차단합니다.

- 복구 저장의 최초 응답과 재시도 결과를 일치시켰습니다. 기존 키 보호를 위해 복구 저장·조회는 쓰기 백엔드가 하나일 때 지원합니다.

## What's new [en]

- Edits select their target in mixed and multiple stores. Changes spanning independent databases are rejected before execution.

- Recoverable saves return consistent initial and retry results. To protect existing keys, recoverable execution and lookup require one writable backend.

## What's new [ja]

- 混在する複数のストアから編集対象を選択し、単一のトランザクションで処理できないデータベース間の変更は実行前に拒否します。

- 復旧可能な保存の初回応答と再試行結果を一致させました。既存キーを保護するため、復旧保存と結果照会には書き込みバックエンドが1つ必要です。

## What's new [zh]

- 编辑时区分混合及多个存储源中的目标，在执行前拒绝无法原子处理的跨数据库更改。

- 可恢复保存的首次响应与重试结果保持一致。为保护现有键，可恢复执行和结果查询要求只有一个可写后端。

## What's new [zh-hant]

- 編輯時區分混合及多個儲存來源中的目標，在執行前拒絕無法以單一交易處理的跨資料庫變更。

- 可復原儲存的首次回應與重試結果保持一致。為保護現有索引鍵，可復原執行與結果查詢要求只有一個可寫入後端。

## What's new [de]

- Bearbeitungen wählen ihr Ziel aus gemischten und mehreren Datenspeichern. Änderungen über unabhängige Datenbanken werden vor der Ausführung abgewiesen.

- Wiederherstellbare Speichervorgänge liefern bei Erstausführung und Wiederholung konsistente Ergebnisse. Zum Schutz vorhandener Schlüssel benötigen Ausführung und Ergebnisabfrage genau ein schreibbares Backend.

## What's new [fr]

- Les modifications sélectionnent leur cible parmi plusieurs sources mixtes. Les changements entre bases indépendantes sont refusés avant exécution.

- Les sauvegardes récupérables donnent des résultats cohérents au premier appel et aux tentatives suivantes. Pour protéger les clés existantes, leur exécution et leur consultation exigent un seul backend accessible en écriture.

## What's new [es]

- La edición selecciona su destino entre almacenes mixtos o múltiples. Los cambios entre bases de datos independientes se rechazan antes de ejecutarse.

- Los guardados recuperables ofrecen resultados coherentes en el primer intento y los reintentos. Para proteger las claves existentes, su ejecución y consulta requieren un único backend de escritura.

## What's new [it]

- Le modifiche selezionano la destinazione tra archivi misti e multipli. Le operazioni tra database indipendenti vengono rifiutate prima dell’esecuzione.

- I salvataggi recuperabili restituiscono risultati coerenti al primo tentativo e ai successivi. Per proteggere le chiavi esistenti, esecuzione e consultazione richiedono un solo backend scrivibile.

## What's new [pt]

- A edição seleciona o destino entre armazenamentos mistos ou múltiplos. Alterações entre bancos de dados independentes são rejeitadas antes da execução.

- Salvamentos recuperáveis retornam resultados consistentes na primeira execução e nas novas tentativas. Para proteger as chaves existentes, execução e consulta exigem um único backend gravável.

## What's new [nl]

- Bewerkingen kiezen hun doel in gemengde en meerdere gegevensopslagen. Wijzigingen tussen onafhankelijke databases worden vóór uitvoering geweigerd.

- Herstelbare opslagacties geven bij de eerste poging en herhaling consistente resultaten. Om bestaande sleutels te beschermen vereisen uitvoering en opvragen één schrijfbare backend.

## What's new [sv]

- Redigering väljer rätt mål bland blandade och flera datalager. Ändringar mellan oberoende databaser avvisas före körning.

- Återställbara sparningar ger samma resultat vid första försöket och återförsök. För att skydda befintliga nycklar kräver körning och resultatuppslag en enda skrivbar backend.

## What's new [da]

- Redigering vælger sit mål blandt blandede og flere datalagre. Ændringer mellem uafhængige databaser afvises før udførelse.

- Gendannelige gemninger giver ensartede resultater ved første forsøg og gentagelse. For at beskytte eksisterende nøgler kræver udførelse og opslag én skrivbar backend.

## What's new [nb]

- Redigering velger riktig mål blant blandede og flere datalagre. Endringer mellom uavhengige databaser avvises før kjøring.

- Gjenopprettbare lagringer gir samme resultat ved første forsøk og nye forsøk. For å beskytte eksisterende nøkler krever kjøring og resultatoppslag én skrivbar backend.

## What's new [fi]

- Muokkaukset valitsevat kohteen useista ja erilaisista tietovarastoista. Riippumattomien tietokantojen väliset muutokset estetään ennen suoritusta.

- Palautettavat tallennukset antavat yhtenäisen tuloksen ensi- ja uusintayrityksillä. Nykyisten avainten suojaamiseksi suoritus ja tuloksen haku edellyttävät yhtä kirjoitettavaa taustajärjestelmää.

## What's new [pl]

- Edycja wybiera cel spośród mieszanych i wielu magazynów danych. Zmiany między niezależnymi bazami są odrzucane przed wykonaniem.

- Zapisy z możliwością odzyskania zwracają spójne wyniki pierwszego wykonania i ponowień. Aby chronić istniejące klucze, wykonanie i odczyt wyniku wymagają jednego zapisywalnego backendu.

## What's new [cs]

- Úpravy vybírají cíl ve smíšených a více úložištích. Změny mezi nezávislými databázemi se odmítnou před provedením.

- Obnovitelné ukládání vrací shodné výsledky při prvním pokusu i opakování. Kvůli ochraně stávajících klíčů vyžaduje provedení a vyhledání výsledku jeden zapisovatelný backend.

## What's new [hu]

- A szerkesztés kiválasztja a célját a vegyes és több adattár közül. A független adatbázisok közötti módosításokat végrehajtás előtt elutasítja.

- A helyreállítható mentések első és ismételt válaszai egyeznek. A meglévő kulcsok védelméhez a végrehajtás és az eredmény lekérése egyetlen írható háttérrendszert igényel.

## What's new [ro]

- Editarea selectează ținta dintre surse mixte și multiple. Modificările între baze de date independente sunt respinse înainte de executare.

- Salvările recuperabile returnează rezultate consecvente la prima încercare și la repetare. Pentru protejarea cheilor existente, executarea și consultarea rezultatului necesită un singur backend cu drept de scriere.

## What's new [el]

- Η επεξεργασία επιλέγει στόχο ανάμεσα σε μικτές και πολλαπλές πηγές. Αλλαγές μεταξύ ανεξάρτητων βάσεων απορρίπτονται πριν εκτελεστούν.

- Οι ανακτήσιμες αποθηκεύσεις δίνουν συνεπή αποτελέσματα στην πρώτη και στις επόμενες προσπάθειες. Για προστασία των υπαρχόντων κλειδιών, η εκτέλεση και η ανάκτηση αποτελέσματος απαιτούν ένα μόνο εγγράψιμο backend.

## What's new [ru]

- Редактирование выбирает цель среди смешанных и нескольких хранилищ. Изменения между независимыми базами отклоняются до выполнения.

- Восстанавливаемые сохранения возвращают согласованные результаты первого и повторных запросов. Для защиты существующих ключей выполнение и получение результата требуют одного доступного для записи бэкенда.

## What's new [uk]

- Редагування вибирає ціль серед змішаних і кількох сховищ. Зміни між незалежними базами відхиляються до виконання.

- Відновлювані збереження повертають узгоджені результати першого й повторних запитів. Для захисту наявних ключів виконання й отримання результату потребують одного доступного для запису бекенда.

## What's new [tr]

- Düzenlemeler karma ve birden çok depoda hedefini seçer. Bağımsız veritabanları arasındaki değişiklikler yürütülmeden reddedilir.

- Kurtarılabilir kayıtların ilk yanıtı ve yeniden deneme sonucu tutarlıdır. Mevcut anahtarları korumak için yürütme ve sonuç sorgulama tek bir yazılabilir arka uç gerektirir.

## What's new [id]

- Penyuntingan memilih target di penyimpanan campuran dan beberapa penyimpanan. Perubahan antar basis data independen ditolak sebelum dijalankan.

- Penyimpanan yang dapat dipulihkan memberikan hasil awal dan percobaan ulang yang konsisten. Untuk melindungi kunci yang ada, eksekusi dan pencarian hasil memerlukan satu backend yang dapat ditulis.

## What's new [vi]

- Thao tác chỉnh sửa chọn đúng đích trong các kho hỗn hợp và nhiều kho dữ liệu. Thay đổi giữa các cơ sở dữ liệu độc lập bị từ chối trước khi thực thi.

- Lưu có khả năng khôi phục trả về kết quả nhất quán ở lần đầu và khi thử lại. Để bảo vệ khóa hiện có, việc thực thi và tra cứu kết quả yêu cầu một hệ thống lưu trữ có quyền ghi duy nhất.
