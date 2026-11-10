"""Append the actual identifier safety change without replacing other release notes."""
from pathlib import Path
import re

root = Path.cwd()
translations = {
    'ko': 'PostGIS 피처 추가에서 다시 조회할 수 없는 ID와 WFS 공개 ID 길이 초과를 저장 전에 차단합니다.',
    'en': 'PostGIS inserts now reject IDs that cannot be queried again and oversized public WFS IDs before committing.',
    'ja': 'PostGIS の追加時に、再検索できない ID と長すぎる WFS 公開 ID をコミット前に拒否します。',
    'zh': 'PostGIS 新增要素时，在提交前拒绝无法再次查询的 ID 和超长的 WFS 公开 ID。',
    'zh-hant': 'PostGIS 新增圖徵時，在提交前拒絕無法再次查詢的 ID 與過長的 WFS 公開 ID。',
    'de': 'PostGIS-Einfügungen weisen nicht erneut abfragbare IDs und zu lange öffentliche WFS-IDs vor dem Commit zurück.',
    'fr': 'Les insertions PostGIS refusent avant validation les identifiants impossibles à rechercher et les identifiants WFS publics trop longs.',
    'es': 'Las inserciones PostGIS rechazan antes de confirmar los ID que no se pueden volver a consultar y los ID públicos WFS demasiado largos.',
    'pt': 'As inserções PostGIS rejeitam antes da confirmação IDs que não podem ser consultados novamente e IDs públicos WFS demasiado longos.',
    'it': 'Gli inserimenti PostGIS rifiutano prima del commit gli ID non più interrogabili e gli ID WFS pubblici troppo lunghi.',
    'ru': 'При добавлении в PostGIS до фиксации отклоняются ID, недоступные для повторного запроса, и слишком длинные публичные ID WFS.',
    'uk': 'Під час додавання в PostGIS до фіксації відхиляються ID, недоступні для повторного запиту, і надто довгі публічні ID WFS.',
    'pl': 'Wstawianie w PostGIS odrzuca przed zatwierdzeniem identyfikatory, których nie można ponownie wyszukać, i zbyt długie publiczne identyfikatory WFS.',
    'cs': 'Vkládání do PostGIS před potvrzením odmítá ID, která nelze znovu vyhledat, a příliš dlouhá veřejná ID WFS.',
    'hu': 'A PostGIS beszúrás mentés előtt elutasítja az újra le nem kérdezhető és a túl hosszú nyilvános WFS-azonosítókat.',
    'ro': 'Inserările PostGIS resping înainte de confirmare ID-urile care nu pot fi interogate din nou și ID-urile WFS publice prea lungi.',
    'nl': 'PostGIS-invoegingen weigeren vóór vastlegging ID’s die niet opnieuw opvraagbaar zijn en te lange openbare WFS-ID’s.',
    'sv': 'PostGIS-infogningar avvisar ID:n som inte kan sökas igen och för långa offentliga WFS-ID:n innan ändringen sparas.',
    'da': 'PostGIS-indsættelser afviser ID’er, der ikke kan forespørges igen, og for lange offentlige WFS-ID’er før lagring.',
    'nb': 'PostGIS-innsettinger avviser ID-er som ikke kan slås opp igjen, og for lange offentlige WFS-ID-er før lagring.',
    'fi': 'PostGIS-lisäykset hylkäävät ennen tallennusta tunnukset, joita ei voi hakea uudelleen, sekä liian pitkät julkiset WFS-tunnukset.',
    'el': 'Οι εισαγωγές PostGIS απορρίπτουν πριν από την καταχώριση ID που δεν μπορούν να αναζητηθούν ξανά και υπερβολικά μεγάλα δημόσια ID WFS.',
    'tr': 'PostGIS eklemeleri, yeniden sorgulanamayan kimlikleri ve çok uzun genel WFS kimliklerini işlem tamamlanmadan reddeder.',
    'id': 'Penyisipan PostGIS menolak ID yang tidak dapat dicari kembali dan ID WFS publik yang terlalu panjang sebelum komit.',
    'vi': 'Thao tác thêm PostGIS từ chối ID không thể truy vấn lại và ID WFS công khai quá dài trước khi xác nhận giao dịch.',
}
path = root / 'docs/releases/next.md'
text = path.read_text(encoding='utf-8')
sections = re.split(r'(?=^## )', text, flags=re.M)
seen = set()
for i, section in enumerate(sections):
    if section.startswith('## 이번 판에서 달라진 것'):
        language = 'ko'
    else:
        match = re.match(r"## What's new \[([^]]+)\]", section)
        if not match:
            continue
        language = match[1]
    bullet = '- ' + translations[language]
    if bullet not in section.splitlines():
        sections[i] = section.rstrip() + '\n' + bullet + '\n\n'
    seen.add(language)
assert seen == set(translations)
path.write_text(''.join(sections).rstrip()+'\n', encoding='utf-8', newline='\n')
print('Actual identifier safety change merged into all 25 release sections.')
