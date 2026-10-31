from pathlib import Path
import json
notes={
'ko':'PostGIS 기본키 탐색에서 INCLUDE 열을 올바르게 구분하고, 자동 탐색에서 복합키 일부를 피처 ID로 사용하는 문제를 막았습니다.',
'en':'PostGIS primary key discovery now ignores INCLUDE columns and prevents automatic discovery from using part of a composite key as a feature ID.',
'ja':'PostGISの主キー検出でINCLUDE列を正しく除外し、自動検出で複合キーの一部がフィーチャIDに使われる問題を防ぎました。',
'zh':'PostGIS 主键识别现已正确排除 INCLUDE 列，并防止自动发现将复合键的一部分用作要素 ID。',
'zh-hant':'PostGIS 主鍵識別現已正確排除 INCLUDE 欄位，並防止自動探索將複合鍵的一部分用作圖徵 ID。',
'de':'Die PostGIS-Primärschlüsselerkennung schließt INCLUDE-Spalten korrekt aus und verhindert, dass die automatische Erkennung einen Teil eines zusammengesetzten Schlüssels als Feature-ID verwendet.',
'fr':'La détection des clés primaires PostGIS exclut correctement les colonnes INCLUDE et empêche la détection automatique d’utiliser une partie d’une clé composée comme identifiant d’entité.',
'es':'La detección de claves primarias de PostGIS excluye correctamente las columnas INCLUDE y evita usar parte de una clave compuesta como ID de entidad en la detección automática.',
'pt':'A descoberta de chaves primárias do PostGIS agora exclui corretamente as colunas INCLUDE e impede o uso de parte de uma chave composta como ID de feição na descoberta automática.',
'it':'Il rilevamento delle chiavi primarie PostGIS esclude correttamente le colonne INCLUDE e impedisce al rilevamento automatico di usare parte di una chiave composta come ID della geometria.',
'nl':'PostGIS sluit INCLUDE-kolommen nu correct uit bij het herkennen van primaire sleutels en voorkomt dat automatische detectie een deel van een samengestelde sleutel als object-ID gebruikt.',
'sv':'Identifiering av primärnycklar i PostGIS utesluter nu INCLUDE-kolumner korrekt och hindrar automatisk identifiering från att använda en del av en sammansatt nyckel som objekt-ID.',
'da':'PostGIS udelader nu INCLUDE-kolonner korrekt ved registrering af primærnøgler og forhindrer automatisk registrering i at bruge en del af en sammensat nøgle som objekt-ID.',
'fi':'PostGIS jättää INCLUDE-sarakkeet oikein pois pääavaimen tunnistuksesta ja estää automaattista tunnistusta käyttämästä yhdistelmäavaimen osaa kohteen tunnisteena.',
'nb':'PostGIS utelater nå INCLUDE-kolonner korrekt ved gjenkjenning av primærnøkler og hindrer automatisk gjenkjenning i å bruke en del av en sammensatt nøkkel som objekt-ID.',
'pl':'Wykrywanie kluczy głównych PostGIS prawidłowo pomija kolumny INCLUDE i zapobiega używaniu części klucza złożonego jako identyfikatora obiektu podczas automatycznego wykrywania.',
'cs':'Vyhledávání primárních klíčů PostGIS nyní správně vylučuje sloupce INCLUDE a brání automatickému použití části složeného klíče jako ID prvku.',
'hu':'A PostGIS elsődlegeskulcs-felismerése helyesen kizárja az INCLUDE oszlopokat, és megakadályozza, hogy az automatikus felismerés egy összetett kulcs részét használja elemAzonosítóként.',
'ro':'Detectarea cheilor primare PostGIS exclude corect coloanele INCLUDE și împiedică folosirea automată a unei părți dintr-o cheie compusă ca ID de obiect.',
'el':'Ο εντοπισμός πρωτεύοντος κλειδιού PostGIS εξαιρεί σωστά τις στήλες INCLUDE και εμποδίζει την αυτόματη χρήση μέρους σύνθετου κλειδιού ως αναγνωριστικού στοιχείου.',
'ru':'Определение первичных ключей PostGIS корректно исключает столбцы INCLUDE и не позволяет автоматически использовать часть составного ключа как идентификатор объекта.',
'tr':'PostGIS birincil anahtar keşfi artık INCLUDE sütunlarını doğru biçimde dışlar ve otomatik keşifte bileşik anahtarın bir bölümünün unsur kimliği olarak kullanılmasını önler.',
'ar':'يستبعد اكتشاف المفاتيح الأساسية في PostGIS أعمدة INCLUDE بشكل صحيح، ويمنع الاكتشاف التلقائي من استخدام جزء من مفتاح مركب كمعرّف للمعلم.',
'uk':'Визначення первинних ключів PostGIS коректно виключає стовпці INCLUDE та запобігає автоматичному використанню частини складеного ключа як ідентифікатора об’єкта.',
'id':'Penemuan kunci utama PostGIS kini mengecualikan kolom INCLUDE dengan benar dan mencegah penemuan otomatis memakai sebagian kunci gabungan sebagai ID fitur.',
'vi':'Việc nhận diện khóa chính PostGIS hiện loại trừ đúng các cột INCLUDE và ngăn tự động dùng một phần khóa tổng hợp làm ID đối tượng.'}
notes.pop('ar')
p=Path('docs/releases/next.md');s=p.read_text(encoding='utf-8')
for lang,note in notes.items():
 heading='## 이번 판에서 달라진 것' if lang=='ko' else "## What's new ["+lang+']'
 assert s.splitlines().count(heading)==1 and note not in s;s=s.replace(heading+'\n',heading+'\n\n- '+note+'\n',1)
p.write_text(s,encoding='utf-8');Path(__file__).with_name('release-languages.json').write_text(json.dumps({'count':len(notes),'languages':list(notes)},indent=2)+'\n')
