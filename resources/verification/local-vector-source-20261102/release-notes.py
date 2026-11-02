from pathlib import Path
R=Path.cwd();p=R/'docs/releases/next.md';text=p.read_text(encoding='utf-8')
notes={
'ko':'Shapefile·GeoPackage 원본이나 보조 파일이 바뀌면 이전 스키마의 조회를 차단하고, 진행 중 조회에 서로 다른 파일 버전이 섞이지 않도록 수정했습니다.',
'en':'Shapefile and GeoPackage reads now keep a consistent file version and block stale-schema requests when source or sidecar files change.',
'ja':'Shapefile・GeoPackage の読み取りでファイルの版を統一し、原本や補助ファイルが変わった場合は古いスキーマでの要求を拒否するよう修正しました。',
'zh-CN':'Shapefile 和 GeoPackage 读取现在保持一致的文件版本；源文件或辅助文件发生变化时，将阻止使用旧模式的请求。',
'zh-TW':'Shapefile 與 GeoPackage 讀取現在維持一致的檔案版本；來源或輔助檔案變更時，會阻擋使用舊結構的請求。',
'de':'Shapefile- und GeoPackage-Abfragen verwenden jetzt eine einheitliche Dateiversion und blockieren Anfragen mit veraltetem Schema, wenn sich Quell- oder Begleitdateien ändern.',
'fr':'Les lectures Shapefile et GeoPackage conservent une version cohérente des fichiers et bloquent les requêtes sur un schéma périmé lorsque la source ou ses fichiers annexes changent.',
'es':'Las lecturas Shapefile y GeoPackage mantienen una versión coherente de los archivos y bloquean solicitudes con esquemas obsoletos cuando cambian los archivos originales o auxiliares.',
'pt':'As leituras de Shapefile e GeoPackage mantêm uma versão consistente dos arquivos e bloqueiam solicitações com esquema desatualizado quando a origem ou os arquivos auxiliares mudam.',
'it':'Le letture Shapefile e GeoPackage mantengono una versione coerente dei file e bloccano le richieste con schema obsoleto quando cambiano i file di origine o ausiliari.',
'ru':'Чтение Shapefile и GeoPackage теперь использует согласованную версию файлов и блокирует запросы с устаревшей схемой при изменении исходных или вспомогательных файлов.',
'ar':'تحافظ قراءة Shapefile وGeoPackage على إصدار متسق للملفات وتمنع الطلبات ذات المخطط القديم عند تغيير الملفات المصدرية أو المساعدة.',
'hi':'Shapefile और GeoPackage रीड अब फ़ाइल का एक संगत संस्करण रखते हैं और स्रोत या सहायक फ़ाइल बदलने पर पुराने स्कीमा वाले अनुरोध रोकते हैं।',
'id':'Pembacaan Shapefile dan GeoPackage kini mempertahankan versi berkas yang konsisten dan memblokir permintaan dengan skema lama saat berkas sumber atau pendamping berubah.',
'vi':'Việc đọc Shapefile và GeoPackage giờ giữ phiên bản tệp nhất quán và chặn yêu cầu dùng lược đồ cũ khi tệp nguồn hoặc tệp phụ thay đổi.',
'th':'การอ่าน Shapefile และ GeoPackage ใช้ไฟล์รุ่นเดียวกันอย่างสอดคล้อง และปฏิเสธคำขอที่ใช้สคีมาเก่าเมื่อไฟล์ต้นทางหรือไฟล์ประกอบเปลี่ยนแปลง',
'tr':'Shapefile ve GeoPackage okumaları artık tutarlı bir dosya sürümü kullanır ve kaynak veya yardımcı dosyalar değiştiğinde eski şemalı istekleri engeller.',
'pl':'Odczyt Shapefile i GeoPackage zachowuje teraz spójną wersję plików i blokuje żądania ze starym schematem po zmianie plików źródłowych lub pomocniczych.',
'uk':'Читання Shapefile і GeoPackage тепер використовує узгоджену версію файлів і блокує запити із застарілою схемою після зміни вихідних або допоміжних файлів.',
'nl':'Shapefile- en GeoPackage-leesacties gebruiken nu een consistente bestandsversie en blokkeren verzoeken met een verouderd schema wanneer bron- of hulpbestanden veranderen.',
'sv':'Läsning av Shapefile och GeoPackage använder nu en konsekvent filversion och blockerar förfrågningar med gamla scheman när käll- eller sidofiler ändras.',
'cs':'Čtení Shapefile a GeoPackage nyní zachovává konzistentní verzi souborů a při změně zdrojových či doprovodných souborů blokuje požadavky se zastaralým schématem.',
'fi':'Shapefile- ja GeoPackage-luku käyttää nyt yhtenäistä tiedostoversiota ja estää vanhentuneen skeeman pyynnöt, kun lähde- tai aputiedostot muuttuvat.',
'da':'Læsning af Shapefile og GeoPackage bruger nu en ensartet filversion og blokerer anmodninger med forældet skema, når kilde- eller hjælpefiler ændres.',
'nb':'Lesing av Shapefile og GeoPackage bruker nå en konsekvent filversjon og blokkerer forespørsler med gammelt skjema når kilde- eller hjelpefiler endres.'}
import re
notes.update({'zh':notes['zh-CN'],'zh-hant':notes['zh-TW'],
'hu':'A Shapefile és GeoPackage olvasása most egységes fájlverziót használ, és a forrás- vagy kísérőfájlok változásakor blokkolja az elavult sémájú kéréseket.',
'el':'Η ανάγνωση Shapefile και GeoPackage διατηρεί πλέον συνεπή έκδοση αρχείων και αποκλείει αιτήματα με παλιό σχήμα όταν αλλάζουν τα αρχεία πηγής ή τα συνοδευτικά αρχεία.',
'ro':'Citirea Shapefile și GeoPackage păstrează acum o versiune coerentă a fișierelor și blochează cererile cu schemă învechită când se modifică sursa sau fișierele auxiliare.'})
headers=re.findall(r"^## What's new \[([^]]+)\]$",text,re.M)
assert set(headers)<=notes.keys(),set(headers)-notes.keys()
for lang in ['ko']+headers:
 marker='## 이번 판에서 달라진 것' if lang=='ko' else "## What's new ["+lang+']'
 assert marker+'\n\n- '+notes[lang] not in text
 text=text.replace(marker+'\n',marker+'\n\n- '+notes[lang]+'\n',1)
p.write_text(text,encoding='utf-8',newline='\n');print('Release note sections:',len(headers)+1)
