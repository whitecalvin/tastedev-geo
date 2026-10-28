# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 브라우저를 다시 열어도 본인의 서버 발행 기록에서 입력과 작업 키를 복원할 수 있습니다. 이전 연결 대상의 기록은 조회 전용으로 구분하고, 응답 유실 후에는 같은 키로 결과를 확인해 발행을 이어갑니다.
- 발행 저장 결과를 확인할 수 없을 때 미처리로 오인해 다시 실행하지 않도록 보호합니다. Admin에 복구 상태와 후속 조치를 표시하고, 원래 작업 키로 결과를 확인한 뒤 재개할 수 있습니다.

## What's new [en]

- After reopening the browser, restore inputs and original operation keys from your server publication records. Records for previous connection targets are read-only, and lost responses can be reconciled using the same key.
- Unreadable publication save results no longer count as unprocessed operations. Admin shows recovery status and next actions, allowing safe resumption after checking the original operation key.

## What's new [ja]

- ブラウザーを開き直しても、自分のサーバー公開記録から入力と元の操作キーを復元できます。以前の接続先の記録は読み取り専用で区別し、応答喪失後も同じキーで結果を確認して再開できます。
- 公開の保存結果を確認できない場合に未処理と誤認して再実行しないよう保護します。Adminに復旧状態と次の操作を表示し、元の操作キーで結果を確認してから再開できます。

## What's new [zh]

- 重新打开浏览器后，可从本人的服务器发布记录恢复输入和原始操作键。以前连接目标的记录以只读方式区分；响应丢失后可用同一键核对结果并继续。
- 无法确认发布保存结果时，不再误判为未处理并重复执行。Admin 显示恢复状态和后续操作，核对原始操作键的结果后可继续。

## What's new [zh-hant]

- 重新開啟瀏覽器後，可從本人的伺服器發佈記錄復原輸入與原始操作鍵。先前連線目標的記錄以唯讀方式區分；回應遺失後可用相同鍵確認結果並繼續。
- 無法確認發佈儲存結果時，不再誤判為未處理而重複執行。Admin 顯示復原狀態與後續操作，確認原始操作鍵的結果後可繼續。

## What's new [de]

- Nach erneutem Öffnen des Browsers lassen sich Eingaben und ursprüngliche Vorgangsschlüssel aus eigenen Veröffentlichungsprotokollen wiederherstellen. Frühere Verbindungsziele sind schreibgeschützt; verlorene Antworten werden mit demselben Schlüssel abgeglichen.
- Nicht lesbare Speicherergebnisse gelten nicht mehr als unverarbeitete Veröffentlichungen. Admin zeigt den Wiederherstellungsstatus und weitere Schritte zur Fortsetzung mit dem ursprünglichen Vorgangsschlüssel.

## What's new [es]

- Al reabrir el navegador, puede recuperar las entradas y claves originales desde sus registros de publicación del servidor. Los destinos anteriores son de solo lectura y las respuestas perdidas se comprueban con la misma clave.
- Un resultado de guardado ilegible ya no se considera una publicación sin procesar. Admin muestra el estado de recuperación y los pasos para continuar con la clave original.

## What's new [fr]

- Après réouverture du navigateur, retrouvez les saisies et les clés d’origine dans vos publications enregistrées sur le serveur. Les anciennes cibles sont en lecture seule et les réponses perdues sont vérifiées avec la même clé.
- Un résultat de sauvegarde illisible n’est plus considéré comme une publication non traitée. Admin affiche l’état de récupération et les étapes pour reprendre avec la clé d’origine.

## What's new [it]

- Riaprendo il browser, è possibile recuperare dati e chiavi originali dai propri registri di pubblicazione sul server. Le vecchie destinazioni sono di sola lettura e le risposte perse vengono verificate con la stessa chiave.
- Un risultato di salvataggio illeggibile non viene più considerato una pubblicazione non eseguita. Admin mostra lo stato di recupero e i passaggi per riprendere con la chiave originale.

## What's new [pt]

- Ao reabrir o navegador, restaure os dados e as chaves originais dos seus registros de publicação no servidor. Destinos anteriores ficam somente para leitura e respostas perdidas são verificadas com a mesma chave.
- Um resultado de salvamento ilegível não é mais considerado uma publicação não processada. O Admin mostra o estado de recuperação e os passos para retomar com a chave original.

## What's new [ru]

- После повторного открытия браузера можно восстановить данные и исходные ключи из своих записей публикации на сервере. Записи прежних подключений доступны только для чтения, а потерянные ответы проверяются с тем же ключом.
- Недоступный результат сохранения больше не считается невыполненной публикацией. Admin показывает состояние восстановления и дальнейшие действия для продолжения с исходным ключом.

## What's new [nl]

- Herstel na het heropenen van de browser invoer en oorspronkelijke sleutels uit uw publicatierecords op de server. Eerdere verbindingsdoelen zijn alleen-lezen en verloren antwoorden worden met dezelfde sleutel gecontroleerd.
- Een onleesbaar opslagresultaat telt niet meer als een onverwerkte publicatie. Admin toont de herstelstatus en stappen om met de oorspronkelijke sleutel verder te gaan.

## What's new [pl]

- Po ponownym otwarciu przeglądarki można odtworzyć dane i pierwotne klucze z własnych zapisów publikacji na serwerze. Poprzednie cele są tylko do odczytu, a utracone odpowiedzi sprawdzane są z tym samym kluczem.
- Nieczytelny wynik zapisu nie jest już uznawany za niewykonaną publikację. Admin pokazuje stan odzyskiwania i kroki wznowienia z pierwotnym kluczem.

## What's new [uk]

- Після повторного відкриття браузера можна відновити дані та початкові ключі зі своїх записів публікацій на сервері. Попередні цілі доступні лише для читання, а втрачені відповіді перевіряються з тим самим ключем.
- Недоступний результат збереження більше не вважається невиконаною публікацією. Admin показує стан відновлення та подальші дії для продовження з початковим ключем.

## What's new [tr]

- Tarayıcı yeniden açıldığında girdiler ve özgün işlem anahtarları sunucudaki kendi yayımlama kayıtlarınızdan geri yüklenir. Önceki hedefler salt okunurdur; kayıp yanıtlar aynı anahtarla denetlenir.
- Okunamayan kayıt sonucu artık işlenmemiş yayın sayılmaz. Admin, özgün anahtarla devam etmek için kurtarma durumunu ve sonraki adımları gösterir.

## What's new [cs]

- Po opětovném otevření prohlížeče obnovíte vstupy a původní klíče ze svých záznamů publikací na serveru. Předchozí cíle jsou jen pro čtení a ztracené odpovědi se ověřují stejným klíčem.
- Nečitelný výsledek uložení již neznamená neprovedenou publikaci. Admin zobrazuje stav obnovy a kroky pro pokračování s původním klíčem.

## What's new [sv]

- När webbläsaren öppnas igen kan indata och ursprungliga nycklar återställas från dina publiceringsposter på servern. Tidigare mål är skrivskyddade och förlorade svar kontrolleras med samma nyckel.
- Ett oläsbart sparresultat räknas inte längre som en obearbetad publicering. Admin visar återställningsstatus och steg för att fortsätta med den ursprungliga nyckeln.

## What's new [da]

- Når browseren åbnes igen, kan indtastninger og oprindelige nøgler gendannes fra dine udgivelsesposter på serveren. Tidligere mål er skrivebeskyttede, og mistede svar kontrolleres med samme nøgle.
- Et ulæseligt gemmeresultat regnes ikke længere som en ubehandlet udgivelse. Admin viser gendannelsesstatus og trin til at fortsætte med den oprindelige nøgle.

## What's new [nb]

- Når nettleseren åpnes igjen, kan inndata og opprinnelige nøkler gjenopprettes fra dine publiseringsposter på serveren. Tidligere mål er skrivebeskyttet, og tapte svar kontrolleres med samme nøkkel.
- Et uleselig lagringsresultat regnes ikke lenger som en ubehandlet publisering. Admin viser gjenopprettingsstatus og trinn for å fortsette med den opprinnelige nøkkelen.

## What's new [fi]

- Selaimen uudelleenavaamisen jälkeen voit palauttaa tiedot ja alkuperäiset avaimet omista palvelimelle tallennetuista julkaisuista. Aiemmat kohteet ovat vain luettavia, ja kadonneet vastaukset tarkistetaan samalla avaimella.
- Lukukelvoton tallennustulos ei enää tarkoita käsittelemätöntä julkaisua. Admin näyttää palautustilan ja vaiheet jatkamiseen alkuperäisellä avaimella.

## What's new [hu]

- A böngésző újranyitásakor a saját szerveroldali közzétételi rekordokból visszaállíthatók az adatok és az eredeti kulcsok. A korábbi célok csak olvashatók, az elveszett válaszok ugyanazzal a kulccsal ellenőrizhetők.
- Az olvashatatlan mentési eredmény már nem jelent végre nem hajtott közzétételt. Az Admin megmutatja a helyreállítás állapotát és az eredeti kulccsal való folytatás lépéseit.

## What's new [ro]

- După redeschiderea browserului, recuperați datele și cheile originale din propriile publicări salvate pe server. Destinațiile anterioare sunt doar pentru citire, iar răspunsurile pierdute sunt verificate cu aceeași cheie.
- Un rezultat de salvare ilizibil nu mai este considerat o publicare neprocesată. Admin arată starea recuperării și pașii pentru continuare cu cheia originală.

## What's new [el]

- Μετά το άνοιγμα του προγράμματος περιήγησης, επαναφέρετε εισόδους και αρχικά κλειδιά από τις δικές σας εγγραφές δημοσίευσης στον διακομιστή. Οι προηγούμενοι στόχοι είναι μόνο για ανάγνωση και οι χαμένες απαντήσεις ελέγχονται με το ίδιο κλειδί.
- Ένα μη αναγνώσιμο αποτέλεσμα αποθήκευσης δεν θεωρείται πλέον μη εκτελεσμένη δημοσίευση. Το Admin δείχνει την κατάσταση ανάκτησης και τα βήματα για συνέχεια με το αρχικό κλειδί.

## What's new [vi]

- Sau khi mở lại trình duyệt, có thể khôi phục dữ liệu nhập và khóa thao tác ban đầu từ bản ghi xuất bản của mình trên máy chủ. Đích cũ chỉ cho phép xem; phản hồi bị mất được đối chiếu bằng cùng khóa.
- Kết quả lưu không đọc được không còn bị coi là xuất bản chưa xử lý. Admin hiển thị trạng thái khôi phục và các bước tiếp tục bằng khóa ban đầu.

## What's new [id]

- Setelah membuka kembali browser, pulihkan masukan dan kunci asli dari catatan penerbitan Anda di server. Tujuan lama hanya dapat dibaca, dan respons yang hilang diperiksa dengan kunci yang sama.
- Hasil penyimpanan yang tidak terbaca tidak lagi dianggap sebagai penerbitan yang belum diproses. Admin menampilkan status pemulihan dan langkah untuk melanjutkan dengan kunci asli.
