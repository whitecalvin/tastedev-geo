# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- GeoPackage WFS 기본키 선언에서 선택 필드와 명시적 NOT NULL 제약을 GeoServer에 맞췄습니다. 피처 ID와 원본 DB 제약은 유지됩니다.

- Shapefile·GeoPackage 원본이나 보조 파일이 바뀌면 이전 스키마의 조회를 차단하고, 진행 중 조회에 서로 다른 파일 버전이 섞이지 않도록 수정했습니다. 로컬 벡터 원본 묶음은 스토어당 합계 2 GiB까지 지원하며 초과 시 거부합니다.

- GeoPackage의 기본키 노출 설정을 반영하여 숨긴 키가 일반 속성에 나타나지 않도록 수정했습니다. 피처 ID 조회는 유지됩니다.

- 원격 COG는 강한 ETag가 있는 원본만 읽고 원본 변경·잘못된 범위 응답을 차단합니다. 메타데이터와 데이터의 원본 버전을 고정하고 읽는 중 취소를 지원합니다.

- GeoTIFF PixelIsPoint 데이터의 지도 위치와 클릭 조회 값을 반 픽셀 지리참조에 맞게 수정했습니다.

- PostGIS 연결·인증 대기와 연결 중 요청 취소 처리를 개선하고, DB 재시작 후 스키마 타입 정보를 유지합니다. 프로세스 전용 CA 파일로 인증서 교체를 지원합니다.

## What's new [en]

- GeoPackage WFS primary-key declarations now match GeoServer, including optional fields and explicit NOT NULL constraints. Feature IDs and database constraints are preserved.

- Shapefile and GeoPackage reads now keep a consistent file version and block stale-schema requests when source or sidecar files change. Local vector source bundles are limited to 2 GiB per store; larger bundles are rejected.

- GeoPackage now honors primary key visibility, keeping hidden keys out of feature attributes while preserving feature ID queries.

- Remote COG reads require a strong ETag and reject changed sources or invalid byte ranges. Metadata and data stay bound to one source version, with cancellation during reads.

- Corrected map positioning and click query values for GeoTIFF PixelIsPoint data using half-pixel georeferencing.

- Improved PostGIS connection and authentication deadlines, cancellation while connecting, and schema type metadata after database restarts. A process-local CA file supports certificate rotation.

## What's new [ja]

- GeoPackage の WFS 主キー宣言を、任意フィールドと明示的な NOT NULL 制約を含め GeoServer に合わせました。フィーチャ ID と DB 制約は保持されます。

- Shapefile・GeoPackage の読み取りでファイルの版を統一し、原本や補助ファイルが変わった場合は古いスキーマでの要求を拒否するよう修正しました。 ローカルベクターの原本一式はストアごとに合計 2 GiB まで対応し、超過する場合は拒否します。

- GeoPackageの主キー公開設定を反映し、非公開のキーが属性に表示されないよう修正しました。フィーチャIDによる照会は維持されます。

- リモートCOGの読み取りには強いETagが必要です。元データの変更や不正なバイト範囲応答を拒否し、メタデータとデータを同じ版に固定して読み取り中のキャンセルに対応します。

- GeoTIFF PixelIsPointデータの地図位置とクリック照会値を、半ピクセルの地理参照に合わせて修正しました。

- PostGISの接続・認証の待機制限と接続中のキャンセルを改善し、DB再起動後もスキーマ型情報を保持します。プロセス専用CAファイルによる証明書更新をサポートします。

## What's new [zh]

- GeoPackage 的 WFS 主键声明现与 GeoServer 一致，包括可选字段及显式 NOT NULL 约束。要素 ID 和原始数据库约束保持不变。

- Shapefile 和 GeoPackage 读取现在保持一致的文件版本；源文件或辅助文件发生变化时，将阻止使用旧模式的请求。 每个存储的本地矢量源文件集合最多为 2 GiB，超出时将拒绝加载。

- GeoPackage 现在遵循主键显示设置，隐藏的键不再出现在要素属性中，同时保留要素 ID 查询。

- 远程 COG 读取需要强 ETag，并拒绝已更改的源或无效的字节范围响应。元数据与数据绑定到同一源版本，支持读取期间取消。

- 修正 GeoTIFF PixelIsPoint 数据的半像素地理配准，使地图位置和点击查询值正确。

- 改进 PostGIS 连接和认证超时及连接期间的取消处理，数据库重启后保留模式类型信息。支持使用进程专用 CA 文件轮换证书。

## What's new [zh-hant]

- GeoPackage 的 WFS 主鍵宣告現與 GeoServer 一致，包括選填欄位及明確的 NOT NULL 約束。圖徵 ID 與原始資料庫約束保持不變。

- Shapefile 與 GeoPackage 讀取現在維持一致的檔案版本；來源或輔助檔案變更時，會阻擋使用舊結構的請求。 每個存放區的本機向量來源檔案集合最多為 2 GiB，超出時會拒絕載入。

- GeoPackage 現在遵循主鍵顯示設定，隱藏的鍵不再出現在圖徵屬性中，同時保留圖徵 ID 查詢。

- 遠端 COG 讀取需要強 ETag，並拒絕已變更的來源或無效的位元組範圍回應。中繼資料與資料綁定至同一來源版本，支援讀取期間取消。

- 修正 GeoTIFF PixelIsPoint 資料的半像素地理定位，讓地圖位置與點選查詢值正確。

- 改善 PostGIS 連線與驗證逾時及連線期間的取消處理，資料庫重新啟動後保留結構型別資訊。支援使用程序專用 CA 檔案輪替憑證。

## What's new [de]

- GeoPackage-WFS-Primärschlüssel entsprechen jetzt GeoServer, einschließlich optionaler Felder und expliziter NOT NULL-Bedingungen. Feature-IDs und Datenbankbedingungen bleiben erhalten.

- Shapefile- und GeoPackage-Abfragen verwenden jetzt eine einheitliche Dateiversion und blockieren Anfragen mit veraltetem Schema, wenn sich Quell- oder Begleitdateien ändern. Lokale Vektorquelldateien sind pro Datenspeicher auf insgesamt 2 GiB begrenzt; größere Dateisätze werden abgelehnt.

- GeoPackage berücksichtigt jetzt die Sichtbarkeit von Primärschlüsseln. Verborgene Schlüssel erscheinen nicht in Attributen; Abfragen nach Feature-ID bleiben erhalten.

- Remote-COG-Lesezugriffe erfordern einen starken ETag und weisen geänderte Quellen oder ungültige Bytebereiche zurück. Metadaten und Daten bleiben an dieselbe Quellversion gebunden; laufende Lesevorgänge lassen sich abbrechen.

- Kartenposition und Klickabfragen für GeoTIFF-PixelIsPoint-Daten berücksichtigen jetzt die Georeferenzierung um einen halben Pixel.

- Verbesserte Zeitlimits und Abbruchbehandlung bei PostGIS-Verbindungen und Anmeldung; Schematypen bleiben nach Datenbankneustarts verfügbar. Eine prozesslokale CA-Datei unterstützt den Zertifikatswechsel.

## What's new [fr]

- Les déclarations WFS des clés primaires GeoPackage suivent désormais GeoServer, y compris les champs facultatifs et les contraintes NOT NULL explicites. Identifiants et contraintes sont conservés.

- Les lectures Shapefile et GeoPackage conservent une version cohérente des fichiers et bloquent les requêtes sur un schéma périmé lorsque la source ou ses fichiers annexes changent. Les ensembles de sources vectorielles locales sont limités à 2 Gio par entrepôt ; les ensembles plus volumineux sont refusés.

- GeoPackage respecte désormais la visibilité des clés primaires : les clés masquées sont exclues des attributs, tout en préservant les requêtes par identifiant d’entité.

- La lecture de COG distant exige un ETag fort et rejette les sources modifiées ou les plages d’octets invalides. Métadonnées et données restent liées à la même version, avec annulation pendant la lecture.

- Correction du positionnement et des valeurs interrogées par clic pour les données GeoTIFF PixelIsPoint avec géoréférencement au demi-pixel.

- Amélioration des délais de connexion et d’authentification PostGIS et de leur annulation ; les types du schéma restent disponibles après redémarrage. Un fichier CA propre au processus permet la rotation des certificats.

## What's new [es]

- Las declaraciones WFS de claves primarias GeoPackage coinciden con GeoServer, incluidos campos opcionales y restricciones NOT NULL explícitas. Se conservan los ID y las restricciones originales.

- Las lecturas Shapefile y GeoPackage mantienen una versión coherente de los archivos y bloquean solicitudes con esquemas obsoletos cuando cambian los archivos originales o auxiliares. Los conjuntos de archivos vectoriales locales se limitan a 2 GiB por almacén; los de mayor tamaño se rechazan.

- GeoPackage respeta ahora la visibilidad de las claves primarias: las claves ocultas no aparecen en los atributos y se conservan las consultas por ID de entidad.

- La lectura de COG remotos requiere un ETag fuerte y rechaza fuentes modificadas o rangos de bytes no válidos. Los metadatos y datos quedan vinculados a la misma versión y se puede cancelar la lectura en curso.

- Corregidas la posición del mapa y las consultas por clic de datos GeoTIFF PixelIsPoint con georreferenciación de medio píxel.

- Mejorados los plazos de conexión y autenticación PostGIS y la cancelación durante la conexión. Se conservan los tipos del esquema tras reiniciar la base de datos y se admite rotar certificados con un archivo CA del proceso.

## What's new [pt]

- As declarações WFS de chaves primárias GeoPackage correspondem ao GeoServer, incluindo campos opcionais e restrições NOT NULL explícitas. IDs e restrições originais são preservados.

- As leituras de Shapefile e GeoPackage mantêm uma versão consistente dos arquivos e bloqueiam solicitações com esquema desatualizado quando a origem ou os arquivos auxiliares mudam. Os conjuntos de arquivos vetoriais locais têm limite de 2 GiB por armazenamento; conjuntos maiores são recusados.

- O GeoPackage agora respeita a visibilidade das chaves primárias: chaves ocultas não aparecem nos atributos, mantendo as consultas por ID de feição.

- A leitura de COG remoto exige um ETag forte e rejeita fontes alteradas ou intervalos de bytes inválidos. Metadados e dados ficam vinculados à mesma versão, com cancelamento durante a leitura.

- Corrigidos o posicionamento no mapa e os valores consultados por clique em dados GeoTIFF PixelIsPoint com georreferenciamento de meio pixel.

- Melhorados os limites de conexão e autenticação PostGIS e o cancelamento durante a conexão. Os tipos do esquema são preservados após reiniciar o banco, com rotação de certificados por arquivo CA do processo.

## What's new [it]

- Le dichiarazioni WFS delle chiavi primarie GeoPackage corrispondono a GeoServer, inclusi campi opzionali e vincoli NOT NULL espliciti. ID e vincoli originali sono mantenuti.

- Le letture Shapefile e GeoPackage mantengono una versione coerente dei file e bloccano le richieste con schema obsoleto quando cambiano i file di origine o ausiliari. I file sorgente vettoriali locali sono limitati a 2 GiB complessivi per archivio; gli insiemi più grandi vengono rifiutati.

- GeoPackage rispetta ora la visibilità delle chiavi primarie: le chiavi nascoste sono escluse dagli attributi, mantenendo le query per ID delle feature.

- La lettura di COG remoti richiede un ETag forte e rifiuta sorgenti modificate o intervalli di byte non validi. Metadati e dati restano associati alla stessa versione, con annullamento durante la lettura.

- Corretti la posizione sulla mappa e i valori delle interrogazioni con clic per i dati GeoTIFF PixelIsPoint con georeferenziazione di mezzo pixel.

- Migliorati i limiti di connessione e autenticazione PostGIS e l’annullamento durante la connessione. I tipi dello schema restano disponibili dopo il riavvio del database; un file CA del processo consente la rotazione dei certificati.

## What's new [nl]

- WFS-primaire-sleuteldefinities voor GeoPackage volgen nu GeoServer, inclusief optionele velden en expliciete NOT NULL-beperkingen. Feature-ID’s en databasebeperkingen blijven behouden.

- Shapefile- en GeoPackage-leesacties gebruiken nu een consistente bestandsversie en blokkeren verzoeken met een verouderd schema wanneer bron- of hulpbestanden veranderen. Lokale vectorbronbestanden zijn per opslag beperkt tot in totaal 2 GiB; grotere verzamelingen worden geweigerd.

- GeoPackage houdt nu rekening met de zichtbaarheid van primaire sleutels. Verborgen sleutels verschijnen niet als attributen; opvragen via feature-ID blijft mogelijk.

- Het lezen van externe COG vereist een sterke ETag en weigert gewijzigde bronnen of ongeldige bytebereiken. Metadata en gegevens blijven aan dezelfde bronversie gekoppeld; lezen kan tussentijds worden geannuleerd.

- Kaartposities en klikresultaten voor GeoTIFF PixelIsPoint gebruiken nu de juiste georeferentie met een halve pixel.

- Verbeterde termijnen voor PostGIS-verbindingen en authenticatie en annulering tijdens het verbinden. Schematypen blijven na databaseherstarts beschikbaar; een CA-bestand per proces ondersteunt certificaatrotatie.

## What's new [sv]

- WFS-deklarationer av GeoPackage-primärnycklar följer nu GeoServer, inklusive valfria fält och uttryckliga NOT NULL-begränsningar. Objekt-ID:n och databasbegränsningar bevaras.

- Läsning av Shapefile och GeoPackage använder nu en konsekvent filversion och blockerar förfrågningar med gamla scheman när käll- eller sidofiler ändras. Lokala vektorkällor är begränsade till totalt 2 GiB per datalager; större samlingar avvisas.

- GeoPackage följer nu inställningen för primärnycklars synlighet. Dolda nycklar visas inte som attribut, medan frågor via objekt-ID fungerar som tidigare.

- Läsning av fjärr-COG kräver en stark ETag och avvisar ändrade källor eller ogiltiga byteintervall. Metadata och data binds till samma källversion, och pågående läsning kan avbrytas.

- Kartposition och klickfrågevärden för GeoTIFF PixelIsPoint har korrigerats med georeferering på en halv pixel.

- Förbättrade tidsgränser för PostGIS-anslutning och autentisering samt avbrott under anslutning. Schematyper bevaras efter databasomstart; en processlokal CA-fil stöder certifikatbyte.

## What's new [da]

- WFS-angivelser af GeoPackage-primærnøgler følger nu GeoServer, inklusive valgfrie felter og udtrykkelige NOT NULL-begrænsninger. Objekt-id’er og databasebegrænsninger bevares.

- Læsning af Shapefile og GeoPackage bruger nu en ensartet filversion og blokerer anmodninger med forældet skema, når kilde- eller hjælpefiler ændres. Lokale vektorkilder er begrænset til i alt 2 GiB pr. datalager; større samlinger afvises.

- GeoPackage følger nu indstillingen for primærnøglers synlighed. Skjulte nøgler vises ikke som attributter, mens forespørgsler via objekt-ID bevares.

- Læsning af ekstern COG kræver en stærk ETag og afviser ændrede kilder eller ugyldige byteintervaller. Metadata og data bindes til samme kildeversion, og læsningen kan afbrydes undervejs.

- Kortplacering og klikforespørgsler for GeoTIFF PixelIsPoint er rettet med georeferering på en halv pixel.

- Forbedrede tidsgrænser for PostGIS-forbindelse og godkendelse samt annullering under forbindelsen. Skematyper bevares efter databasegenstart; en processpecifik CA-fil understøtter certifikatskift.

## What's new [fi]

- GeoPackage-pääavainten WFS-määritykset vastaavat nyt GeoServeriä, myös valinnaisten kenttien ja nimenomaisten NOT NULL -rajoitteiden osalta. Kohdetunnukset ja tietokantarajoitteet säilyvät.

- Shapefile- ja GeoPackage-luku käyttää nyt yhtenäistä tiedostoversiota ja estää vanhentuneen skeeman pyynnöt, kun lähde- tai aputiedostot muuttuvat. Paikallisten vektorilähteiden yhteiskoko on enintään 2 GiB tietovarastoa kohden; suuremmat aineistot hylätään.

- GeoPackage noudattaa nyt pääavainten näkyvyysasetusta. Piilotetut avaimet eivät näy ominaisuustietoina, mutta kohdetunnuksiin perustuvat kyselyt säilyvät.

- Etä-COG:n lukeminen edellyttää vahvaa ETag-tunnistetta ja hylkää muuttuneet lähteet tai virheelliset tavuvälit. Metatiedot ja data sidotaan samaan lähdeversioon, ja lukemisen voi keskeyttää.

- GeoTIFF PixelIsPoint -aineiston karttasijainti ja napsautuskyselyjen arvot on korjattu puolen pikselin georeferoinnilla.

- Parannettu PostGIS-yhteyden ja tunnistautumisen aikarajoja sekä yhdistämisen peruutusta. Skeeman tyyppitiedot säilyvät tietokannan käynnistyessä uudelleen; prosessikohtainen CA-tiedosto tukee varmenteiden vaihtoa.

## What's new [nb]

- WFS-deklarasjoner av GeoPackage-primærnøkler følger nå GeoServer, inkludert valgfrie felt og uttrykkelige NOT NULL-begrensninger. Objekt-ID-er og databasebegrensninger beholdes.

- Lesing av Shapefile og GeoPackage bruker nå en konsekvent filversjon og blokkerer forespørsler med gammelt skjema når kilde- eller hjelpefiler endres. Lokale vektorkilder er begrenset til totalt 2 GiB per datalager; større samlinger avvises.

- GeoPackage følger nå innstillingen for primærnøklers synlighet. Skjulte nøkler vises ikke som attributter, mens spørringer med objekt-ID beholdes.

- Lesing av ekstern COG krever en sterk ETag og avviser endrede kilder eller ugyldige byteområder. Metadata og data bindes til samme kildeversjon, og pågående lesing kan avbrytes.

- Kartplassering og klikkoppslag for GeoTIFF PixelIsPoint er rettet med georeferering på en halv piksel.

- Forbedrede tidsgrenser for PostGIS-tilkobling og autentisering og avbrudd under tilkobling. Skjematyper bevares etter omstart av databasen; en prosesslokal CA-fil støtter sertifikatbytte.

## What's new [pl]

- Deklaracje WFS kluczy głównych GeoPackage odpowiadają GeoServer, w tym pola opcjonalne i jawne ograniczenia NOT NULL. Identyfikatory i ograniczenia bazy pozostają zachowane.

- Odczyt Shapefile i GeoPackage zachowuje teraz spójną wersję plików i blokuje żądania ze starym schematem po zmianie plików źródłowych lub pomocniczych. Lokalne zestawy źródeł wektorowych są ograniczone do 2 GiB na magazyn; większe zestawy są odrzucane.

- GeoPackage uwzględnia teraz widoczność kluczy głównych: ukryte klucze nie pojawiają się w atrybutach, a zapytania według identyfikatora obiektu nadal działają.

- Odczyt zdalnych COG wymaga silnego ETag i odrzuca zmienione źródła lub nieprawidłowe zakresy bajtów. Metadane i dane pozostają związane z tą samą wersją źródła, a odczyt można anulować w trakcie.

- Poprawiono położenie mapy i wartości zapytań po kliknięciu dla danych GeoTIFF PixelIsPoint, uwzględniając georeferencję o pół piksela.

- Ulepszono limity czasu połączenia i uwierzytelniania PostGIS oraz anulowanie podczas łączenia. Typy schematu są zachowywane po restarcie bazy; plik CA procesu umożliwia wymianę certyfikatów.

## What's new [cs]

- Deklarace primárních klíčů GeoPackage ve WFS odpovídají GeoServeru včetně volitelných polí a explicitních omezení NOT NULL. ID prvků a databázová omezení zůstávají zachována.

- Čtení Shapefile a GeoPackage nyní zachovává konzistentní verzi souborů a při změně zdrojových či doprovodných souborů blokuje požadavky se zastaralým schématem. Místní sady vektorových zdrojů jsou omezeny na 2 GiB na úložiště; větší sady jsou odmítnuty.

- GeoPackage nyní respektuje viditelnost primárních klíčů: skryté klíče se nezobrazují jako atributy a dotazy podle ID prvku zůstávají zachovány.

- Čtení vzdálených COG vyžaduje silný ETag a odmítá změněné zdroje nebo neplatné rozsahy bajtů. Metadata i data jsou vázána na stejnou verzi zdroje a probíhající čtení lze zrušit.

- Opraveno umístění mapy a hodnoty dotazů po kliknutí pro data GeoTIFF PixelIsPoint pomocí georeference o půl pixelu.

- Vylepšeny časové limity připojení a ověřování PostGIS a rušení během připojování. Typy schématu zůstávají dostupné po restartu databáze; soubor CA procesu podporuje výměnu certifikátů.

## What's new [hu]

- A GeoPackage elsődleges kulcsok WFS-deklarációi most a GeoServert követik, az opcionális mezőket és az explicit NOT NULL korlátozásokat is beleértve. Az azonosítók és adatbázis-korlátozások megmaradnak.

- A Shapefile és GeoPackage olvasása most egységes fájlverziót használ, és a forrás- vagy kísérőfájlok változásakor blokkolja az elavult sémájú kéréseket. A helyi vektoros forrásfájlok mérete adattáranként összesen legfeljebb 2 GiB lehet; a nagyobb készleteket a rendszer elutasítja.

- A GeoPackage most figyelembe veszi az elsődleges kulcsok láthatóságát: a rejtett kulcsok nem jelennek meg attribútumként, az elemazonosító szerinti lekérdezések pedig megmaradnak.

- A távoli COG olvasásához erős ETag szükséges; a megváltozott források és az érvénytelen bájttartományok elutasításra kerülnek. A metaadatok és az adatok ugyanahhoz a forrásverzióhoz kötődnek, az olvasás közben megszakítható.

- Javítottuk a GeoTIFF PixelIsPoint adatok térképi helyzetét és kattintásos lekérdezési értékeit a félpixeles georeferencia alapján.

- Javultak a PostGIS kapcsolódási és hitelesítési időkorlátai és a kapcsolódás megszakítása. Az adatbázis újraindítása után megmaradnak a séma típusadatai; folyamatonkénti CA-fájl támogatja a tanúsítványcserét.

## What's new [ro]

- Declarațiile WFS ale cheilor primare GeoPackage corespund acum GeoServer, inclusiv câmpurile opționale și constrângerile NOT NULL explicite. ID-urile și constrângerile originale sunt păstrate.

- Citirea Shapefile și GeoPackage păstrează acum o versiune coerentă a fișierelor și blochează cererile cu schemă învechită când se modifică sursa sau fișierele auxiliare. Seturile de surse vectoriale locale sunt limitate la 2 GiB per depozit; seturile mai mari sunt respinse.

- GeoPackage respectă acum vizibilitatea cheilor primare: cheile ascunse nu apar în atribute, iar interogările după ID-ul entității sunt păstrate.

- Citirea COG la distanță necesită un ETag puternic și respinge sursele modificate sau intervalele de octeți nevalide. Metadatele și datele rămân legate de aceeași versiune a sursei, iar citirea poate fi anulată în curs.

- Am corectat poziționarea pe hartă și valorile interogate prin clic pentru datele GeoTIFF PixelIsPoint folosind georeferențierea de jumătate de pixel.

- Limite de timp și anulare îmbunătățite pentru conectarea și autentificarea PostGIS. Tipurile schemei se păstrează după repornirea bazei, iar un fișier CA al procesului permite rotația certificatelor.

## What's new [el]

- Οι δηλώσεις WFS πρωτευόντων κλειδιών GeoPackage συμφωνούν πλέον με το GeoServer, μαζί με τα προαιρετικά πεδία και τους ρητούς περιορισμούς NOT NULL. Τα ID και οι περιορισμοί βάσης διατηρούνται.

- Η ανάγνωση Shapefile και GeoPackage διατηρεί πλέον συνεπή έκδοση αρχείων και αποκλείει αιτήματα με παλιό σχήμα όταν αλλάζουν τα αρχεία πηγής ή τα συνοδευτικά αρχεία. Τα σύνολα τοπικών διανυσματικών πηγών περιορίζονται σε 2 GiB ανά χώρο αποθήκευσης· τα μεγαλύτερα σύνολα απορρίπτονται.

- Το GeoPackage τηρεί πλέον τη ρύθμιση ορατότητας των πρωτευόντων κλειδιών: τα κρυφά κλειδιά δεν εμφανίζονται ως ιδιότητες, ενώ διατηρούνται τα ερωτήματα με αναγνωριστικό στοιχείου.

- Η ανάγνωση απομακρυσμένου COG απαιτεί ισχυρό ETag και απορρίπτει αλλαγμένες πηγές ή μη έγκυρα εύρη byte. Τα μεταδεδομένα και τα δεδομένα συνδέονται με την ίδια έκδοση πηγής και η ανάγνωση μπορεί να ακυρωθεί.

- Διορθώθηκαν η θέση στον χάρτη και οι τιμές αναζήτησης με κλικ για δεδομένα GeoTIFF PixelIsPoint με γεωαναφορά μισού εικονοστοιχείου.

- Βελτιώθηκαν τα χρονικά όρια σύνδεσης και ελέγχου ταυτότητας PostGIS και η ακύρωση κατά τη σύνδεση. Οι τύποι σχήματος διατηρούνται μετά την επανεκκίνηση της βάσης και υποστηρίζεται εναλλαγή πιστοποιητικών με αρχείο CA της διεργασίας.

## What's new [ru]

- Декларации первичных ключей GeoPackage в WFS согласованы с GeoServer, включая необязательные поля и явные ограничения NOT NULL. ID объектов и ограничения БД сохранены.

- Чтение Shapefile и GeoPackage теперь использует согласованную версию файлов и блокирует запросы с устаревшей схемой при изменении исходных или вспомогательных файлов. Локальные наборы векторных исходных файлов ограничены 2 ГиБ на хранилище; более крупные наборы отклоняются.

- GeoPackage теперь учитывает видимость первичных ключей: скрытые ключи не попадают в атрибуты, а запросы по идентификатору объекта сохраняются.

- Для чтения удалённого COG требуется сильный ETag; изменённые источники и неверные диапазоны байтов отклоняются. Метаданные и данные привязаны к одной версии источника, чтение можно отменить в процессе.

- Исправлены положение на карте и значения запросов по щелчку для данных GeoTIFF PixelIsPoint с учётом геопривязки на половину пикселя.

- Улучшены ограничения времени подключения и аутентификации PostGIS и отмена при подключении. Типы схемы сохраняются после перезапуска БД; файл CA процесса поддерживает смену сертификатов.

## What's new [tr]

- GeoPackage WFS birincil anahtar bildirimleri, isteğe bağlı alanlar ve açık NOT NULL kısıtlamaları dahil GeoServer ile eşleştirildi. Öğe kimlikleri ve veritabanı kısıtlamaları korundu.

- Shapefile ve GeoPackage okumaları artık tutarlı bir dosya sürümü kullanır ve kaynak veya yardımcı dosyalar değiştiğinde eski şemalı istekleri engeller. Yerel vektör kaynak dosyaları depo başına toplam 2 GiB ile sınırlıdır; daha büyük kümeler reddedilir.

- GeoPackage artık birincil anahtar görünürlüğünü dikkate alır: gizli anahtarlar özniteliklerde görünmez, detay kimliğiyle sorgulama korunur.

- Uzak COG okumaları güçlü bir ETag gerektirir; değişen kaynaklar veya geçersiz bayt aralıkları reddedilir. Meta veriler ve veriler aynı kaynak sürümüne bağlı kalır ve okuma sırasında iptal desteklenir.

- GeoTIFF PixelIsPoint verilerinin harita konumu ve tıklama sorgusu değerleri, yarım piksel coğrafi referansına göre düzeltildi.

- PostGIS bağlantı ve kimlik doğrulama zaman sınırları ile bağlantı sırasında iptal iyileştirildi. Veritabanı yeniden başlatıldığında şema türleri korunur; sürece özel CA dosyası sertifika değişimini destekler.

## What's new [uk]

- Декларації первинних ключів GeoPackage у WFS узгоджено з GeoServer, включно з необов’язковими полями та явними обмеженнями NOT NULL. ID об’єктів і обмеження БД збережено.

- Читання Shapefile і GeoPackage тепер використовує узгоджену версію файлів і блокує запити із застарілою схемою після зміни вихідних або допоміжних файлів. Локальні набори векторних вихідних файлів обмежені 2 ГіБ на сховище; більші набори відхиляються.

- GeoPackage тепер враховує видимість первинних ключів: приховані ключі не потрапляють до атрибутів, а запити за ідентифікатором об’єкта збережено.

- Для читання віддаленого COG потрібен сильний ETag; змінені джерела та неправильні діапазони байтів відхиляються. Метадані й дані прив’язані до однієї версії джерела, читання можна скасувати під час виконання.

- Виправлено положення на карті та значення запитів за клацанням для даних GeoTIFF PixelIsPoint з урахуванням геоприв’язки на половину пікселя.

- Поліпшено обмеження часу підключення й автентифікації PostGIS та скасування під час підключення. Типи схеми зберігаються після перезапуску БД; файл CA процесу підтримує зміну сертифікатів.

## What's new [id]

- Deklarasi kunci utama GeoPackage WFS kini sesuai GeoServer, termasuk bidang opsional dan batasan NOT NULL eksplisit. ID fitur dan batasan basis data tetap terjaga.

- Pembacaan Shapefile dan GeoPackage kini mempertahankan versi berkas yang konsisten dan memblokir permintaan dengan skema lama saat berkas sumber atau pendamping berubah. Kumpulan sumber vektor lokal dibatasi 2 GiB per penyimpanan; kumpulan yang lebih besar ditolak.

- GeoPackage kini mengikuti pengaturan visibilitas kunci utama: kunci tersembunyi tidak muncul pada atribut, sementara kueri berdasarkan ID fitur tetap tersedia.

- Pembacaan COG jarak jauh memerlukan ETag kuat dan menolak sumber yang berubah atau rentang byte yang tidak valid. Metadata dan data terikat pada versi sumber yang sama, dan pembacaan dapat dibatalkan saat berlangsung.

- Memperbaiki posisi peta dan nilai kueri klik data GeoTIFF PixelIsPoint dengan georeferensi setengah piksel.

- Batas waktu koneksi dan autentikasi PostGIS serta pembatalan saat menghubungkan ditingkatkan. Jenis skema dipertahankan setelah basis data dimulai ulang; berkas CA khusus proses mendukung rotasi sertifikat.

## What's new [vi]

- Khai báo khóa chính GeoPackage trong WFS nay khớp GeoServer, gồm trường tùy chọn và ràng buộc NOT NULL tường minh. ID đối tượng và ràng buộc dữ liệu được giữ nguyên.

- Việc đọc Shapefile và GeoPackage giờ giữ phiên bản tệp nhất quán và chặn yêu cầu dùng lược đồ cũ khi tệp nguồn hoặc tệp phụ thay đổi. Tổng bộ tệp nguồn vectơ cục bộ bị giới hạn ở 2 GiB cho mỗi kho; bộ lớn hơn sẽ bị từ chối.

- GeoPackage hiện tuân theo thiết lập hiển thị khóa chính: khóa ẩn không xuất hiện trong thuộc tính, đồng thời giữ nguyên truy vấn theo ID đối tượng.

- Đọc COG từ xa yêu cầu ETag mạnh và từ chối nguồn đã thay đổi hoặc phạm vi byte không hợp lệ. Siêu dữ liệu và dữ liệu được gắn với cùng một phiên bản nguồn, hỗ trợ hủy trong khi đọc.

- Đã sửa vị trí trên bản đồ và giá trị truy vấn khi nhấp cho dữ liệu GeoTIFF PixelIsPoint theo tham chiếu địa lý nửa pixel.

- Cải thiện thời hạn kết nối, xác thực PostGIS và hủy khi đang kết nối. Giữ thông tin kiểu lược đồ sau khi khởi động lại cơ sở dữ liệu; tệp CA riêng của tiến trình hỗ trợ luân chuyển chứng chỉ.
