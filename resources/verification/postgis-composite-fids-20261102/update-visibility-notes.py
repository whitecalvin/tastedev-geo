from pathlib import Path
import json, re

root = Path.cwd()
words = {
    'ko': ('기본키를 속성으로 표시', 'PostGIS 저장소를 등록·수정할 때 기본키 속성의 표시 여부를 선택할 수 있습니다.'),
    'en': ('Show primary keys as attributes', 'Choose whether primary key attributes are shown when registering or updating a PostGIS store.'),
    'ja': ('主キーを属性として表示', 'PostGIS ストアの登録・更新時に、主キー属性を表示するか選べます。'),
    'zh': ('将主键显示为属性', '注册或修改 PostGIS 存储时可选择是否显示主键属性。'),
    'zh-hant': ('將主鍵顯示為屬性', '註冊或修改 PostGIS 儲存區時可選擇是否顯示主鍵屬性。'),
    'de': ('Primärschlüssel als Attribute anzeigen', 'Beim Registrieren oder Aktualisieren eines PostGIS-Speichers können Primärschlüsselattribute ein- oder ausgeblendet werden.'),
    'fr': ('Afficher les clés primaires comme attributs', 'Choisissez si les attributs de clé primaire sont affichés lors de la création ou de la modification d’un stockage PostGIS.'),
    'es': ('Mostrar claves primarias como atributos', 'Al registrar o modificar un almacén PostGIS, puede elegir si se muestran los atributos de clave primaria.'),
    'pt': ('Mostrar chaves primárias como atributos', 'Ao registar ou atualizar um armazenamento PostGIS, pode escolher se os atributos de chave primária são apresentados.'),
    'it': ('Mostra le chiavi primarie come attributi', 'Durante la registrazione o modifica di un archivio PostGIS è possibile scegliere se mostrare gli attributi della chiave primaria.'),
    'ru': ('Показывать первичные ключи как атрибуты', 'При регистрации или изменении хранилища PostGIS можно выбрать, показывать ли атрибуты первичного ключа.'),
    'uk': ('Показувати первинні ключі як атрибути', 'Під час реєстрації або зміни сховища PostGIS можна вибрати, чи показувати атрибути первинного ключа.'),
    'pl': ('Pokaż klucze główne jako atrybuty', 'Podczas rejestrowania lub aktualizacji magazynu PostGIS można wybrać widoczność atrybutów klucza głównego.'),
    'cs': ('Zobrazit primární klíče jako atributy', 'Při registraci nebo úpravě úložiště PostGIS lze zvolit zobrazení atributů primárního klíče.'),
    'hu': ('Elsődleges kulcsok megjelenítése attribútumként', 'PostGIS-tároló regisztrálásakor vagy módosításakor kiválasztható az elsődleges kulcs attribútumainak láthatósága.'),
    'ro': ('Afișează cheile primare ca atribute', 'La înregistrarea sau modificarea unui depozit PostGIS puteți alege dacă sunt afișate atributele cheii primare.'),
    'nl': ('Primaire sleutels als attributen tonen', 'Kies bij het registreren of wijzigen van een PostGIS-opslag of primaire sleutelattributen worden getoond.'),
    'sv': ('Visa primärnycklar som attribut', 'Välj om primärnyckelattribut ska visas när ett PostGIS-datalager registreras eller uppdateras.'),
    'da': ('Vis primærnøgler som attributter', 'Vælg, om primærnøgleattributter vises ved registrering eller opdatering af et PostGIS-datalager.'),
    'nb': ('Vis primærnøkler som attributter', 'Velg om primærnøkkelattributter skal vises når et PostGIS-datalager registreres eller oppdateres.'),
    'fi': ('Näytä pääavaimet attribuutteina', 'PostGIS-tietovarastoa rekisteröitäessä tai muokattaessa voi valita pääavainattribuuttien näkyvyyden.'),
    'el': ('Εμφάνιση πρωτευόντων κλειδιών ως γνωρίσματα', 'Κατά την καταχώριση ή ενημέρωση αποθήκης PostGIS μπορείτε να επιλέξετε αν εμφανίζονται τα γνωρίσματα του πρωτεύοντος κλειδιού.'),
    'tr': ('Birincil anahtarları öznitelik olarak göster', 'PostGIS deposunu kaydederken veya güncellerken birincil anahtar özniteliklerinin görünürlüğünü seçebilirsiniz.'),
    'id': ('Tampilkan kunci utama sebagai atribut', 'Pilih apakah atribut kunci utama ditampilkan saat mendaftarkan atau memperbarui penyimpanan PostGIS.'),
    'vi': ('Hiển thị khóa chính dưới dạng thuộc tính', 'Có thể chọn hiển thị thuộc tính khóa chính khi đăng ký hoặc cập nhật kho PostGIS.'),
}
key = words['ko'][0]
for language, (label, _) in words.items():
    if language == 'ko':
        continue
    path = root/'apps/admin/lib/i18n/messages'/f'{language}.json'
    data = json.loads(path.read_text(encoding='utf-8'))
    data[key] = label
    path.write_text(json.dumps(data,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
path = root/'docs/releases/next.md'
parts = re.split(r'(?=^## )',path.read_text(encoding='utf-8'),flags=re.M)
seen = set()
for i, part in enumerate(parts):
    match = re.match(r"## What's new \[([^]]+)\]",part)
    language = match[1] if match else 'ko' if part.startswith('## 이번 판에서 달라진 것') else None
    if language is None:
        continue
    bullet = '- '+words[language][1]
    if bullet not in part.splitlines():
        parts[i] = part.rstrip()+'\n'+bullet+'\n\n'
    seen.add(language)
assert seen == set(words)
path.write_text(''.join(parts).rstrip()+'\n',encoding='utf-8',newline='\n')
print('Key visibility label and actual feature note merged into all25 languages.')
