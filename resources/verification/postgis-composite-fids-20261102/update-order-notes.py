from pathlib import Path
import re

notes = {
    'ko':'WFS 스키마와 GML 응답에서 원본 속성 순서를 보존하도록 수정했습니다.',
    'en':'WFS schemas and GML responses now preserve the source attribute order.',
    'ja':'WFS スキーマと GML 応答で元の属性順を保持するよう修正しました。',
    'zh':'修复 WFS 模式和 GML 响应未保留原始属性顺序的问题。',
    'zh-hant':'修正 WFS 結構描述與 GML 回應未保留原始屬性順序的問題。',
    'de':'WFS-Schemas und GML-Antworten behalten jetzt die ursprüngliche Attributreihenfolge bei.',
    'fr':'Les schémas WFS et les réponses GML conservent désormais l’ordre des attributs source.',
    'es':'Los esquemas WFS y las respuestas GML conservan ahora el orden original de los atributos.',
    'pt':'Os esquemas WFS e as respostas GML preservam agora a ordem original dos atributos.',
    'it':'Gli schemi WFS e le risposte GML mantengono ora l’ordine originale degli attributi.',
    'ru':'Схемы WFS и ответы GML теперь сохраняют исходный порядок атрибутов.',
    'uk':'Схеми WFS і відповіді GML тепер зберігають початковий порядок атрибутів.',
    'pl':'Schematy WFS i odpowiedzi GML zachowują teraz źródłową kolejność atrybutów.',
    'cs':'Schémata WFS a odpovědi GML nyní zachovávají původní pořadí atributů.',
    'hu':'A WFS-sémák és a GML-válaszok most megőrzik az attribútumok eredeti sorrendjét.',
    'ro':'Schemele WFS și răspunsurile GML păstrează acum ordinea originală a atributelor.',
    'nl':'WFS-schema’s en GML-antwoorden behouden nu de oorspronkelijke attribuutvolgorde.',
    'sv':'WFS-scheman och GML-svar bevarar nu attributens ursprungliga ordning.',
    'da':'WFS-skemaer og GML-svar bevarer nu attributternes oprindelige rækkefølge.',
    'nb':'WFS-skjemaer og GML-svar bevarer nå attributtenes opprinnelige rekkefølge.',
    'fi':'WFS-skeemat ja GML-vastaukset säilyttävät nyt attribuuttien alkuperäisen järjestyksen.',
    'el':'Τα σχήματα WFS και οι αποκρίσεις GML διατηρούν πλέον την αρχική σειρά γνωρισμάτων.',
    'tr':'WFS şemaları ve GML yanıtları artık kaynak öznitelik sırasını korur.',
    'id':'Skema WFS dan respons GML kini mempertahankan urutan atribut sumber.',
    'vi':'Lược đồ WFS và phản hồi GML hiện giữ nguyên thứ tự thuộc tính nguồn.',
}
path = Path.cwd()/'docs/releases/next.md'
parts = re.split(r'(?=^## )',path.read_text(encoding='utf-8'),flags=re.M)
seen = set()
for i,part in enumerate(parts):
    match = re.match(r"## What's new \[([^]]+)\]",part)
    language = match[1] if match else 'ko' if part.startswith('## 이번 판에서 달라진 것') else None
    if language is None:
        continue
    bullet = '- '+notes[language]
    if bullet not in part.splitlines():
        parts[i] = part.rstrip()+'\n'+bullet+'\n\n'
    seen.add(language)
assert seen == set(notes)
path.write_text(''.join(parts).rstrip()+'\n',encoding='utf-8',newline='\n')
print('Actual WFS schema/GML ordering change merged into all25 release sections.')
