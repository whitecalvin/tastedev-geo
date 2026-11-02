from pathlib import Path
import ast,hashlib,json
E=Path(__file__).resolve().parent
old=next(ast.literal_eval(n.value) for n in ast.parse((E/'release-notes.py').read_text(encoding='utf-8')).body if isinstance(n,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='notes' for t in n.targets))
notes={
'ko':'GeoPackage WFS 기본키 선언에서 선택 필드와 명시적 NOT NULL 제약을 GeoServer에 맞췄습니다. 피처 ID와 원본 DB 제약은 유지됩니다.',
'en':'GeoPackage WFS primary-key declarations now match GeoServer, including optional fields and explicit NOT NULL constraints. Feature IDs and database constraints are preserved.',
'ja':'GeoPackage の WFS 主キー宣言を、任意フィールドと明示的な NOT NULL 制約を含め GeoServer に合わせました。フィーチャ ID と DB 制約は保持されます。',
'zh':'GeoPackage 的 WFS 主键声明现与 GeoServer 一致，包括可选字段及显式 NOT NULL 约束。要素 ID 和原始数据库约束保持不变。',
'zh-hant':'GeoPackage 的 WFS 主鍵宣告現與 GeoServer 一致，包括選填欄位及明確的 NOT NULL 約束。圖徵 ID 與原始資料庫約束保持不變。',
'de':'GeoPackage-WFS-Primärschlüssel entsprechen jetzt GeoServer, einschließlich optionaler Felder und expliziter NOT NULL-Bedingungen. Feature-IDs und Datenbankbedingungen bleiben erhalten.',
'fr':'Les déclarations WFS des clés primaires GeoPackage suivent désormais GeoServer, y compris les champs facultatifs et les contraintes NOT NULL explicites. Identifiants et contraintes sont conservés.',
'es':'Las declaraciones WFS de claves primarias GeoPackage coinciden con GeoServer, incluidos campos opcionales y restricciones NOT NULL explícitas. Se conservan los ID y las restricciones originales.',
'pt':'As declarações WFS de chaves primárias GeoPackage correspondem ao GeoServer, incluindo campos opcionais e restrições NOT NULL explícitas. IDs e restrições originais são preservados.',
'it':'Le dichiarazioni WFS delle chiavi primarie GeoPackage corrispondono a GeoServer, inclusi campi opzionali e vincoli NOT NULL espliciti. ID e vincoli originali sono mantenuti.',
'nl':'WFS-primaire-sleuteldefinities voor GeoPackage volgen nu GeoServer, inclusief optionele velden en expliciete NOT NULL-beperkingen. Feature-ID’s en databasebeperkingen blijven behouden.',
'sv':'WFS-deklarationer av GeoPackage-primärnycklar följer nu GeoServer, inklusive valfria fält och uttryckliga NOT NULL-begränsningar. Objekt-ID:n och databasbegränsningar bevaras.',
'da':'WFS-angivelser af GeoPackage-primærnøgler følger nu GeoServer, inklusive valgfrie felter og udtrykkelige NOT NULL-begrænsninger. Objekt-id’er og databasebegrænsninger bevares.',
'fi':'GeoPackage-pääavainten WFS-määritykset vastaavat nyt GeoServeriä, myös valinnaisten kenttien ja nimenomaisten NOT NULL -rajoitteiden osalta. Kohdetunnukset ja tietokantarajoitteet säilyvät.',
'nb':'WFS-deklarasjoner av GeoPackage-primærnøkler følger nå GeoServer, inkludert valgfrie felt og uttrykkelige NOT NULL-begrensninger. Objekt-ID-er og databasebegrensninger beholdes.',
'pl':'Deklaracje WFS kluczy głównych GeoPackage odpowiadają GeoServer, w tym pola opcjonalne i jawne ograniczenia NOT NULL. Identyfikatory i ograniczenia bazy pozostają zachowane.',
'cs':'Deklarace primárních klíčů GeoPackage ve WFS odpovídají GeoServeru včetně volitelných polí a explicitních omezení NOT NULL. ID prvků a databázová omezení zůstávají zachována.',
'hu':'A GeoPackage elsődleges kulcsok WFS-deklarációi most a GeoServert követik, az opcionális mezőket és az explicit NOT NULL korlátozásokat is beleértve. Az azonosítók és adatbázis-korlátozások megmaradnak.',
'ro':'Declarațiile WFS ale cheilor primare GeoPackage corespund acum GeoServer, inclusiv câmpurile opționale și constrângerile NOT NULL explicite. ID-urile și constrângerile originale sunt păstrate.',
'el':'Οι δηλώσεις WFS πρωτευόντων κλειδιών GeoPackage συμφωνούν πλέον με το GeoServer, μαζί με τα προαιρετικά πεδία και τους ρητούς περιορισμούς NOT NULL. Τα ID και οι περιορισμοί βάσης διατηρούνται.',
'ru':'Декларации первичных ключей GeoPackage в WFS согласованы с GeoServer, включая необязательные поля и явные ограничения NOT NULL. ID объектов и ограничения БД сохранены.',
'tr':'GeoPackage WFS birincil anahtar bildirimleri, isteğe bağlı alanlar ve açık NOT NULL kısıtlamaları dahil GeoServer ile eşleştirildi. Öğe kimlikleri ve veritabanı kısıtlamaları korundu.',
'uk':'Декларації первинних ключів GeoPackage у WFS узгоджено з GeoServer, включно з необов’язковими полями та явними обмеженнями NOT NULL. ID об’єктів і обмеження БД збережено.',
'id':'Deklarasi kunci utama GeoPackage WFS kini sesuai GeoServer, termasuk bidang opsional dan batasan NOT NULL eksplisit. ID fitur dan batasan basis data tetap terjaga.',
'vi':'Khai báo khóa chính GeoPackage trong WFS nay khớp GeoServer, gồm trường tùy chọn và ràng buộc NOT NULL tường minh. ID đối tượng và ràng buộc dữ liệu được giữ nguyên.'}
p=Path('docs/releases/next.md');s=p.read_text(encoding='utf-8');assert set(old)==set(notes)
for code,msg in old.items():assert s.count(msg)==1;s=s.replace(msg,notes[code],1)
before=s
for msg in notes.values():before=before.replace('\n\n- '+msg,'',1)
proof=json.loads((E/'release-notes-proof.json').read_text(encoding='utf-8'));assert hashlib.sha256(before.encode()).hexdigest()==proof['previousBytesRecoveredSha256']
p.write_text(s,encoding='utf-8',newline='\n');proof.update(currentSha256=hashlib.sha256(p.read_bytes()).hexdigest(),explicitNotNullPreserved=True);(E/'release-notes-proof.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8',newline='\n')
p=Path('resources/guides/file-primary-key-schema-20261102/README.ko.md');s=p.read_text(encoding='utf-8').replace('노출하면 WFS1.0·1.1·2.0의 공개 XSD에서 `fid`는 `xsd:long`, `minOccurs="0"`, `maxOccurs="1"`, `nillable="true"`로 선언됩니다.','노출하면 WFS1.0·1.1·2.0의 공개 XSD에서 `fid`는 `xsd:long`입니다. 명시적 NOT NULL이 없으면 `minOccurs="0"`, `maxOccurs="1"`, `nillable="true"`로 선언되며, 원본에 NOT NULL을 명시하면 `minOccurs="1"`, `nillable="false"`를 유지합니다.');p.write_text(s,encoding='utf-8',newline='\n')
