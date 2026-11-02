from pathlib import Path
import json,re
E=Path(__file__).resolve().parent
for name in ['native-absent-live-after.py','reference-absent-live-after.py']:
 p=E/name;s=p.read_text(encoding='utf-8').replace("'native-absent-config.json'","'native-absent-after-config.json'").replace("'reference-absent-config.json'","'reference-absent-after-config.json'");p.write_text(s,encoding='utf-8',newline='\n')
notes={
'ko':'노출한 GeoPackage 기본키의 WFS 스키마를 GeoServer와 같은 선택·nullable 필드로 수정했습니다. 피처 ID와 DB 제약은 유지됩니다.',
'en':'Exposed GeoPackage primary keys now use optional, nullable WFS schema fields matching GeoServer. Feature IDs and database constraints are preserved.',
'ja':'表示した GeoPackage 主キーの WFS スキーマを GeoServer と同じ任意・null 許可フィールドに修正しました。フィーチャ ID と DB 制約は保持されます。',
'zh':'已显示的 GeoPackage 主键在 WFS 模式中现为与 GeoServer 一致的可选、可空字段。要素 ID 和数据库约束保持不变。',
'zh-hant':'已顯示的 GeoPackage 主鍵在 WFS 綱要中現為與 GeoServer 一致的選填、可空欄位。圖徵 ID 與資料庫約束保持不變。',
'de':'Sichtbare GeoPackage-Primärschlüssel sind im WFS-Schema jetzt wie bei GeoServer optional und nullable. Feature-IDs und Datenbankbedingungen bleiben erhalten.',
'fr':'Les clés primaires GeoPackage affichées sont désormais facultatives et nullables dans le schéma WFS, comme dans GeoServer. Identifiants et contraintes sont conservés.',
'es':'Las claves primarias GeoPackage visibles son ahora opcionales y anulables en el esquema WFS, como en GeoServer. Se conservan los ID y las restricciones.',
'pt':'As chaves primárias GeoPackage visíveis agora são opcionais e anuláveis no esquema WFS, como no GeoServer. IDs e restrições são preservados.',
'it':'Le chiavi primarie GeoPackage visibili sono ora opzionali e nullable nello schema WFS, come in GeoServer. ID e vincoli vengono mantenuti.',
'nl':'Zichtbare GeoPackage-primaire sleutels zijn nu optioneel en nullable in het WFS-schema, zoals in GeoServer. Feature-ID’s en databasebeperkingen blijven behouden.',
'sv':'Synliga GeoPackage-primärnycklar är nu valfria och nullable i WFS-schemat, som i GeoServer. Objekt-ID:n och databasbegränsningar bevaras.',
'da':'Synlige GeoPackage-primærnøgler er nu valgfrie og nullable i WFS-skemaet som i GeoServer. Objekt-id’er og databasebegrænsninger bevares.',
'fi':'Näkyvät GeoPackage-pääavaimet ovat nyt WFS-skeemassa valinnaisia ja sallivat null-arvon kuten GeoServerissä. Kohdetunnukset ja tietokantarajoitteet säilyvät.',
'nb':'Synlige GeoPackage-primærnøkler er nå valgfrie og nullable i WFS-skjemaet som i GeoServer. Objekt-ID-er og databasebegrensninger beholdes.',
'pl':'Widoczne klucze główne GeoPackage są teraz opcjonalne i dopuszczają null w schemacie WFS, jak w GeoServer. Identyfikatory i ograniczenia bazy pozostają zachowane.',
'cs':'Zobrazené primární klíče GeoPackage jsou nyní ve WFS schématu volitelné a připouštějí null jako v GeoServeru. ID prvků a databázová omezení zůstávají zachována.',
'hu':'A látható GeoPackage elsődleges kulcsok a WFS-sémában most opcionálisak és null értéket engednek, mint a GeoServerben. Az azonosítók és adatbázis-korlátozások megmaradnak.',
'ro':'Cheile primare GeoPackage afișate sunt acum opționale și nullable în schema WFS, ca în GeoServer. ID-urile și constrângerile sunt păstrate.',
'el':'Τα ορατά πρωτεύοντα κλειδιά GeoPackage είναι πλέον προαιρετικά και δέχονται null στο σχήμα WFS, όπως στο GeoServer. Τα ID και οι περιορισμοί βάσης διατηρούνται.',
'ru':'Видимые первичные ключи GeoPackage теперь необязательны и допускают null в WFS-схеме, как в GeoServer. ID объектов и ограничения БД сохранены.',
'tr':'Görünen GeoPackage birincil anahtarları artık WFS şemasında GeoServer gibi isteğe bağlıdır ve null kabul eder. Öğe kimlikleri ve veritabanı kısıtlamaları korunur.',
'uk':'Видимі первинні ключі GeoPackage тепер необов’язкові й допускають null у WFS-схемі, як у GeoServer. ID об’єктів та обмеження БД збережено.',
'id':'Kunci utama GeoPackage yang ditampilkan kini opsional dan menerima null dalam skema WFS seperti GeoServer. ID fitur dan batasan basis data tetap terjaga.',
'vi':'Khóa chính GeoPackage được hiển thị nay là trường tùy chọn, cho phép null trong lược đồ WFS như GeoServer. ID đối tượng và ràng buộc dữ liệu được giữ nguyên.'}
p=Path('docs/releases/next.md');s=p.read_text(encoding='utf-8');heads=list(re.finditer(r'^## (?:이번 판에서 달라진 것|What.s new \[([^]]+)\])$',s,re.M));assert len(heads)==len(notes)==25
for h in reversed(heads):
 code=h.group(1) or 'ko';assert notes[code] not in s;s=s[:h.end()]+'\n\n- '+notes[code]+s[h.end():]
p.write_text(s,encoding='utf-8',newline='\n')
(E/'release-notes-proof.json').write_text(json.dumps({'languages':sorted(notes),'count':25,'scope':'Public PK schema correction; feature IDs and physical constraints preserved.'},indent=2)+'\n',encoding='utf-8',newline='\n')
