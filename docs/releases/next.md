# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것

- 기존 Windows·Linux 배포를 유지하면서 macOS 패키지만 추가하는 출시 명령을 추가했습니다." 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 저장된 연결의 인증 정보를 읽을 수 없으면 익명 요청으로 전환하지 않고 중단하며, 기존 연결 파일을 보존합니다.

- 설치 패키지에 Node.js 24.22.2를 동봉하며, Windows 관리자 서비스가 동봉된 런타임을 사용합니다.

- 관리 콘솔이 보안 수정된 Node.js 24.22.2 이상을 요구하도록 하여 구버전 런타임의 빌드·실행을 차단합니다.

- macOS Apple Silicon용 DMG 설치 패키지와 Homebrew 배포 경로를 추가했습니다.

- Linux 패키지를 설치하면 TASTEDEV 업데이트 저장소를 등록합니다. 기존 사용자 지정 저장소 설정은 보존합니다.

- 브라우저를 다시 열어도 본인의 서버 발행 기록에서 입력과 작업 키를 복원할 수 있습니다. 이전 연결 대상의 기록은 조회 전용으로 구분하고, 응답 유실 후에는 같은 키로 결과를 확인해 발행을 이어갑니다.
- 발행 저장 결과를 확인할 수 없을 때 미처리로 오인해 다시 실행하지 않도록 보호합니다. Admin에 복구 상태와 후속 조치를 표시하고, 원래 작업 키로 결과를 확인한 뒤 재개할 수 있습니다.

## What's new [en]

- Unreadable saved connection credentials now stop the request instead of silently using anonymous access; the original connection file is preserved.

- Packages bundle Node.js 24.22.2; the Windows admin service uses the bundled runtime.

- Admin now requires Node.js 24.22.2 or later in the 24.x series, blocking builds and startup on older runtimes.

- Added a release command to add macOS packages while preserving existing Windows and Linux releases.

- Added DMG packaging and Homebrew distribution for macOS Apple Silicon.

- Linux packages register the TASTEDEV update repository during installation while preserving existing custom repository settings.

- After reopening the browser, restore inputs and original operation keys from your server publication records. Records for previous connection targets are read-only, and lost responses can be reconciled using the same key.
- Unreadable publication save results no longer count as unprocessed operations. Admin shows recovery status and next actions, allowing safe resumption after checking the original operation key.

## What's new [ja]

- 保存した接続の認証情報を読み取れない場合、匿名アクセスへ切り替えずリクエストを中止し、元の接続ファイルを保持します。

- パッケージに Node.js 24.22.2 を同梱し、Windows 管理サービスは同梱ランタイムを使用します。

- 管理コンソールはNode.js 24.22.2以降の24.xを必須とし、古いランタイムでのビルドと起動を拒否します。

- 既存のWindows・Linux配布を維持してmacOSパッケージのみ追加するリリースコマンドを追加しました。

- macOS Apple Silicon 向けの DMG パッケージと Homebrew 配布経路を追加しました。

- Linux パッケージのインストール時に TASTEDEV 更新リポジトリを登録し、既存のカスタム設定を保持します。

- ブラウザーを開き直しても、自分のサーバー公開記録から入力と元の操作キーを復元できます。以前の接続先の記録は読み取り専用で区別し、応答喪失後も同じキーで結果を確認して再開できます。
- 公開の保存結果を確認できない場合に未処理と誤認して再実行しないよう保護します。Adminに復旧状態と次の操作を表示し、元の操作キーで結果を確認してから再開できます。

## What's new [zh]

- 无法读取已保存的连接凭据时将停止请求，不再转为匿名访问，并保留原连接文件。

- 安装包内置 Node.js 24.22.2，Windows 管理服务使用内置运行时。

- 管理控制台要求Node.js 24.x且不低于24.22.2，阻止旧运行时构建和启动。

- 新增仅添加macOS软件包的发布命令，保留现有Windows和Linux发布。

- 新增 macOS Apple Silicon 的 DMG 打包和 Homebrew 分发支持。

- 安装 Linux 软件包时会注册 TASTEDEV 更新仓库，并保留现有自定义仓库设置。

- 重新打开浏览器后，可从本人的服务器发布记录恢复输入和原始操作键。以前连接目标的记录以只读方式区分；响应丢失后可用同一键核对结果并继续。
- 无法确认发布保存结果时，不再误判为未处理并重复执行。Admin 显示恢复状态和后续操作，核对原始操作键的结果后可继续。

## What's new [zh-hant]

- 無法讀取已儲存的連線憑證時會停止請求，不再轉為匿名存取，並保留原連線檔案。

- 安裝套件內建 Node.js 24.22.2，Windows 管理服務使用內建執行環境。

- 管理主控台要求Node.js 24.x且不低於24.22.2，阻止舊執行環境建置和啟動。

- 新增僅加入macOS套件的發布指令，保留現有Windows與Linux發布。

- 新增 macOS Apple Silicon 的 DMG 打包與 Homebrew 發佈支援。

- 安裝 Linux 套件時會註冊 TASTEDEV 更新儲存庫，並保留現有自訂儲存庫設定。

- 重新開啟瀏覽器後，可從本人的伺服器發佈記錄復原輸入與原始操作鍵。先前連線目標的記錄以唯讀方式區分；回應遺失後可用相同鍵確認結果並繼續。
- 無法確認發佈儲存結果時，不再誤判為未處理而重複執行。Admin 顯示復原狀態與後續操作，確認原始操作鍵的結果後可繼續。

## What's new [de]

- Nicht lesbare gespeicherte Zugangsdaten stoppen die Anfrage statt anonymen Zugriff zu verwenden. Die ursprüngliche Verbindungsdatei bleibt erhalten.

- Die Pakete enthalten Node.js 24.22.2; der Windows-Verwaltungsdienst nutzt diese Laufzeit.

- Admin benötigt jetzt Node.js 24.x ab 24.22.2 und blockiert Builds und Starts mit älteren Laufzeiten.

- Neuer Release-Befehl zum Ergänzen von macOS-Paketen unter Beibehaltung vorhandener Windows- und Linux-Veröffentlichungen.

- DMG-Paketierung und Homebrew-Verteilung für macOS Apple Silicon hinzugefügt.

- Linux-Pakete registrieren bei der Installation das TASTEDEV-Update-Repository und bewahren vorhandene benutzerdefinierte Repository-Einstellungen.

- Nach erneutem Öffnen des Browsers lassen sich Eingaben und ursprüngliche Vorgangsschlüssel aus eigenen Veröffentlichungsprotokollen wiederherstellen. Frühere Verbindungsziele sind schreibgeschützt; verlorene Antworten werden mit demselben Schlüssel abgeglichen.
- Nicht lesbare Speicherergebnisse gelten nicht mehr als unverarbeitete Veröffentlichungen. Admin zeigt den Wiederherstellungsstatus und weitere Schritte zur Fortsetzung mit dem ursprünglichen Vorgangsschlüssel.

## What's new [es]

- Si las credenciales guardadas no pueden leerse, se detiene la solicitud sin usar acceso anónimo y se conserva el archivo original.

- Los paquetes incluyen Node.js 24.22.2; el servicio de administración de Windows usa este entorno.

- Admin requiere Node.js 24.x desde 24.22.2 y bloquea la compilación y el inicio con versiones anteriores.

- Añadido un comando para agregar paquetes de macOS conservando las versiones publicadas de Windows y Linux.

- Se añadieron paquetes DMG y distribución mediante Homebrew para macOS Apple Silicon.

- Los paquetes de Linux registran el repositorio de actualizaciones de TASTEDEV durante la instalación y conservan la configuración personalizada existente.

- Al reabrir el navegador, puede recuperar las entradas y claves originales desde sus registros de publicación del servidor. Los destinos anteriores son de solo lectura y las respuestas perdidas se comprueban con la misma clave.
- Un resultado de guardado ilegible ya no se considera una publicación sin procesar. Admin muestra el estado de recuperación y los pasos para continuar con la clave original.

## What's new [fr]

- Les identifiants enregistrés illisibles arrêtent la requête sans accès anonyme et le fichier original est conservé.

- Les paquets incluent Node.js 24.22.2 ; le service d’administration Windows utilise cet environnement intégré.

- Admin exige Node.js 24.x à partir de 24.22.2 et bloque la compilation et le démarrage sur les anciennes versions.

- Ajout d’une commande de publication pour ajouter les paquets macOS en conservant les versions Windows et Linux existantes.

- Ajout des paquets DMG et de la distribution Homebrew pour macOS Apple Silicon.

- Les paquets Linux enregistrent le dépôt de mises à jour TASTEDEV à l’installation tout en conservant les paramètres personnalisés existants.

- Après réouverture du navigateur, retrouvez les saisies et les clés d’origine dans vos publications enregistrées sur le serveur. Les anciennes cibles sont en lecture seule et les réponses perdues sont vérifiées avec la même clé.
- Un résultat de sauvegarde illisible n’est plus considéré comme une publication non traitée. Admin affiche l’état de récupération et les étapes pour reprendre avec la clé d’origine.

## What's new [it]

- Le credenziali salvate illeggibili interrompono la richiesta senza accesso anonimo e il file originale viene preservato.

- I pacchetti includono Node.js 24.22.2; il servizio di amministrazione Windows usa il runtime incluso.

- Admin richiede Node.js 24.x dalla versione 24.22.2 e blocca compilazione e avvio con runtime precedenti.

- Aggiunto un comando di rilascio per aggiungere pacchetti macOS mantenendo le versioni Windows e Linux esistenti.

- Aggiunti pacchetti DMG e distribuzione tramite Homebrew per macOS Apple Silicon.

- I pacchetti Linux registrano il repository degli aggiornamenti TASTEDEV durante l’installazione, preservando le impostazioni personalizzate esistenti.

- Riaprendo il browser, è possibile recuperare dati e chiavi originali dai propri registri di pubblicazione sul server. Le vecchie destinazioni sono di sola lettura e le risposte perse vengono verificate con la stessa chiave.
- Un risultato di salvataggio illeggibile non viene più considerato una pubblicazione non eseguita. Admin mostra lo stato di recupero e i passaggi per riprendere con la chiave originale.

## What's new [pt]

- Credenciais salvas ilegíveis interrompem a solicitação sem acesso anônimo e preservam o arquivo original.

- Os pacotes incluem Node.js 24.22.2; o serviço de administração do Windows usa esse runtime.

- O Admin exige Node.js 24.x a partir de 24.22.2 e bloqueia compilações e inicializações com versões anteriores.

- Adicionado comando de publicação para incluir pacotes macOS preservando as versões Windows e Linux existentes.

- Adicionados pacotes DMG e distribuição pelo Homebrew para macOS Apple Silicon.

- Os pacotes Linux registam o repositório de atualizações TASTEDEV durante a instalação e preservam as definições personalizadas existentes.

- Ao reabrir o navegador, restaure os dados e as chaves originais dos seus registros de publicação no servidor. Destinos anteriores ficam somente para leitura e respostas perdidas são verificadas com a mesma chave.
- Um resultado de salvamento ilegível não é mais considerado uma publicação não processada. O Admin mostra o estado de recuperação e os passos para retomar com a chave original.

## What's new [ru]

- Если сохранённые учётные данные не читаются, запрос останавливается без анонимного доступа, а исходный файл сохраняется.

- Пакеты включают Node.js 24.22.2; служба администрирования Windows использует встроенную среду.

- Admin требует Node.js 24.x версии 24.22.2 или новее и блокирует сборку и запуск на старых версиях.

- Добавлена команда выпуска пакетов macOS с сохранением существующих выпусков Windows и Linux.

- Добавлены пакеты DMG и распространение через Homebrew для macOS Apple Silicon.

- Пакеты Linux регистрируют репозиторий обновлений TASTEDEV при установке, сохраняя существующие пользовательские настройки.

- После повторного открытия браузера можно восстановить данные и исходные ключи из своих записей публикации на сервере. Записи прежних подключений доступны только для чтения, а потерянные ответы проверяются с тем же ключом.
- Недоступный результат сохранения больше не считается невыполненной публикацией. Admin показывает состояние восстановления и дальнейшие действия для продолжения с исходным ключом.

## What's new [nl]

- Onleesbare opgeslagen inloggegevens stoppen het verzoek zonder anonieme toegang; het oorspronkelijke verbindingsbestand blijft behouden.

- De pakketten bevatten Node.js 24.22.2; de Windows-beheerservice gebruikt deze runtime.

- Admin vereist Node.js 24.x vanaf 24.22.2 en blokkeert bouwen en starten met oudere runtimes.

- Een releaseopdracht toegevoegd om macOS-pakketten toe te voegen met behoud van bestaande Windows- en Linux-releases.

- DMG-pakketten en Homebrew-distributie voor macOS Apple Silicon toegevoegd.

- Linux-pakketten registreren de TASTEDEV-updaterepository tijdens de installatie en behouden bestaande aangepaste repository-instellingen.

- Herstel na het heropenen van de browser invoer en oorspronkelijke sleutels uit uw publicatierecords op de server. Eerdere verbindingsdoelen zijn alleen-lezen en verloren antwoorden worden met dezelfde sleutel gecontroleerd.
- Een onleesbaar opslagresultaat telt niet meer als een onverwerkte publicatie. Admin toont de herstelstatus en stappen om met de oorspronkelijke sleutel verder te gaan.

## What's new [pl]

- Nieczytelne zapisane dane uwierzytelniające zatrzymują żądanie bez dostępu anonimowego, zachowując oryginalny plik.

- Pakiety zawierają Node.js 24.22.2; usługa administracyjna Windows korzysta z dołączonego środowiska.

- Admin wymaga Node.js 24.x od wersji 24.22.2 i blokuje kompilację oraz uruchamianie na starszych wersjach.

- Dodano polecenie wydania pakietów macOS z zachowaniem istniejących wydań Windows i Linux.

- Dodano pakiety DMG i dystrybucję przez Homebrew dla macOS Apple Silicon.

- Pakiety Linux rejestrują repozytorium aktualizacji TASTEDEV podczas instalacji, zachowując istniejące ustawienia niestandardowe.

- Po ponownym otwarciu przeglądarki można odtworzyć dane i pierwotne klucze z własnych zapisów publikacji na serwerze. Poprzednie cele są tylko do odczytu, a utracone odpowiedzi sprawdzane są z tym samym kluczem.
- Nieczytelny wynik zapisu nie jest już uznawany za niewykonaną publikację. Admin pokazuje stan odzyskiwania i kroki wznowienia z pierwotnym kluczem.

## What's new [uk]

- Якщо збережені облікові дані не читаються, запит зупиняється без анонімного доступу, а початковий файл зберігається.

- Пакети містять Node.js 24.22.2; служба адміністрування Windows використовує вбудоване середовище.

- Admin потребує Node.js 24.x версії 24.22.2 або новішої та блокує збирання й запуск на старих версіях.

- Додано команду випуску пакетів macOS зі збереженням наявних випусків Windows і Linux.

- Додано пакети DMG і розповсюдження через Homebrew для macOS Apple Silicon.

- Пакети Linux реєструють репозиторій оновлень TASTEDEV під час установлення, зберігаючи наявні користувацькі налаштування.

- Після повторного відкриття браузера можна відновити дані та початкові ключі зі своїх записів публікацій на сервері. Попередні цілі доступні лише для читання, а втрачені відповіді перевіряються з тим самим ключем.
- Недоступний результат збереження більше не вважається невиконаною публікацією. Admin показує стан відновлення та подальші дії для продовження з початковим ключем.

## What's new [tr]

- Kayıtlı kimlik bilgileri okunamazsa anonim erişim yerine istek durdurulur ve özgün bağlantı dosyası korunur.

- Paketler Node.js 24.22.2 içerir; Windows yönetim hizmeti paketle gelen çalışma zamanını kullanır.

- Admin artık Node.js 24.x için en az 24.22.2 gerektirir; eski sürümlerle derleme ve başlatma engellenir.

- Mevcut Windows ve Linux sürümlerini koruyarak macOS paketleri ekleyen yayın komutu eklendi.

- macOS Apple Silicon için DMG paketleme ve Homebrew dağıtımı eklendi.

- Linux paketleri kurulum sırasında TASTEDEV güncelleme deposunu kaydeder ve mevcut özel depo ayarlarını korur.

- Tarayıcı yeniden açıldığında girdiler ve özgün işlem anahtarları sunucudaki kendi yayımlama kayıtlarınızdan geri yüklenir. Önceki hedefler salt okunurdur; kayıp yanıtlar aynı anahtarla denetlenir.
- Okunamayan kayıt sonucu artık işlenmemiş yayın sayılmaz. Admin, özgün anahtarla devam etmek için kurtarma durumunu ve sonraki adımları gösterir.

## What's new [cs]

- Nečitelné uložené přihlašovací údaje zastaví požadavek bez anonymního přístupu a původní soubor zůstane zachován.

- Balíčky obsahují Node.js 24.22.2; služba správy Windows používá přibalené běhové prostředí.

- Admin vyžaduje Node.js 24.x od verze 24.22.2 a blokuje sestavení i spuštění ve starších verzích.

- Přidán příkaz pro doplnění balíčků macOS se zachováním stávajících vydání Windows a Linux.

- Přidány balíčky DMG a distribuce přes Homebrew pro macOS Apple Silicon.

- Balíčky Linux při instalaci registrují repozitář aktualizací TASTEDEV a zachovávají stávající vlastní nastavení.

- Po opětovném otevření prohlížeče obnovíte vstupy a původní klíče ze svých záznamů publikací na serveru. Předchozí cíle jsou jen pro čtení a ztracené odpovědi se ověřují stejným klíčem.
- Nečitelný výsledek uložení již neznamená neprovedenou publikaci. Admin zobrazuje stav obnovy a kroky pro pokračování s původním klíčem.

## What's new [sv]

- Oläsliga sparade inloggningsuppgifter stoppar begäran utan anonym åtkomst och originalfilen bevaras.

- Paketen innehåller Node.js 24.22.2; Windows administrationstjänst använder den medföljande körmiljön.

- Admin kräver Node.js 24.x från 24.22.2 och blockerar bygge och start med äldre versioner.

- Lade till ett publiceringskommando för macOS-paket som bevarar befintliga Windows- och Linux-versioner.

- Lagt till DMG-paket och Homebrew-distribution för macOS Apple Silicon.

- Linux-paket registrerar TASTEDEV:s uppdateringsförråd vid installationen och bevarar befintliga anpassade inställningar.

- När webbläsaren öppnas igen kan indata och ursprungliga nycklar återställas från dina publiceringsposter på servern. Tidigare mål är skrivskyddade och förlorade svar kontrolleras med samma nyckel.
- Ett oläsbart sparresultat räknas inte längre som en obearbetad publicering. Admin visar återställningsstatus och steg för att fortsätta med den ursprungliga nyckeln.

## What's new [da]

- Ulæselige gemte legitimationsoplysninger stopper anmodningen uden anonym adgang, og den oprindelige fil bevares.

- Pakkerne indeholder Node.js 24.22.2; Windows-administrationstjenesten bruger det medfølgende miljø.

- Admin kræver Node.js 24.x fra 24.22.2 og blokerer bygning og start med ældre versioner.

- Tilføjet en udgivelseskommando til macOS-pakker, som bevarer eksisterende Windows- og Linux-udgivelser.

- Tilføjet DMG-pakker og Homebrew-distribution til macOS Apple Silicon.

- Linux-pakker registrerer TASTEDEV-opdateringsarkivet under installationen og bevarer eksisterende brugerdefinerede indstillinger.

- Når browseren åbnes igen, kan indtastninger og oprindelige nøgler gendannes fra dine udgivelsesposter på serveren. Tidligere mål er skrivebeskyttede, og mistede svar kontrolleres med samme nøgle.
- Et ulæseligt gemmeresultat regnes ikke længere som en ubehandlet udgivelse. Admin viser gendannelsesstatus og trin til at fortsætte med den oprindelige nøgle.

## What's new [nb]

- Uleselig lagret påloggingsinformasjon stopper forespørselen uten anonym tilgang, og originalfilen bevares.

- Pakkene inneholder Node.js 24.22.2; administrasjonstjenesten i Windows bruker det medfølgende kjøremiljøet.

- Admin krever Node.js 24.x fra 24.22.2 og blokkerer bygging og oppstart med eldre versjoner.

- Lagt til en utgivelseskommando for macOS-pakker som bevarer eksisterende Windows- og Linux-utgivelser.

- Lagt til DMG-pakker og Homebrew-distribusjon for macOS Apple Silicon.

- Linux-pakker registrerer TASTEDEV-oppdateringsarkivet under installasjon og bevarer eksisterende egendefinerte innstillinger.

- Når nettleseren åpnes igjen, kan inndata og opprinnelige nøkler gjenopprettes fra dine publiseringsposter på serveren. Tidligere mål er skrivebeskyttet, og tapte svar kontrolleres med samme nøkkel.
- Et uleselig lagringsresultat regnes ikke lenger som en ubehandlet publisering. Admin viser gjenopprettingsstatus og trinn for å fortsette med den opprinnelige nøkkelen.

## What's new [fi]

- Lukukelvottomat tallennetut tunnistetiedot pysäyttävät pyynnön ilman anonyymiä käyttöä ja alkuperäinen tiedosto säilyy.

- Paketit sisältävät Node.js 24.22.2:n; Windowsin hallintapalvelu käyttää mukana toimitettua ajoympäristöä.

- Admin vaatii Node.js 24.x:n version 24.22.2 tai uudemman ja estää koonnin ja käynnistyksen vanhemmilla versioilla.

- Lisätty julkaisukomento macOS-pakettien lisäämiseen säilyttäen nykyiset Windows- ja Linux-julkaisut.

- Lisätty DMG-paketointi ja Homebrew-jakelu macOS Apple Siliconille.

- Linux-paketit rekisteröivät TASTEDEV-päivitysvaraston asennuksen aikana ja säilyttävät nykyiset mukautetut asetukset.

- Selaimen uudelleenavaamisen jälkeen voit palauttaa tiedot ja alkuperäiset avaimet omista palvelimelle tallennetuista julkaisuista. Aiemmat kohteet ovat vain luettavia, ja kadonneet vastaukset tarkistetaan samalla avaimella.
- Lukukelvoton tallennustulos ei enää tarkoita käsittelemätöntä julkaisua. Admin näyttää palautustilan ja vaiheet jatkamiseen alkuperäisellä avaimella.

## What's new [hu]

- Az olvashatatlan mentett hitelesítő adatok leállítják a kérést névtelen hozzáférés nélkül, az eredeti fájl megőrzésével.

- A csomagok tartalmazzák a Node.js 24.22.2-t; a Windows felügyeleti szolgáltatása ezt a futtatókörnyezetet használja.

- Az Admin Node.js 24.x 24.22.2 vagy újabb verziót igényel; régebbi verzióval nem fordítható és indítható.

- Új kiadási parancs macOS-csomagok hozzáadásához a meglévő Windows- és Linux-kiadások megőrzésével.

- DMG-csomagolás és Homebrew-terjesztés hozzáadva macOS Apple Siliconhoz.

- A Linux-csomagok telepítéskor regisztrálják a TASTEDEV frissítési tárolóját, és megőrzik a meglévő egyéni beállításokat.

- A böngésző újranyitásakor a saját szerveroldali közzétételi rekordokból visszaállíthatók az adatok és az eredeti kulcsok. A korábbi célok csak olvashatók, az elveszett válaszok ugyanazzal a kulccsal ellenőrizhetők.
- Az olvashatatlan mentési eredmény már nem jelent végre nem hajtott közzétételt. Az Admin megmutatja a helyreállítás állapotát és az eredeti kulccsal való folytatás lépéseit.

## What's new [ro]

- Datele de autentificare salvate ilizibile opresc cererea fără acces anonim și păstrează fișierul original.

- Pachetele includ Node.js 24.22.2; serviciul de administrare Windows folosește mediul inclus.

- Admin necesită Node.js 24.x de la 24.22.2 și blochează compilarea și pornirea cu versiuni mai vechi.

- Comandă nouă de publicare pentru adăugarea pachetelor macOS, păstrând versiunile Windows și Linux existente.

- Au fost adăugate pachete DMG și distribuția prin Homebrew pentru macOS Apple Silicon.

- Pachetele Linux înregistrează depozitul de actualizări TASTEDEV în timpul instalării și păstrează setările personalizate existente.

- După redeschiderea browserului, recuperați datele și cheile originale din propriile publicări salvate pe server. Destinațiile anterioare sunt doar pentru citire, iar răspunsurile pierdute sunt verificate cu aceeași cheie.
- Un rezultat de salvare ilizibil nu mai este considerat o publicare neprocesată. Admin arată starea recuperării și pașii pentru continuare cu cheia originală.

## What's new [el]

- Τα μη αναγνώσιμα αποθηκευμένα διαπιστευτήρια διακόπτουν το αίτημα χωρίς ανώνυμη πρόσβαση και διατηρούν το αρχικό αρχείο.

- Τα πακέτα περιλαμβάνουν Node.js 24.22.2 και η υπηρεσία διαχείρισης των Windows χρησιμοποιεί το ενσωματωμένο περιβάλλον.

- Το Admin απαιτεί Node.js 24.x από 24.22.2 και αποκλείει τη μεταγλώττιση και εκκίνηση σε παλαιότερες εκδόσεις.

- Προστέθηκε εντολή έκδοσης για προσθήκη πακέτων macOS με διατήρηση των υπαρχουσών εκδόσεων Windows και Linux.

- Προστέθηκαν πακέτα DMG και διανομή μέσω Homebrew για macOS Apple Silicon.

- Τα πακέτα Linux καταχωρίζουν το αποθετήριο ενημερώσεων TASTEDEV κατά την εγκατάσταση και διατηρούν τις υπάρχουσες προσαρμοσμένες ρυθμίσεις.

- Μετά το άνοιγμα του προγράμματος περιήγησης, επαναφέρετε εισόδους και αρχικά κλειδιά από τις δικές σας εγγραφές δημοσίευσης στον διακομιστή. Οι προηγούμενοι στόχοι είναι μόνο για ανάγνωση και οι χαμένες απαντήσεις ελέγχονται με το ίδιο κλειδί.
- Ένα μη αναγνώσιμο αποτέλεσμα αποθήκευσης δεν θεωρείται πλέον μη εκτελεσμένη δημοσίευση. Το Admin δείχνει την κατάσταση ανάκτησης και τα βήματα για συνέχεια με το αρχικό κλειδί.

## What's new [vi]

- Thông tin xác thực đã lưu không đọc được sẽ dừng yêu cầu thay vì truy cập ẩn danh và giữ nguyên tệp gốc.

- Gói cài đặt kèm Node.js 24.22.2; dịch vụ quản trị Windows sử dụng môi trường đi kèm.

- Admin yêu cầu Node.js 24.x từ 24.22.2 và chặn biên dịch, khởi động trên phiên bản cũ hơn.

- Thêm lệnh phát hành để bổ sung gói macOS và giữ nguyên các bản phát hành Windows và Linux hiện có.

- Đã bổ sung gói DMG và phân phối qua Homebrew cho macOS Apple Silicon.

- Gói Linux đăng ký kho cập nhật TASTEDEV khi cài đặt và giữ nguyên cấu hình kho tùy chỉnh hiện có.

- Sau khi mở lại trình duyệt, có thể khôi phục dữ liệu nhập và khóa thao tác ban đầu từ bản ghi xuất bản của mình trên máy chủ. Đích cũ chỉ cho phép xem; phản hồi bị mất được đối chiếu bằng cùng khóa.
- Kết quả lưu không đọc được không còn bị coi là xuất bản chưa xử lý. Admin hiển thị trạng thái khôi phục và các bước tiếp tục bằng khóa ban đầu.

## What's new [id]

- Kredensial tersimpan yang tidak terbaca menghentikan permintaan tanpa akses anonim dan mempertahankan berkas asli.

- Paket menyertakan Node.js 24.22.2; layanan admin Windows menggunakan runtime bawaan.

- Admin memerlukan Node.js 24.x mulai 24.22.2 dan memblokir build serta startup pada versi lama.

- Menambahkan perintah rilis untuk menambah paket macOS sambil mempertahankan rilis Windows dan Linux yang ada.

- Menambahkan paket DMG dan distribusi Homebrew untuk macOS Apple Silicon.

- Paket Linux mendaftarkan repositori pembaruan TASTEDEV saat instalasi sambil mempertahankan pengaturan repositori khusus yang ada.

- Setelah membuka kembali browser, pulihkan masukan dan kunci asli dari catatan penerbitan Anda di server. Tujuan lama hanya dapat dibaca, dan respons yang hilang diperiksa dengan kunci yang sama.
- Hasil penyimpanan yang tidak terbaca tidak lagi dianggap sebagai penerbitan yang belum diproses. Admin menampilkan status pemulihan dan langkah untuk melanjutkan dengan kunci asli.
