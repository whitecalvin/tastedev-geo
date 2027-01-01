# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- WFS에서 피처마다 자체 범위를 함께 내보낼 수 있습니다. GeoServer와 같은 `featureBounding` 설정을 켜면 GML과 GeoJSON에 적용되며, GeoServer에서 가져올 때 이 설정도 옮겨집니다.
- WCS 2.0.1에서 `multipart/related`를 요청하면 커버리지의 GML 설명과 데이터를 한 응답에 나누어 받습니다.
- WPS가 지원하지 않는 버전을 요청하면 버전 협상 오류로 알리고, 응답의 언어 표시가 서비스 정보와 같아졌습니다.
- WFS와 CSW의 XML 조건에서 대소문자를 구분하지 않는 같음 비교(`matchCase="false"`)를 지원합니다.

## What's new [en]

- WFS can include each feature's own bounds. Turn on the `featureBounding` setting, the same as in GeoServer, and it applies to GML and GeoJSON. The setting is also carried over when you import from GeoServer.
- When a WCS 2.0.1 request asks for `multipart/related`, the GML description and the data of the coverage arrive as separate parts of one response.
- WPS reports a version negotiation error when an unsupported version is requested, and the language of its responses now matches the service information.
- XML filters in WFS and CSW support equality comparisons that ignore case (`matchCase="false"`).

## What's new [ja]

- WFSで地物ごとの範囲を出力できます。GeoServerと同じ`featureBounding`設定を有効にするとGMLとGeoJSONに適用され、GeoServerからの取り込み時にもこの設定が引き継がれます。
- WCS 2.0.1で`multipart/related`を要求すると、カバレッジのGML記述とデータを1つの応答の中で別々のパートとして受け取れます。
- WPSは対応していないバージョンを要求されるとバージョン交渉エラーを返し、応答の言語表示がサービス情報と一致するようになりました。
- WFSとCSWのXMLフィルターで、大文字と小文字を区別しない等価比較（`matchCase="false"`）に対応しました。

## What's new [zh]

- WFS 可以输出每个要素自身的范围。启用与 GeoServer 相同的 `featureBounding` 设置后，将应用于 GML 和 GeoJSON；从 GeoServer 导入时也会带入该设置。
- 在 WCS 2.0.1 中请求 `multipart/related` 时，覆盖范围的 GML 描述和数据会作为同一响应中的不同部分返回。
- 请求不支持的版本时，WPS 会返回版本协商错误；响应中的语言标识现在与服务信息一致。
- WFS 和 CSW 的 XML 过滤条件支持不区分大小写的相等比较（`matchCase="false"`）。

## What's new [zh-hant]

- WFS 可以輸出每個圖徵自身的範圍。啟用與 GeoServer 相同的 `featureBounding` 設定後，會套用至 GML 和 GeoJSON；從 GeoServer 匯入時也會帶入此設定。
- 在 WCS 2.0.1 中要求 `multipart/related` 時，涵蓋資料的 GML 描述與資料會以同一回應中的不同部分傳回。
- 要求不支援的版本時，WPS 會傳回版本協商錯誤；回應中的語言標示現在與服務資訊一致。
- WFS 和 CSW 的 XML 篩選條件支援不區分大小寫的相等比較（`matchCase="false"`）。

## What's new [de]

- WFS kann zu jedem Feature dessen eigene Ausdehnung ausgeben. Die Einstellung `featureBounding` entspricht der von GeoServer, gilt für GML und GeoJSON und wird beim Import aus GeoServer übernommen.
- Fordert eine WCS-2.0.1-Anfrage `multipart/related` an, kommen die GML-Beschreibung und die Daten des Coverages als getrennte Teile einer Antwort an.
- WPS meldet bei einer nicht unterstützten Version einen Fehler der Versionsaushandlung, und die Sprachangabe der Antworten stimmt nun mit den Dienstinformationen überein.
- XML-Filter in WFS und CSW unterstützen Gleichheitsvergleiche ohne Beachtung der Groß- und Kleinschreibung (`matchCase="false"`).

## What's new [fr]

- WFS peut inclure l'emprise propre à chaque entité. Activez le réglage `featureBounding`, identique à celui de GeoServer : il s'applique au GML et au GeoJSON et est repris lors d'un import depuis GeoServer.
- Lorsqu'une requête WCS 2.0.1 demande `multipart/related`, la description GML et les données de la couverture arrivent en parties distinctes d'une même réponse.
- WPS signale une erreur de négociation de version lorsqu'une version non prise en charge est demandée, et la langue de ses réponses correspond désormais aux informations du service.
- Les filtres XML de WFS et CSW prennent en charge les comparaisons d'égalité insensibles à la casse (`matchCase="false"`).

## What's new [es]

- WFS puede incluir la extensión propia de cada entidad. Active el ajuste `featureBounding`, igual que en GeoServer: se aplica a GML y GeoJSON y también se conserva al importar desde GeoServer.
- Cuando una solicitud WCS 2.0.1 pide `multipart/related`, la descripción GML y los datos de la cobertura llegan como partes separadas de una misma respuesta.
- WPS informa de un error de negociación de versión cuando se solicita una versión no compatible, y el idioma de sus respuestas coincide ahora con la información del servicio.
- Los filtros XML de WFS y CSW admiten comparaciones de igualdad que no distinguen mayúsculas de minúsculas (`matchCase="false"`).

## What's new [pt]

- O WFS pode incluir a extensão própria de cada feição. Ative a configuração `featureBounding`, igual à do GeoServer: ela se aplica a GML e GeoJSON e também é mantida ao importar do GeoServer.
- Quando uma solicitação WCS 2.0.1 pede `multipart/related`, a descrição GML e os dados da cobertura chegam como partes separadas de uma única resposta.
- O WPS informa um erro de negociação de versão quando uma versão não compatível é solicitada, e o idioma das respostas agora corresponde às informações do serviço.
- Os filtros XML do WFS e do CSW aceitam comparações de igualdade que não diferenciam maiúsculas de minúsculas (`matchCase="false"`).

## What's new [it]

- WFS può includere l'estensione propria di ogni elemento. Attivi l'impostazione `featureBounding`, uguale a quella di GeoServer: si applica a GML e GeoJSON e viene mantenuta anche nell'importazione da GeoServer.
- Quando una richiesta WCS 2.0.1 chiede `multipart/related`, la descrizione GML e i dati della copertura arrivano come parti separate di un'unica risposta.
- WPS segnala un errore di negoziazione della versione quando viene richiesta una versione non supportata e la lingua delle risposte corrisponde ora alle informazioni del servizio.
- I filtri XML di WFS e CSW supportano confronti di uguaglianza senza distinzione tra maiuscole e minuscole (`matchCase="false"`).

## What's new [ru]

- WFS может выводить собственный охват каждого объекта. Включите параметр `featureBounding`, такой же, как в GeoServer: он действует для GML и GeoJSON и переносится при импорте из GeoServer.
- Если запрос WCS 2.0.1 требует `multipart/related`, описание GML и данные покрытия приходят отдельными частями одного ответа.
- При запросе неподдерживаемой версии WPS сообщает об ошибке согласования версии, а язык ответов теперь совпадает со сведениями о службе.
- XML-фильтры WFS и CSW поддерживают сравнение на равенство без учёта регистра (`matchCase="false"`).

## What's new [uk]

- WFS може виводити власне охоплення кожного об'єкта. Увімкніть параметр `featureBounding`, такий самий, як у GeoServer: він діє для GML і GeoJSON та переноситься під час імпорту з GeoServer.
- Якщо запит WCS 2.0.1 вимагає `multipart/related`, опис GML і дані покриття надходять окремими частинами однієї відповіді.
- У разі запиту непідтримуваної версії WPS повідомляє про помилку узгодження версії, а мова відповідей тепер збігається з відомостями про службу.
- XML-фільтри WFS і CSW підтримують порівняння на рівність без урахування регістру (`matchCase="false"`).

## What's new [pl]

- WFS może podawać własny zasięg każdego obiektu. Włącz ustawienie `featureBounding`, takie samo jak w GeoServer: działa dla GML i GeoJSON i jest przenoszone podczas importu z GeoServer.
- Gdy żądanie WCS 2.0.1 prosi o `multipart/related`, opis GML i dane pokrycia są przesyłane jako osobne części jednej odpowiedzi.
- WPS zgłasza błąd negocjacji wersji, gdy zażądano nieobsługiwanej wersji, a język odpowiedzi jest teraz zgodny z informacjami o usłudze.
- Filtry XML w WFS i CSW obsługują porównania równości bez rozróżniania wielkości liter (`matchCase="false"`).

## What's new [cs]

- WFS může u každého prvku uvádět jeho vlastní rozsah. Zapněte nastavení `featureBounding`, stejné jako v GeoServeru: platí pro GML a GeoJSON a přenáší se i při importu z GeoServeru.
- Když požadavek WCS 2.0.1 žádá `multipart/related`, popis GML a data pokrytí přijdou jako samostatné části jedné odpovědi.
- WPS při požadavku na nepodporovanou verzi hlásí chybu vyjednávání verze a jazyk odpovědí nyní odpovídá informacím o službě.
- Filtry XML ve WFS a CSW podporují porovnání rovnosti bez rozlišení velikosti písmen (`matchCase="false"`).

## What's new [hu]

- A WFS minden elemhez meg tudja adni annak saját kiterjedését. Kapcsolja be a GeoServerével azonos `featureBounding` beállítást: a GML és a GeoJSON kimenetre érvényes, és a GeoServerből való importáláskor is megmarad.
- Ha egy WCS 2.0.1 kérés `multipart/related` választ kér, a lefedettség GML-leírása és adatai egyetlen válasz külön részeiként érkeznek.
- A WPS verzióegyeztetési hibát jelez, ha nem támogatott verziót kérnek, és a válaszok nyelve mostantól megegyezik a szolgáltatás adataival.
- A WFS és a CSW XML-szűrői támogatják a kis- és nagybetűket nem megkülönböztető egyenlőségvizsgálatot (`matchCase="false"`).

## What's new [ro]

- WFS poate include extinderea proprie a fiecărei entități. Activați setarea `featureBounding`, la fel ca în GeoServer: se aplică pentru GML și GeoJSON și se păstrează la importul din GeoServer.
- Când o cerere WCS 2.0.1 solicită `multipart/related`, descrierea GML și datele acoperirii sosesc ca părți separate ale aceluiași răspuns.
- WPS raportează o eroare de negociere a versiunii când se solicită o versiune neacceptată, iar limba răspunsurilor corespunde acum informațiilor serviciului.
- Filtrele XML din WFS și CSW acceptă comparații de egalitate care nu țin cont de majuscule și minuscule (`matchCase="false"`).

## What's new [nl]

- WFS kan bij elk object de eigen omvang meegeven. Schakel de instelling `featureBounding` in, dezelfde als in GeoServer: ze geldt voor GML en GeoJSON en wordt ook overgenomen bij het importeren uit GeoServer.
- Als een WCS 2.0.1-verzoek om `multipart/related` vraagt, komen de GML-beschrijving en de gegevens van de coverage als afzonderlijke delen van één antwoord binnen.
- WPS meldt een fout bij de versieonderhandeling wanneer een niet-ondersteunde versie wordt gevraagd, en de taal van de antwoorden komt nu overeen met de service-informatie.
- XML-filters in WFS en CSW ondersteunen gelijkheidsvergelijkingen die hoofdletters en kleine letters niet onderscheiden (`matchCase="false"`).

## What's new [sv]

- WFS kan ange varje objekts egen utbredning. Slå på inställningen `featureBounding`, samma som i GeoServer: den gäller för GML och GeoJSON och följer med vid import från GeoServer.
- När en WCS 2.0.1-begäran ber om `multipart/related` kommer täckningens GML-beskrivning och data som separata delar av ett och samma svar.
- WPS rapporterar ett versionsförhandlingsfel när en version som inte stöds begärs, och svarens språk stämmer nu med tjänstinformationen.
- XML-filter i WFS och CSW stöder likhetsjämförelser som inte skiljer på versaler och gemener (`matchCase="false"`).

## What's new [da]

- WFS kan medtage hvert objekts egen udstrækning. Slå indstillingen `featureBounding` til, den samme som i GeoServer: Den gælder for GML og GeoJSON og følger med ved import fra GeoServer.
- Når en WCS 2.0.1-anmodning beder om `multipart/related`, kommer dækningens GML-beskrivelse og data som separate dele af ét svar.
- WPS melder en fejl i versionsforhandlingen, når der anmodes om en version, der ikke understøttes, og svarenes sprog svarer nu til tjenesteoplysningerne.
- XML-filtre i WFS og CSW understøtter lighedssammenligninger, der ikke skelner mellem store og små bogstaver (`matchCase="false"`).

## What's new [nb]

- WFS kan ta med hvert objekts egen utstrekning. Slå på innstillingen `featureBounding`, den samme som i GeoServer: Den gjelder for GML og GeoJSON og følger med ved import fra GeoServer.
- Når en WCS 2.0.1-forespørsel ber om `multipart/related`, kommer dekningens GML-beskrivelse og data som separate deler av ett svar.
- WPS melder en feil i versjonsforhandlingen når det bes om en versjon som ikke støttes, og språket i svarene stemmer nå med tjenesteinformasjonen.
- XML-filtre i WFS og CSW støtter likhetssammenligninger som ikke skiller mellom store og små bokstaver (`matchCase="false"`).

## What's new [fi]

- WFS voi ilmoittaa jokaisen kohteen oman ulottuvuuden. Ota käyttöön asetus `featureBounding`, joka on sama kuin GeoServerissä: se koskee GML- ja GeoJSON-muotoja ja siirtyy mukana tuotaessa GeoServeristä.
- Kun WCS 2.0.1 -pyyntö pyytää muotoa `multipart/related`, kattavuuden GML-kuvaus ja tiedot saapuvat yhden vastauksen erillisinä osina.
- WPS ilmoittaa versioneuvottelun virheestä, kun pyydetään versiota, jota ei tueta, ja vastausten kieli vastaa nyt palvelun tietoja.
- WFS:n ja CSW:n XML-suodattimet tukevat yhtäsuuruusvertailua, joka ei erota isoja ja pieniä kirjaimia (`matchCase="false"`).

## What's new [el]

- Το WFS μπορεί να περιλαμβάνει την έκταση κάθε στοιχείου. Ενεργοποιήστε τη ρύθμιση `featureBounding`, ίδια με του GeoServer: ισχύει για GML και GeoJSON και μεταφέρεται κατά την εισαγωγή από τον GeoServer.
- Όταν ένα αίτημα WCS 2.0.1 ζητά `multipart/related`, η περιγραφή GML και τα δεδομένα της κάλυψης φτάνουν ως ξεχωριστά μέρη μίας απάντησης.
- Το WPS αναφέρει σφάλμα διαπραγμάτευσης έκδοσης όταν ζητείται μη υποστηριζόμενη έκδοση και η γλώσσα των απαντήσεων συμφωνεί πλέον με τις πληροφορίες της υπηρεσίας.
- Τα φίλτρα XML στο WFS και στο CSW υποστηρίζουν συγκρίσεις ισότητας χωρίς διάκριση πεζών και κεφαλαίων (`matchCase="false"`).

## What's new [tr]

- WFS her detayın kendi kapsamını çıktıya ekleyebilir. GeoServer'dakiyle aynı olan `featureBounding` ayarını açın: GML ve GeoJSON için geçerlidir ve GeoServer'dan içe aktarırken de taşınır.
- Bir WCS 2.0.1 isteği `multipart/related` istediğinde, kapsamanın GML açıklaması ve verileri tek bir yanıtın ayrı bölümleri olarak gelir.
- WPS, desteklenmeyen bir sürüm istendiğinde sürüm anlaşması hatası bildirir ve yanıtların dili artık hizmet bilgileriyle aynıdır.
- WFS ve CSW'deki XML filtreleri, büyük/küçük harf ayrımı yapmayan eşitlik karşılaştırmalarını destekler (`matchCase="false"`).

## What's new [id]

- WFS dapat menyertakan cakupan masing-masing fitur. Aktifkan pengaturan `featureBounding`, sama seperti di GeoServer: pengaturan ini berlaku untuk GML dan GeoJSON dan ikut terbawa saat mengimpor dari GeoServer.
- Saat permintaan WCS 2.0.1 meminta `multipart/related`, deskripsi GML dan data cakupan tiba sebagai bagian terpisah dalam satu respons.
- WPS melaporkan kesalahan negosiasi versi saat versi yang tidak didukung diminta, dan bahasa responsnya kini sesuai dengan informasi layanan.
- Filter XML di WFS dan CSW mendukung perbandingan kesamaan yang tidak membedakan huruf besar dan kecil (`matchCase="false"`).

## What's new [vi]

- WFS có thể kèm theo phạm vi riêng của từng đối tượng. Bật thiết lập `featureBounding`, giống như trong GeoServer: thiết lập áp dụng cho GML và GeoJSON và cũng được giữ lại khi nhập từ GeoServer.
- Khi một yêu cầu WCS 2.0.1 đòi `multipart/related`, phần mô tả GML và dữ liệu của lớp phủ được trả về thành các phần riêng trong cùng một phản hồi.
- WPS báo lỗi thương lượng phiên bản khi có yêu cầu phiên bản không được hỗ trợ, và ngôn ngữ của phản hồi nay khớp với thông tin dịch vụ.
- Bộ lọc XML trong WFS và CSW hỗ trợ so sánh bằng không phân biệt chữ hoa chữ thường (`matchCase="false"`).
