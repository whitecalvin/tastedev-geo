# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 타일 캐시의 파일을 읽거나 저장하지 못할 때(디스크가 가득 찬 경우 등) 지도 타일이 오류로 나오던 문제를 수정했습니다.
- Linux 설치본에서 데이터 파일 올리기, 요청 제한 규칙 저장, 타일 패키지 만들기가 실패하던 문제를 수정했습니다.
- 디스크나 공유 저장소가 느릴 때 설정을 저장하는 동안 지도와 조회 요청까지 멈추던 문제를 수정했습니다.

## What's new [en]

- Fixed map tiles failing when a tile cache file could not be read or stored, for example on a full disk.
- Fixed uploading data files, saving request limits and creating tile packages failing on Linux installations.
- Fixed map and query requests stalling while a configuration change was being saved to a slow disk or shared storage.

## What's new [ja]

- タイルキャッシュのファイルを読み書きできないとき（ディスクがいっぱいの場合など）に、地図タイルがエラーになる問題を修正しました。
- Linux 版で、データファイルのアップロード、リクエスト制限ルールの保存、タイルパッケージの作成が失敗する問題を修正しました。
- ディスクや共有ストレージが遅いとき、設定を保存している間に地図や検索の要求まで止まる問題を修正しました。

## What's new [zh]

- 修复了无法读取或保存瓦片缓存文件时（例如磁盘已满）地图瓦片出错的问题。
- 修复了 Linux 安装版中上传数据文件、保存请求限制规则和创建瓦片包失败的问题。
- 修复了磁盘或共享存储较慢时，保存配置期间地图和查询请求也会停滞的问题。

## What's new [zh-hant]

- 修正了無法讀取或儲存圖磚快取檔案時（例如磁碟已滿）地圖圖磚出錯的問題。
- 修正了 Linux 安裝版中上傳資料檔案、儲存請求限制規則和建立圖磚套件失敗的問題。
- 修正了磁碟或共用儲存空間較慢時，儲存設定期間地圖和查詢請求也會停滯的問題。

## What's new [de]

- Behoben: Kartenkacheln schlugen fehl, wenn eine Datei des Kachel-Caches nicht gelesen oder gespeichert werden konnte, etwa bei vollem Datenträger.
- Behoben: Unter Linux schlugen das Hochladen von Datendateien, das Speichern von Anfragelimits und das Erstellen von Kachelpaketen fehl.
- Behoben: Karten- und Abfrageanfragen blieben hängen, während eine Konfigurationsänderung auf einen langsamen Datenträger oder gemeinsamen Speicher geschrieben wurde.

## What's new [fr]

- Correction : les tuiles échouaient lorsqu’un fichier du cache de tuiles ne pouvait pas être lu ou enregistré, par exemple sur un disque plein.
- Correction : sous Linux, l’envoi de fichiers de données, l’enregistrement des limites de requêtes et la création de paquets de tuiles échouaient.
- Correction : les requêtes de carte et d’interrogation restaient bloquées pendant l’enregistrement d’une modification de la configuration sur un disque ou un stockage partagé lent.

## What's new [es]

- Corregido: las teselas fallaban cuando no se podía leer o guardar un archivo de la caché de teselas, por ejemplo con el disco lleno.
- Corregido: en las instalaciones de Linux fallaban la subida de archivos de datos, el guardado de los límites de solicitudes y la creación de paquetes de teselas.
- Corregido: las peticiones de mapas y consultas se detenían mientras se guardaba un cambio de configuración en un disco o almacenamiento compartido lento.

## What's new [pt]

- Corrigido: os mosaicos falhavam quando não era possível ler ou guardar um ficheiro da cache de mosaicos, por exemplo com o disco cheio.
- Corrigido: nas instalações Linux falhavam o envio de ficheiros de dados, a gravação dos limites de pedidos e a criação de pacotes de mosaicos.
- Corrigido: os pedidos de mapas e consultas ficavam parados enquanto uma alteração da configuração era guardada num disco ou armazenamento partilhado lento.

## What's new [it]

- Corretto: i tasselli non venivano forniti quando un file della cache dei tasselli non poteva essere letto o salvato, ad esempio con il disco pieno.
- Corretto: nelle installazioni Linux non riuscivano il caricamento dei file di dati, il salvataggio dei limiti delle richieste e la creazione di pacchetti di tasselli.
- Corretto: le richieste di mappe e interrogazioni si bloccavano durante il salvataggio di una modifica della configurazione su un disco o un’archiviazione condivisa lenta.

## What's new [ru]

- Исправлено: тайлы карты выдавали ошибку, если файл кэша тайлов не удавалось прочитать или сохранить, например при заполненном диске.
- Исправлено: в установках Linux не работали загрузка файлов данных, сохранение ограничений запросов и создание пакетов тайлов.
- Исправлено: запросы карт и данных останавливались, пока изменение настроек сохранялось на медленный диск или в общее хранилище.

## What's new [uk]

- Виправлено: тайли карти видавали помилку, якщо файл кешу тайлів не вдавалося прочитати або зберегти, наприклад через заповнений диск.
- Виправлено: у встановленнях Linux не працювали завантаження файлів даних, збереження обмежень запитів і створення пакетів тайлів.
- Виправлено: запити карт і даних зупинялися, поки зміна налаштувань зберігалася на повільний диск або у спільне сховище.

## What's new [pl]

- Naprawiono błędy kafelków mapy, gdy nie można było odczytać lub zapisać pliku pamięci podręcznej kafelków, na przykład przy pełnym dysku.
- Naprawiono przesyłanie plików danych, zapisywanie limitów żądań i tworzenie pakietów kafelków, które nie działały w instalacjach Linux.
- Naprawiono wstrzymywanie żądań map i zapytań podczas zapisywania zmiany konfiguracji na wolnym dysku lub w pamięci współdzielonej.

## What's new [cs]

- Opraveno: mapové dlaždice selhávaly, když nebylo možné přečíst nebo uložit soubor mezipaměti dlaždic, například při plném disku.
- Opraveno: v instalacích pro Linux selhávalo nahrávání datových souborů, ukládání limitů požadavků a vytváření balíčků dlaždic.
- Opraveno: požadavky na mapy a dotazy se zastavily, dokud se změna nastavení ukládala na pomalý disk nebo sdílené úložiště.

## What's new [hu]

- Javítva: a térképcsempék hibát adtak, ha a csempegyorsítótár egy fájlját nem lehetett olvasni vagy menteni, például megtelt lemez esetén.
- Javítva: Linuxos telepítéseken nem sikerült az adatfájlok feltöltése, a kéréskorlátok mentése és a csempecsomagok létrehozása.
- Javítva: a térkép- és lekérdezési kérések elakadtak, amíg egy beállításmódosítás mentése lassú lemezre vagy megosztott tárolóra folyt.

## What's new [ro]

- S-a remediat eroarea dalelor de hartă atunci când un fișier din cache-ul de dale nu putea fi citit sau salvat, de exemplu cu discul plin.
- S-au remediat încărcarea fișierelor de date, salvarea limitelor de cereri și crearea pachetelor de dale, care eșuau pe instalările Linux.
- S-a remediat blocarea cererilor de hărți și interogări în timp ce o modificare a configurației era salvată pe un disc sau un spațiu de stocare partajat lent.

## What's new [nl]

- Opgelost: kaarttegels mislukten wanneer een bestand van de tegelcache niet kon worden gelezen of opgeslagen, bijvoorbeeld bij een volle schijf.
- Opgelost: op Linux-installaties mislukten het uploaden van gegevensbestanden, het opslaan van aanvraaglimieten en het maken van tegelpakketten.
- Opgelost: kaart- en queryaanvragen liepen vast terwijl een configuratiewijziging op een trage schijf of gedeelde opslag werd opgeslagen.

## What's new [sv]

- Åtgärdat: kartrutor misslyckades när en fil i rutcachen inte kunde läsas eller sparas, till exempel när disken var full.
- Åtgärdat: i Linux-installationer misslyckades uppladdning av datafiler, sparande av gränser för förfrågningar och skapande av rutpaket.
- Åtgärdat: kart- och frågeförfrågningar stannade upp medan en konfigurationsändring sparades på en långsam disk eller delad lagring.

## What's new [da]

- Rettet: kortfliser mislykkedes, når en fil i flisecachen ikke kunne læses eller gemmes, for eksempel ved en fuld disk.
- Rettet: på Linux-installationer mislykkedes upload af datafiler, lagring af anmodningsgrænser og oprettelse af flisepakker.
- Rettet: kort- og forespørgselsanmodninger gik i stå, mens en konfigurationsændring blev gemt på en langsom disk eller et delt lager.

## What's new [nb]

- Rettet: kartfliser mislyktes når en fil i flisbufferen ikke kunne leses eller lagres, for eksempel når disken var full.
- Rettet: på Linux-installasjoner mislyktes opplasting av datafiler, lagring av forespørselsgrenser og oppretting av flispakker.
- Rettet: kart- og spørreforespørsler stoppet opp mens en konfigurasjonsendring ble lagret på en treg disk eller delt lagring.

## What's new [fi]

- Korjattu: karttaruudut epäonnistuivat, kun ruutuvälimuistin tiedostoa ei voitu lukea tai tallentaa, esimerkiksi levyn ollessa täynnä.
- Korjattu: Linux-asennuksissa datatiedostojen lähettäminen, pyyntörajojen tallentaminen ja ruutupakettien luominen epäonnistuivat.
- Korjattu: kartta- ja kyselypyynnöt pysähtyivät, kun asetusten muutosta tallennettiin hitaalle levylle tai jaettuun tallennustilaan.

## What's new [el]

- Διορθώθηκε: τα πλακίδια χάρτη αποτύγχαναν όταν ένα αρχείο της κρυφής μνήμης πλακιδίων δεν μπορούσε να διαβαστεί ή να αποθηκευτεί, για παράδειγμα με γεμάτο δίσκο.
- Διορθώθηκε: στις εγκαταστάσεις Linux αποτύγχαναν η αποστολή αρχείων δεδομένων, η αποθήκευση ορίων αιτημάτων και η δημιουργία πακέτων πλακιδίων.
- Διορθώθηκε: τα αιτήματα χαρτών και ερωτημάτων σταματούσαν όσο μια αλλαγή ρυθμίσεων αποθηκευόταν σε αργό δίσκο ή κοινόχρηστο χώρο αποθήκευσης.

## What's new [tr]

- Karo önbelleğindeki bir dosya okunamadığında veya kaydedilemediğinde (örneğin disk doluyken) harita karolarının hata vermesi düzeltildi.
- Linux kurulumlarında veri dosyası yükleme, istek sınırlarını kaydetme ve karo paketi oluşturma işlemlerinin başarısız olması düzeltildi.
- Bir yapılandırma değişikliği yavaş bir diske veya paylaşılan depolamaya kaydedilirken harita ve sorgu isteklerinin takılması düzeltildi.

## What's new [id]

- Memperbaiki ubin peta yang gagal saat berkas cache ubin tidak dapat dibaca atau disimpan, misalnya ketika disk penuh.
- Memperbaiki pengunggahan berkas data, penyimpanan batas permintaan, dan pembuatan paket ubin yang gagal pada instalasi Linux.
- Memperbaiki permintaan peta dan kueri yang terhenti saat perubahan konfigurasi sedang disimpan ke disk atau penyimpanan bersama yang lambat.

## What's new [vi]

- Đã sửa lỗi ô bản đồ bị lỗi khi không đọc hoặc lưu được tệp trong bộ nhớ đệm ô, chẳng hạn khi ổ đĩa đầy.
- Đã sửa lỗi tải lên tệp dữ liệu, lưu giới hạn yêu cầu và tạo gói ô bản đồ không thành công trên bản cài đặt Linux.
- Đã sửa lỗi yêu cầu bản đồ và truy vấn bị dừng trong lúc lưu thay đổi cấu hình vào ổ đĩa hoặc bộ nhớ dùng chung chậm.
