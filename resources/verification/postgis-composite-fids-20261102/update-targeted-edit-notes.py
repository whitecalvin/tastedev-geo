"""Merge the actual targeted edit recovery source fix into existing release notes."""
from pathlib import Path
import re

notes = {
    'ko': '여러 저장소가 연결된 환경에서 선택한 레이어의 저장 준비와 결과 조회가 잘못 차단되던 문제를 수정했습니다.',
    'en': 'Fixed edit preparation and result lookup being incorrectly blocked for a selected layer when multiple stores are connected.',
    'ja': '複数のストアが接続されている場合に、選択したレイヤーの保存準備と結果照会が誤ってブロックされる問題を修正しました。',
    'zh': '修复了连接多个存储时，所选图层的保存准备和结果查询被错误阻止的问题。',
    'zh-hant': '修正連接多個儲存區時，所選圖層的儲存準備與結果查詢遭錯誤阻擋的問題。',
    'de': 'Die fälschliche Blockierung der Speichervorbereitung und Ergebnisabfrage für den gewählten Layer bei mehreren verbundenen Datenspeichern wurde behoben.',
    'fr': 'Correction du blocage incorrect de la préparation d’enregistrement et de la consultation du résultat pour la couche sélectionnée lorsque plusieurs stockages sont connectés.',
    'es': 'Se corrigió el bloqueo incorrecto de la preparación del guardado y la consulta del resultado de una capa seleccionada al conectar varios almacenes.',
    'pt': 'Corrigido o bloqueio indevido da preparação para salvar e da consulta de resultados da camada selecionada quando há vários armazenamentos conectados.',
    'it': 'Corretto il blocco errato della preparazione del salvataggio e della consultazione del risultato del layer selezionato con più archivi collegati.',
    'ru': 'Исправлена ошибочная блокировка подготовки сохранения и просмотра результата выбранного слоя при подключении нескольких хранилищ.',
    'uk': 'Виправлено помилкове блокування підготовки збереження та перегляду результату вибраного шару за підключення кількох сховищ.',
    'pl': 'Poprawiono błędne blokowanie przygotowania zapisu i sprawdzania wyniku dla wybranej warstwy przy podłączeniu wielu magazynów.',
    'cs': 'Opraveno chybné blokování přípravy uložení a dotazu na výsledek vybrané vrstvy při připojení více úložišť.',
    'hu': 'Javítottuk a kiválasztott réteg mentés-előkészítésének és eredménylekérdezésének téves blokkolását több csatlakoztatott adattár esetén.',
    'ro': 'S-a corectat blocarea eronată a pregătirii salvării și a consultării rezultatului stratului selectat când sunt conectate mai multe depozite.',
    'nl': 'Onjuiste blokkering van opslagvoorbereiding en resultaatopvraging voor de geselecteerde laag bij meerdere verbonden opslagbronnen is verholpen.',
    'sv': 'Felaktig blockering av förberedelse för sparande och resultatuppslagning för det valda lagret med flera anslutna datalager har rättats.',
    'da': 'Rettet fejlagtig blokering af klargøring til lagring og resultatopslag for det valgte lag ved flere tilsluttede datalagre.',
    'nb': 'Rettet feilaktig blokkering av lagringsforberedelse og resultatoppslag for valgt lag når flere datalagre er tilkoblet.',
    'fi': 'Korjattu valitun tason tallennuksen valmistelun ja tuloksen haun virheellinen esto, kun useita tietovarastoja on yhdistetty.',
    'el': 'Διορθώθηκε ο εσφαλμένος αποκλεισμός της προετοιμασίας αποθήκευσης και της αναζήτησης αποτελέσματος για το επιλεγμένο επίπεδο όταν συνδέονται πολλοί χώροι δεδομένων.',
    'tr': 'Birden fazla veri deposu bağlıyken seçili katmanın kaydetme hazırlığının ve sonuç sorgusunun yanlışlıkla engellenmesi düzeltildi.',
    'id': 'Memperbaiki pemblokiran yang keliru pada persiapan penyimpanan dan pencarian hasil lapisan terpilih saat beberapa penyimpanan terhubung.',
    'vi': 'Đã sửa lỗi chặn nhầm bước chuẩn bị lưu và tra cứu kết quả của lớp đã chọn khi kết nối nhiều kho dữ liệu.',
}
p = Path('docs/releases/next.md')
sections = re.split(r'(?=^## )', p.read_text(encoding='utf-8'), flags=re.M)
seen = set()
for i, section in enumerate(sections):
    heading = section.split('\n', 1)[0]
    match = re.fullmatch(r"## What's new \[([^]]+)\]", heading)
    language = 'ko' if heading == '## 이번 판에서 달라진 것' else match[1] if match else None
    if language is None:
        continue
    note = '- ' + notes[language]
    if note not in section:
        sections[i] = section.replace(heading + '\n', heading + '\n\n' + note + '\n', 1)
    seen.add(language)
assert seen == set(notes)
p.write_text(''.join(sections), encoding='utf-8', newline='\n')
print('Targeted save preparation/result lookup source note merged in all 25 languages.')
