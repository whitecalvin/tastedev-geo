"""Add only the implemented WFS insertion fix to all existing release languages."""
from pathlib import Path
import re

p = Path('docs/releases/next.md')
notes = {
    'ko': 'WFS 1.0·1.1 삽입의 fid 속성과 점이 포함된 레이어 이름의 기존 복합키 ID 처리를 수정했습니다.',
    'en': 'Fixed the fid attribute in WFS 1.0/1.1 inserts and existing composite IDs for layer names containing dots.',
    'ja': 'WFS 1.0・1.1 挿入の fid 属性と、ドットを含むレイヤー名の既存複合キー ID の処理を修正しました。',
    'zh': '修复了 WFS 1.0/1.1 插入的 fid 属性处理，以及名称含点的图层使用现有复合键 ID 时的问题。',
    'zh-hant': '修正 WFS 1.0/1.1 新增的 fid 屬性處理，以及名稱含點的圖層使用既有複合鍵 ID 時的問題。',
    'de': 'Die Verarbeitung des fid-Attributs beim Einfügen mit WFS 1.0/1.1 und bestehender zusammengesetzter IDs bei Layernamen mit Punkten wurde korrigiert.',
    'fr': 'Correction de l’attribut fid lors des insertions WFS 1.0/1.1 et des identifiants composites existants pour les noms de couches contenant des points.',
    'es': 'Se corrigieron el atributo fid en inserciones WFS 1.0/1.1 y los ID compuestos existentes de capas cuyos nombres contienen puntos.',
    'pt': 'Corrigido o atributo fid nas inserções WFS 1.0/1.1 e o tratamento de IDs compostos existentes em nomes de camadas com pontos.',
    'it': 'Corretti l’attributo fid negli inserimenti WFS 1.0/1.1 e gli ID composti esistenti per i nomi dei layer contenenti punti.',
    'ru': 'Исправлена обработка атрибута fid при вставке WFS 1.0/1.1 и существующих составных ID для слоёв с точками в имени.',
    'uk': 'Виправлено обробку атрибута fid під час вставлення WFS 1.0/1.1 і наявних складених ID для шарів із крапками в назві.',
    'pl': 'Poprawiono obsługę atrybutu fid przy wstawianiu WFS 1.0/1.1 oraz istniejących identyfikatorów złożonych warstw z kropkami w nazwie.',
    'cs': 'Opravena obsluha atributu fid při vkládání WFS 1.0/1.1 a existujících složených ID u vrstev s tečkami v názvu.',
    'hu': 'Javítottuk a WFS 1.0/1.1 beszúrások fid attribútumát és a pontot tartalmazó rétegnevek meglévő összetett azonosítóinak kezelését.',
    'ro': 'S-a corectat tratarea atributului fid la inserările WFS 1.0/1.1 și a ID-urilor compuse existente pentru straturi cu puncte în nume.',
    'nl': 'De verwerking van het fid-attribuut bij WFS 1.0/1.1-invoegingen en bestaande samengestelde ID’s voor laagnamen met punten is gecorrigeerd.',
    'sv': 'Hanteringen av fid-attributet vid WFS 1.0/1.1-infogningar och befintliga sammansatta ID:n för lagernamn med punkter har korrigerats.',
    'da': 'Rettet håndtering af fid-attributten ved WFS 1.0/1.1-indsættelser og eksisterende sammensatte ID’er for lagnavne med punktummer.',
    'nb': 'Rettet håndtering av fid-attributtet ved WFS 1.0/1.1-innsettinger og eksisterende sammensatte ID-er for lagnavn med punktum.',
    'fi': 'Korjattu WFS 1.0/1.1 -lisäysten fid-attribuutin ja pisteitä sisältävien tasojen olemassa olevien yhdistelmätunnusten käsittely.',
    'el': 'Διορθώθηκε η διαχείριση του γνωρίσματος fid στις εισαγωγές WFS 1.0/1.1 και των υπαρχόντων σύνθετων ID για ονόματα επιπέδων με τελείες.',
    'tr': 'WFS 1.0/1.1 eklemelerinde fid özniteliği ve adında nokta bulunan katmanların mevcut bileşik kimliklerinin işlenmesi düzeltildi.',
    'id': 'Memperbaiki atribut fid pada penyisipan WFS 1.0/1.1 dan pemrosesan ID gabungan yang ada untuk nama lapisan yang mengandung titik.',
    'vi': 'Đã sửa cách xử lý thuộc tính fid khi chèn bằng WFS 1.0/1.1 và ID khóa ghép hiện có cho tên lớp chứa dấu chấm.',
}
text = p.read_text(encoding='utf-8')
sections = re.split(r'(?=^## )', text, flags=re.M)
seen = set()
for index, section in enumerate(sections):
    heading = section.split('\n', 1)[0]
    if heading == '## 이번 판에서 달라진 것':
        language = 'ko'
    else:
        match = re.fullmatch(r"## What's new \[([^]]+)\]", heading)
        if not match:
            continue
        language = match[1]
    note = '- ' + notes[language]
    if note not in section:
        sections[index] = section.replace(heading + '\n', heading + '\n\n' + note + '\n', 1)
    seen.add(language)
assert seen == set(notes)
p.write_text(''.join(sections), encoding='utf-8', newline='\n')
print('Updated implemented WFS insertion note in 25 existing language sections.')
