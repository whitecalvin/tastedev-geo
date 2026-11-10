from pathlib import Path
import re

notes = {
    'ko': 'PostGIS 문자 복합키의 공백·쉼표·Unicode를 조회와 편집에서 보존하고, WFS 2.0 ID 조회 및 저장 응답 ID 복원 오류를 수정했습니다.',
    'en': 'PostGIS composite text keys retain spaces, commas and Unicode during queries and editing; WFS 2.0 ID queries and ID decoding in save responses are corrected.',
    'ja': 'PostGISの文字列複合キーに含まれる空白・カンマ・Unicodeを検索と編集で保持し、WFS 2.0のID検索と保存応答のID復元を修正しました。',
    'zh': '查询和编辑时保留 PostGIS 文本复合键中的空格、逗号和 Unicode，并修复 WFS 2.0 ID 查询及保存响应的 ID 解码。',
    'zh-hant': '查詢和編輯時保留 PostGIS 文字複合鍵中的空格、逗號和 Unicode，並修正 WFS 2.0 ID 查詢及儲存回應的 ID 解碼。',
    'de': 'PostGIS-Verbundschlüssel aus Text behalten Leerzeichen, Kommas und Unicode bei Abfragen und Bearbeitungen. WFS-2.0-ID-Abfragen und die ID-Dekodierung in Speicherantworten wurden korrigiert.',
    'fr': 'Les clés composites textuelles PostGIS conservent les espaces, virgules et caractères Unicode lors des requêtes et modifications. Les requêtes par ID WFS 2.0 et le décodage des ID des réponses de sauvegarde sont corrigés.',
    'es': 'Las claves compuestas de texto de PostGIS conservan espacios, comas y Unicode al consultar y editar. Se corrigen las consultas por ID de WFS 2.0 y la decodificación de ID en las respuestas de guardado.',
    'pt': 'As chaves compostas de texto do PostGIS preservam espaços, vírgulas e Unicode nas consultas e edições. Foram corrigidas as consultas por ID do WFS 2.0 e a descodificação dos ID nas respostas de gravação.',
    'it': 'Le chiavi composite testuali PostGIS mantengono spazi, virgole e Unicode nelle query e nelle modifiche. Corrette le query per ID WFS 2.0 e la decodifica degli ID nelle risposte di salvataggio.',
    'ru': 'Пробелы, запятые и Unicode в текстовых составных ключах PostGIS сохраняются при запросах и редактировании. Исправлены запросы по ID WFS 2.0 и декодирование ID в ответах сохранения.',
    'uk': 'Пробіли, коми та Unicode у текстових складених ключах PostGIS зберігаються під час запитів і редагування. Виправлено запити за ID WFS 2.0 та декодування ID у відповідях збереження.',
    'pl': 'Tekstowe klucze złożone PostGIS zachowują spacje, przecinki i Unicode podczas zapytań i edycji. Poprawiono zapytania WFS 2.0 według ID oraz dekodowanie ID w odpowiedziach zapisu.',
    'cs': 'Textové složené klíče PostGIS zachovávají při dotazech a úpravách mezery, čárky a Unicode. Opraveny dotazy WFS 2.0 podle ID a dekódování ID v odpovědích na uložení.',
    'hu': 'A PostGIS szöveges összetett kulcsai lekérdezés és szerkesztés közben megőrzik a szóközöket, vesszőket és Unicode-karaktereket. Javítottuk a WFS 2.0 azonosító szerinti lekérdezéseit és a mentési válaszok azonosítóinak dekódolását.',
    'ro': 'Cheile compuse textuale PostGIS păstrează spațiile, virgulele și Unicode la interogare și editare. Au fost corectate interogările WFS 2.0 după ID și decodificarea ID-urilor din răspunsurile de salvare.',
    'nl': 'Samengestelde tekstsleutels van PostGIS behouden spaties, komma’s en Unicode bij opvragen en bewerken. WFS 2.0-query’s op ID en ID-decodering in opslagantwoorden zijn gecorrigeerd.',
    'sv': 'Sammansatta textnycklar i PostGIS behåller blanksteg, kommatecken och Unicode vid frågor och redigering. WFS 2.0-frågor efter ID och avkodning av ID i sparningssvar har rättats.',
    'da': 'Sammensatte tekstnøgler i PostGIS bevarer mellemrum, kommaer og Unicode ved forespørgsler og redigering. WFS 2.0-forespørgsler efter ID og afkodning af ID i gemmesvar er rettet.',
    'nb': 'Sammensatte tekstnøkler i PostGIS bevarer mellomrom, kommaer og Unicode ved spørringer og redigering. WFS 2.0-spørringer etter ID og dekoding av ID i lagringssvar er rettet.',
    'fi': 'PostGISin yhdistettyjen tekstiavainten välilyönnit, pilkut ja Unicode säilyvät kyselyissä ja muokkauksessa. WFS 2.0:n ID-kyselyt ja tallennusvastausten ID-tunnusten purku on korjattu.',
    'el': 'Τα σύνθετα κλειδιά κειμένου PostGIS διατηρούν κενά, κόμματα και Unicode σε ερωτήματα και επεξεργασία. Διορθώθηκαν τα ερωτήματα WFS 2.0 βάσει ID και η αποκωδικοποίηση ID στις αποκρίσεις αποθήκευσης.',
    'tr': 'PostGIS bileşik metin anahtarlarındaki boşluklar, virgüller ve Unicode sorgulama ve düzenleme sırasında korunur. WFS 2.0 kimlik sorguları ve kaydetme yanıtlarındaki kimlik çözümlemesi düzeltildi.',
    'id': 'Kunci teks gabungan PostGIS mempertahankan spasi, koma, dan Unicode saat kueri dan penyuntingan. Kueri ID WFS 2.0 dan dekode ID dalam respons penyimpanan telah diperbaiki.',
    'vi': 'Khóa văn bản ghép PostGIS giữ nguyên dấu cách, dấu phẩy và Unicode khi truy vấn và chỉnh sửa. Đã sửa truy vấn ID WFS 2.0 và giải mã ID trong phản hồi lưu.',
}
p = Path('docs/releases/next.md')
old = p.read_text(encoding='utf-8')
new = old
for language, note in notes.items():
    heading = '## 이번 판에서 달라진 것' if language == 'ko' else f"## What's new [{language}]"
    assert new.count(heading+'\n') == 1
    if '- '+note not in new:
        new = new.replace(heading+'\n', heading+'\n\n- '+note+'\n', 1)
assert all(line in new for line in old.splitlines() if line.startswith('- ')), 'Existing notes must remain'
p.write_text(new, encoding='utf-8', newline='\n')
print(f'Actual literal-ID fix merged into {len(notes)} language sections; prior notes preserved')
