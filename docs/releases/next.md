# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- WFS DescribeFeatureType 요청의 NAMESPACES 에 워크스페이스 접두어를 다른 주소로 적어도, GeoServer 처럼 그 워크스페이스의 스키마를 돌려줍니다(전에는 오류).
- 서버를 여러 대로 묶어 쓸 때 로그인 실패 횟수와 잠금을 모든 서버가 함께 셉니다. 서버마다 따로 세던 때처럼 서버 수만큼 더 시도할 수 없습니다.
- CSW 검색에서 범위 사각형(BBOX) 말고도 겹침 · 떨어짐 · 안에 있음 · 포함 · 거리 이내 · 거리 밖 조건으로 레이어를 찾을 수 있습니다.
- CQL 필터(WFS 의 CQL_FILTER 등)에서 DWITHIN · BEYOND 로 도형에서 일정 거리 이내 · 밖의 피처를 찾을 수 있습니다.
- CSW 레코드에 등록일과 작성자가 나옵니다. 등록일 · 작성자로 검색 · 정렬할 수 있습니다(이번 판부터 추가한 레이어부터 등록일이 기록됨).
- 앱 아이콘과 로고를 새 디자인으로 바꿨습니다. 제품마다 고유한 색으로 구분됩니다.

## What's new [en]

- WFS DescribeFeatureType now returns the workspace schema, as GeoServer does, even when NAMESPACES binds the workspace prefix to a different URI (this used to fail).
- In a cluster, all servers now share the count of failed sign-ins and the lockout, so attempts no longer multiply with the number of servers.
- CSW searches can now find layers with Intersects, Disjoint, Within, Contains, DWithin and Beyond conditions, not only a bounding box.
- CQL filters (such as WFS CQL_FILTER) now accept DWITHIN and BEYOND to find features within or beyond a distance of a geometry.
- CSW records now include the creation date and creator, and you can search and sort by them (creation dates are recorded for layers added from this version on).
- New app icon and logo design. Each product now has its own colour.

## What's new [ja]

- WFS DescribeFeatureType で NAMESPACES がワークスペースの接頭辞を別の URI に割り当てていても、GeoServer と同じくそのワークスペースのスキーマを返すようになりました（以前はエラー）。
- クラスターでは、ログイン失敗回数とロックをすべてのサーバーで共有するようになり、サーバー数に応じて試行回数が増えなくなりました。
- CSW 検索で、範囲矩形 (BBOX) だけでなく Intersects・Disjoint・Within・Contains・DWithin・Beyond 条件でレイヤーを探せるようになりました。
- CQL フィルター (WFS の CQL_FILTER など) で DWITHIN・BEYOND を使い、図形から一定距離以内・以遠の地物を探せるようになりました。
- CSW レコードに登録日と作成者が表示され、それらで検索・並べ替えできます(登録日はこの版以降に追加したレイヤーから記録)。
- アプリのアイコンとロゴを新しいデザインに変更しました。製品ごとに固有の色で区別できます。

## What's new [zh]

- WFS DescribeFeatureType 中即使 NAMESPACES 将工作区前缀绑定到其他 URI，也会像 GeoServer 一样返回该工作区的模式（以前会报错）。
- 在集群中，所有服务器现在共享登录失败次数和锁定，尝试次数不再随服务器数量成倍增加。
- CSW 搜索现在除了范围框 (BBOX) 外，还可以使用 Intersects、Disjoint、Within、Contains、DWithin 和 Beyond 条件查找图层。
- CQL 过滤器（如 WFS 的 CQL_FILTER）现在支持 DWITHIN 和 BEYOND，可查找距某几何图形一定距离以内或以外的要素。
- CSW 记录现在包含创建日期和创建者，并可按其搜索和排序（创建日期从此版本起添加的图层开始记录）。
- 应用图标和标志已更换为新设计,每个产品都有自己的颜色。

## What's new [zh-hant]

- WFS DescribeFeatureType 中即使 NAMESPACES 將工作區前綴繫結到其他 URI，也會像 GeoServer 一樣傳回該工作區的結構描述（以前會出錯）。
- 在叢集中，所有伺服器現在共享登入失敗次數與鎖定，嘗試次數不再隨伺服器數量倍增。
- CSW 搜尋現在除了範圍框 (BBOX) 外，也能以 Intersects、Disjoint、Within、Contains、DWithin 與 Beyond 條件尋找圖層。
- CQL 篩選器（如 WFS 的 CQL_FILTER）現在支援 DWITHIN 與 BEYOND，可尋找距某幾何圖形一定距離以內或以外的圖徵。
- CSW 記錄現在包含建立日期與建立者，並可依其搜尋與排序（建立日期自此版本起新增的圖層開始記錄）。
- 應用程式圖示和標誌已換成新設計,每個產品都有自己的顏色。

## What's new [de]

- WFS DescribeFeatureType liefert jetzt wie GeoServer das Schema des Arbeitsbereichs, auch wenn NAMESPACES dessen Präfix an eine andere URI bindet (bisher ein Fehler).
- Im Cluster zählen jetzt alle Server fehlgeschlagene Anmeldungen und die Sperre gemeinsam, sodass sich Versuche nicht mehr mit der Serverzahl vervielfachen.
- CSW-Suchen finden Layer jetzt nicht nur per Begrenzungsrahmen, sondern auch mit Intersects, Disjoint, Within, Contains, DWithin und Beyond.
- CQL-Filter (etwa WFS CQL_FILTER) akzeptieren jetzt DWITHIN und BEYOND, um Features innerhalb oder außerhalb eines Abstands zu einer Geometrie zu finden.
- CSW-Datensätze enthalten jetzt Erstellungsdatum und Ersteller; danach kann gesucht und sortiert werden (Erstellungsdaten werden ab dieser Version für neue Layer erfasst).
- Neues Design für App-Symbol und Logo. Jedes Produkt hat jetzt eine eigene Farbe.

## What's new [fr]

- WFS DescribeFeatureType renvoie désormais, comme GeoServer, le schéma de l’espace de travail même si NAMESPACES lie son préfixe à une autre URI (auparavant une erreur).
- En grappe, tous les serveurs partagent désormais le nombre d’échecs de connexion et le verrouillage : les tentatives ne se multiplient plus avec le nombre de serveurs.
- Les recherches CSW trouvent désormais les couches avec Intersects, Disjoint, Within, Contains, DWithin et Beyond, pas seulement avec une emprise.
- Les filtres CQL (comme CQL_FILTER en WFS) acceptent désormais DWITHIN et BEYOND pour trouver les entités à moins ou à plus d’une distance d’une géométrie.
- Les fiches CSW indiquent désormais la date de création et le créateur, utilisables pour la recherche et le tri (date enregistrée pour les couches ajoutées à partir de cette version).
- Nouveau design de l'icône et du logo de l'application. Chaque produit a désormais sa propre couleur.

## What's new [es]

- WFS DescribeFeatureType ahora devuelve el esquema del espacio de trabajo, como GeoServer, aunque NAMESPACES vincule su prefijo a otra URI (antes fallaba).
- En un clúster, todos los servidores comparten ahora los intentos de inicio de sesión fallidos y el bloqueo, por lo que los intentos ya no se multiplican por el número de servidores.
- Las búsquedas CSW ahora encuentran capas con Intersects, Disjoint, Within, Contains, DWithin y Beyond, no solo con un rectángulo envolvente.
- Los filtros CQL (como CQL_FILTER de WFS) ahora aceptan DWITHIN y BEYOND para encontrar entidades dentro o más allá de una distancia de una geometría.
- Los registros CSW incluyen ahora la fecha de creación y el creador, y se puede buscar y ordenar por ellos (la fecha se registra para las capas añadidas desde esta versión).
- Nuevo diseño del icono y el logotipo de la aplicación. Cada producto tiene ahora su propio color.

## What's new [pt]

- O WFS DescribeFeatureType agora retorna o esquema do espaço de trabalho, como o GeoServer, mesmo quando NAMESPACES associa o prefixo a outra URI (antes falhava).
- Em um cluster, todos os servidores agora compartilham as falhas de login e o bloqueio, então as tentativas não se multiplicam mais pelo número de servidores.
- As pesquisas CSW agora encontram camadas com Intersects, Disjoint, Within, Contains, DWithin e Beyond, não só com um retângulo envolvente.
- Os filtros CQL (como o CQL_FILTER do WFS) agora aceitam DWITHIN e BEYOND para encontrar feições dentro ou além de uma distância de uma geometria.
- Os registros CSW agora incluem a data de criação e o criador, e é possível pesquisar e ordenar por eles (a data é registrada para camadas adicionadas a partir desta versão).
- Novo design do ícone e do logótipo da aplicação. Cada produto tem agora a sua própria cor.

## What's new [it]

- WFS DescribeFeatureType ora restituisce lo schema del workspace, come GeoServer, anche se NAMESPACES associa il prefisso a un altro URI (prima dava errore).
- In un cluster tutti i server condividono ora i tentativi di accesso falliti e il blocco, quindi i tentativi non si moltiplicano più per il numero di server.
- Le ricerche CSW ora trovano i layer con Intersects, Disjoint, Within, Contains, DWithin e Beyond, non solo con un riquadro di delimitazione.
- I filtri CQL (come CQL_FILTER di WFS) ora accettano DWITHIN e BEYOND per trovare elementi entro o oltre una distanza da una geometria.
- I record CSW includono ora data di creazione e autore, utilizzabili per ricerca e ordinamento (la data è registrata per i layer aggiunti da questa versione).
- Nuovo design per icona e logo dell'app. Ogni prodotto ha ora un proprio colore.

## What's new [ru]

- WFS DescribeFeatureType теперь, как GeoServer, возвращает схему рабочей области, даже если NAMESPACES связывает её префикс с другим URI (раньше была ошибка).
- В кластере все серверы теперь вместе считают неудачные входы и блокировку, поэтому число попыток больше не умножается на число серверов.
- Поиск CSW теперь находит слои по условиям Intersects, Disjoint, Within, Contains, DWithin и Beyond, а не только по охвату.
- Фильтры CQL (например, CQL_FILTER в WFS) теперь принимают DWITHIN и BEYOND для поиска объектов в пределах или за пределами расстояния от геометрии.
- Записи CSW теперь содержат дату создания и автора, по ним можно искать и сортировать (дата записывается для слоёв, добавленных начиная с этой версии).
- Новый дизайн значка и логотипа приложения. У каждого продукта теперь свой цвет.

## What's new [uk]

- WFS DescribeFeatureType тепер, як GeoServer, повертає схему робочої області, навіть якщо NAMESPACES пов’язує її префікс з іншим URI (раніше була помилка).
- У кластері всі сервери тепер разом рахують невдалі входи та блокування, тож кількість спроб більше не множиться на кількість серверів.
- Пошук CSW тепер знаходить шари за умовами Intersects, Disjoint, Within, Contains, DWithin і Beyond, а не лише за охопленням.
- Фільтри CQL (наприклад, CQL_FILTER у WFS) тепер приймають DWITHIN і BEYOND для пошуку об’єктів у межах або поза відстанню від геометрії.
- Записи CSW тепер містять дату створення та автора, за ними можна шукати й сортувати (дата записується для шарів, доданих починаючи з цієї версії).
- Новий дизайн значка й логотипа застосунку. Кожен продукт тепер має власний колір.

## What's new [pl]

- WFS DescribeFeatureType zwraca teraz, jak GeoServer, schemat obszaru roboczego, nawet gdy NAMESPACES wiąże jego prefiks z innym URI (wcześniej błąd).
- W klastrze wszystkie serwery wspólnie liczą teraz nieudane logowania i blokadę, więc liczba prób nie mnoży się już przez liczbę serwerów.
- Wyszukiwanie CSW znajduje teraz warstwy warunkami Intersects, Disjoint, Within, Contains, DWithin i Beyond, nie tylko prostokątem zasięgu.
- Filtry CQL (np. CQL_FILTER w WFS) akceptują teraz DWITHIN i BEYOND do wyszukiwania obiektów w odległości od geometrii lub poza nią.
- Rekordy CSW zawierają teraz datę utworzenia i twórcę; można według nich wyszukiwać i sortować (data jest zapisywana dla warstw dodanych od tej wersji).
- Nowy wygląd ikony i logo aplikacji. Każdy produkt ma teraz własny kolor.

## What's new [cs]

- WFS DescribeFeatureType nyní stejně jako GeoServer vrací schéma pracovního prostoru, i když NAMESPACES váže jeho předponu na jiné URI (dříve chyba).
- V clusteru nyní všechny servery společně počítají neúspěšná přihlášení a zámek, takže se pokusy už nenásobí počtem serverů.
- Vyhledávání CSW nyní najde vrstvy podmínkami Intersects, Disjoint, Within, Contains, DWithin a Beyond, nejen ohraničujícím obdélníkem.
- Filtry CQL (např. CQL_FILTER ve WFS) nyní přijímají DWITHIN a BEYOND pro hledání prvků do určité vzdálenosti od geometrie nebo za ní.
- Záznamy CSW nyní obsahují datum vytvoření a autora, podle nichž lze vyhledávat a řadit (datum se ukládá u vrstev přidaných od této verze).
- Nový vzhled ikony a loga aplikace. Každý produkt má nyní vlastní barvu.

## What's new [hu]

- A WFS DescribeFeatureType most a GeoServerhez hasonlóan visszaadja a munkaterület sémáját akkor is, ha a NAMESPACES más URI-hoz köti az előtagot (korábban hiba volt).
- Fürtben a kiszolgálók mostantól közösen számolják a sikertelen bejelentkezéseket és a zárolást, így a próbálkozások nem sokszorozódnak a kiszolgálók számával.
- A CSW-keresés mostantól nemcsak befoglaló téglalappal, hanem Intersects, Disjoint, Within, Contains, DWithin és Beyond feltétellel is megtalálja a rétegeket.
- A CQL-szűrők (például a WFS CQL_FILTER) mostantól elfogadják a DWITHIN és BEYOND feltételt egy geometriától adott távolságon belüli vagy kívüli elemek kereséséhez.
- A CSW-rekordok mostantól tartalmazzák a létrehozás dátumát és a létrehozót, ezek szerint kereshet és rendezhet (a dátum az ettől a verziótól hozzáadott rétegeknél kerül rögzítésre).
- Új alkalmazásikon és logó. Minden terméknek saját színe van.

## What's new [ro]

- WFS DescribeFeatureType returnează acum, ca GeoServer, schema spațiului de lucru chiar dacă NAMESPACES leagă prefixul de alt URI (anterior era eroare).
- Într-un cluster, toate serverele numără acum împreună autentificările eșuate și blocarea, astfel încât încercările nu se mai înmulțesc cu numărul de servere.
- Căutările CSW găsesc acum straturi cu Intersects, Disjoint, Within, Contains, DWithin și Beyond, nu doar cu un dreptunghi de încadrare.
- Filtrele CQL (precum CQL_FILTER din WFS) acceptă acum DWITHIN și BEYOND pentru a găsi entități în interiorul sau dincolo de o distanță față de o geometrie.
- Înregistrările CSW includ acum data creării și autorul, după care se poate căuta și sorta (data se înregistrează pentru straturile adăugate începând cu această versiune).
- Design nou pentru pictograma și sigla aplicației. Fiecare produs are acum propria culoare.

## What's new [nl]

- WFS DescribeFeatureType geeft nu, net als GeoServer, het schema van de werkruimte terug, ook als NAMESPACES het voorvoegsel aan een andere URI koppelt (voorheen een fout).
- In een cluster tellen alle servers mislukte aanmeldingen en de vergrendeling nu samen, zodat pogingen niet meer vermenigvuldigen met het aantal servers.
- CSW-zoekopdrachten vinden lagen nu ook met Intersects, Disjoint, Within, Contains, DWithin en Beyond, niet alleen met een begrenzingsvak.
- CQL-filters (zoals WFS CQL_FILTER) accepteren nu DWITHIN en BEYOND om objecten binnen of buiten een afstand tot een geometrie te vinden.
- CSW-records bevatten nu de aanmaakdatum en de maker, waarop u kunt zoeken en sorteren (aanmaakdatum wordt vastgelegd voor lagen die vanaf deze versie worden toegevoegd).
- Nieuw ontwerp voor app-pictogram en logo. Elk product heeft nu een eigen kleur.

## What's new [sv]

- WFS DescribeFeatureType returnerar nu, liksom GeoServer, arbetsytans schema även när NAMESPACES binder prefixet till en annan URI (tidigare ett fel).
- I ett kluster räknar nu alla servrar misslyckade inloggningar och spärren gemensamt, så försöken mångdubblas inte längre med antalet servrar.
- CSW-sökningar hittar nu lager med Intersects, Disjoint, Within, Contains, DWithin och Beyond, inte bara med en omslutande rektangel.
- CQL-filter (som WFS CQL_FILTER) tar nu emot DWITHIN och BEYOND för att hitta objekt inom eller bortom ett avstånd från en geometri.
- CSW-poster innehåller nu skapandedatum och skapare, som du kan söka och sortera på (datumet sparas för lager som läggs till från och med denna version).
- Ny design för appikon och logotyp. Varje produkt har nu en egen färg.

## What's new [da]

- WFS DescribeFeatureType returnerer nu, ligesom GeoServer, arbejdsområdets skema, selv når NAMESPACES binder præfikset til en anden URI (tidligere en fejl).
- I en klynge tæller alle servere nu mislykkede logins og spærringen sammen, så forsøg ikke længere ganges med antallet af servere.
- CSW-søgninger finder nu lag med Intersects, Disjoint, Within, Contains, DWithin og Beyond, ikke kun med et afgrænsningsfelt.
- CQL-filtre (som WFS CQL_FILTER) accepterer nu DWITHIN og BEYOND til at finde objekter inden for eller uden for en afstand fra en geometri.
- CSW-poster indeholder nu oprettelsesdato og opretter, som du kan søge og sortere efter (datoen gemmes for lag tilføjet fra denne version).
- Nyt design af appikon og logo. Hvert produkt har nu sin egen farve.

## What's new [nb]

- WFS DescribeFeatureType returnerer nå, som GeoServer, arbeidsområdets skjema selv når NAMESPACES binder prefikset til en annen URI (tidligere en feil).
- I en klynge teller alle servere nå mislykkede pålogginger og sperringen sammen, så forsøk ikke lenger ganges med antall servere.
- CSW-søk finner nå lag med Intersects, Disjoint, Within, Contains, DWithin og Beyond, ikke bare med et avgrensningsrektangel.
- CQL-filtre (som WFS CQL_FILTER) godtar nå DWITHIN og BEYOND for å finne objekter innenfor eller utenfor en avstand fra en geometri.
- CSW-poster inneholder nå opprettelsesdato og oppretter, som du kan søke og sortere etter (datoen lagres for lag lagt til fra denne versjonen).
- Nytt design for appikon og logo. Hvert produkt har nå sin egen farge.

## What's new [fi]

- WFS DescribeFeatureType palauttaa nyt GeoServerin tavoin työtilan skeeman, vaikka NAMESPACES sitoisi etuliitteen toiseen URI:iin (aiemmin virhe).
- Klusterissa kaikki palvelimet laskevat nyt epäonnistuneet kirjautumiset ja lukituksen yhdessä, joten yritykset eivät enää moninkertaistu palvelinten määrällä.
- CSW-haku löytää nyt tasoja ehdoilla Intersects, Disjoint, Within, Contains, DWithin ja Beyond, ei vain rajaavalla suorakulmiolla.
- CQL-suodattimet (kuten WFS:n CQL_FILTER) hyväksyvät nyt DWITHIN- ja BEYOND-ehdot kohteiden etsimiseen tietyn etäisyyden sisältä tai ulkopuolelta.
- CSW-tietueissa on nyt luontipäivä ja tekijä, joiden mukaan voi hakea ja lajitella (luontipäivä tallennetaan tästä versiosta alkaen lisätyille tasoille).
- Sovelluksen kuvake ja logo on uudistettu. Jokaisella tuotteella on nyt oma värinsä.

## What's new [el]

- Το WFS DescribeFeatureType επιστρέφει πλέον, όπως το GeoServer, το σχήμα του χώρου εργασίας ακόμη κι αν το NAMESPACES δεσμεύει το πρόθεμα σε άλλο URI (παλιότερα σφάλμα).
- Σε σύμπλεγμα, όλοι οι διακομιστές μετρούν πλέον μαζί τις αποτυχημένες συνδέσεις και το κλείδωμα, ώστε οι προσπάθειες να μην πολλαπλασιάζονται με τον αριθμό διακομιστών.
- Οι αναζητήσεις CSW βρίσκουν πλέον επίπεδα με Intersects, Disjoint, Within, Contains, DWithin και Beyond, όχι μόνο με πλαίσιο οριοθέτησης.
- Τα φίλτρα CQL (όπως το CQL_FILTER του WFS) δέχονται πλέον DWITHIN και BEYOND για εύρεση στοιχείων εντός ή πέρα από μια απόσταση από γεωμετρία.
- Οι εγγραφές CSW περιλαμβάνουν πλέον ημερομηνία δημιουργίας και δημιουργό, με δυνατότητα αναζήτησης και ταξινόμησης (η ημερομηνία καταγράφεται για επίπεδα που προστίθενται από αυτή την έκδοση).
- Νέος σχεδιασμός για το εικονίδιο και το λογότυπο της εφαρμογής. Κάθε προϊόν έχει πλέον το δικό του χρώμα.

## What's new [tr]

- WFS DescribeFeatureType artık GeoServer gibi, NAMESPACES ön eki başka bir URI’ye bağlasa bile çalışma alanının şemasını döndürür (önceden hata veriyordu).
- Kümede tüm sunucular artık başarısız girişleri ve kilitlemeyi birlikte sayar; denemeler sunucu sayısıyla katlanmaz.
- CSW aramaları artık katmanları yalnızca sınırlayıcı kutuyla değil, Intersects, Disjoint, Within, Contains, DWithin ve Beyond koşullarıyla da bulur.
- CQL filtreleri (WFS CQL_FILTER gibi) artık bir geometriye belirli uzaklık içindeki veya ötesindeki nesneleri bulmak için DWITHIN ve BEYOND kabul eder.
- CSW kayıtları artık oluşturma tarihini ve oluşturanı içeriyor; bunlara göre arama ve sıralama yapılabilir (tarih bu sürümden itibaren eklenen katmanlar için kaydedilir).
- Uygulama simgesi ve logosu yeni tasarıma geçti. Her ürünün artık kendi rengi var.

## What's new [id]

- WFS DescribeFeatureType kini, seperti GeoServer, mengembalikan skema workspace meski NAMESPACES mengikat prefiksnya ke URI lain (sebelumnya galat).
- Dalam klaster, semua server kini menghitung bersama gagal masuk dan penguncian, sehingga percobaan tidak lagi berlipat sesuai jumlah server.
- Pencarian CSW kini dapat menemukan layer dengan Intersects, Disjoint, Within, Contains, DWithin, dan Beyond, tidak hanya dengan kotak batas.
- Filter CQL (seperti CQL_FILTER WFS) kini menerima DWITHIN dan BEYOND untuk menemukan fitur dalam atau di luar jarak tertentu dari geometri.
- Rekaman CSW kini memuat tanggal pembuatan dan pembuat, dan dapat dicari serta diurutkan berdasarkan keduanya (tanggal dicatat untuk layer yang ditambahkan sejak versi ini).
- Desain baru untuk ikon dan logo aplikasi. Setiap produk kini memiliki warnanya sendiri.

## What's new [vi]

- WFS DescribeFeatureType giờ trả về lược đồ của workspace như GeoServer, kể cả khi NAMESPACES gán tiền tố cho URI khác (trước đây báo lỗi).
- Trong cụm máy chủ, mọi máy chủ giờ cùng đếm số lần đăng nhập sai và khóa, nên số lần thử không còn nhân lên theo số máy chủ.
- Tìm kiếm CSW giờ có thể tìm lớp bằng Intersects, Disjoint, Within, Contains, DWithin và Beyond, không chỉ bằng khung bao.
- Bộ lọc CQL (như CQL_FILTER của WFS) giờ nhận DWITHIN và BEYOND để tìm đối tượng trong hoặc ngoài một khoảng cách tới hình học.
- Bản ghi CSW nay có ngày tạo và người tạo, có thể tìm kiếm và sắp xếp theo đó (ngày tạo được ghi cho các lớp thêm từ phiên bản này).
- Biểu tượng và logo ứng dụng có thiết kế mới. Mỗi sản phẩm giờ có màu riêng.
