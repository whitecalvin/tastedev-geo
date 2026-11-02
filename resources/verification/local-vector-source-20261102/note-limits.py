from pathlib import Path
import re
p=Path.cwd()/'docs/releases/next.md';text=p.read_text(encoding='utf-8')
limits={
'ko':'로컬 벡터 원본 묶음은 스토어당 합계 2 GiB까지 지원하며 초과 시 거부합니다.',
'en':'Local vector source bundles are limited to 2 GiB per store; larger bundles are rejected.',
'ja':'ローカルベクターの原本一式はストアごとに合計 2 GiB まで対応し、超過する場合は拒否します。',
'zh':'每个存储的本地矢量源文件集合最多为 2 GiB，超出时将拒绝加载。',
'zh-hant':'每個存放區的本機向量來源檔案集合最多為 2 GiB，超出時會拒絕載入。',
'de':'Lokale Vektorquelldateien sind pro Datenspeicher auf insgesamt 2 GiB begrenzt; größere Dateisätze werden abgelehnt.',
'fr':'Les ensembles de sources vectorielles locales sont limités à 2 Gio par entrepôt ; les ensembles plus volumineux sont refusés.',
'es':'Los conjuntos de archivos vectoriales locales se limitan a 2 GiB por almacén; los de mayor tamaño se rechazan.',
'pt':'Os conjuntos de arquivos vetoriais locais têm limite de 2 GiB por armazenamento; conjuntos maiores são recusados.',
'it':'I file sorgente vettoriali locali sono limitati a 2 GiB complessivi per archivio; gli insiemi più grandi vengono rifiutati.',
'ru':'Локальные наборы векторных исходных файлов ограничены 2 ГиБ на хранилище; более крупные наборы отклоняются.',
'ar':'يقتصر حجم مجموعة ملفات المصدر المتجهة المحلية على 2 GiB لكل مخزن، وتُرفض المجموعات الأكبر.',
'hi':'स्थानीय वेक्टर स्रोत फ़ाइलों के समूह की सीमा प्रति स्टोर 2 GiB है; इससे बड़े समूह अस्वीकार किए जाते हैं।',
'id':'Kumpulan sumber vektor lokal dibatasi 2 GiB per penyimpanan; kumpulan yang lebih besar ditolak.',
'vi':'Tổng bộ tệp nguồn vectơ cục bộ bị giới hạn ở 2 GiB cho mỗi kho; bộ lớn hơn sẽ bị từ chối.',
'th':'ชุดไฟล์ต้นทางเวกเตอร์ภายในเครื่องจำกัดรวม 2 GiB ต่อคลังข้อมูล และจะปฏิเสธชุดที่มีขนาดเกินกำหนด',
'tr':'Yerel vektör kaynak dosyaları depo başına toplam 2 GiB ile sınırlıdır; daha büyük kümeler reddedilir.',
'pl':'Lokalne zestawy źródeł wektorowych są ograniczone do 2 GiB na magazyn; większe zestawy są odrzucane.',
'uk':'Локальні набори векторних вихідних файлів обмежені 2 ГіБ на сховище; більші набори відхиляються.',
'nl':'Lokale vectorbronbestanden zijn per opslag beperkt tot in totaal 2 GiB; grotere verzamelingen worden geweigerd.',
'sv':'Lokala vektorkällor är begränsade till totalt 2 GiB per datalager; större samlingar avvisas.',
'cs':'Místní sady vektorových zdrojů jsou omezeny na 2 GiB na úložiště; větší sady jsou odmítnuty.',
'hu':'A helyi vektoros forrásfájlok mérete adattáranként összesen legfeljebb 2 GiB lehet; a nagyobb készleteket a rendszer elutasítja.',
'el':'Τα σύνολα τοπικών διανυσματικών πηγών περιορίζονται σε 2 GiB ανά χώρο αποθήκευσης· τα μεγαλύτερα σύνολα απορρίπτονται.',
'ro':'Seturile de surse vectoriale locale sunt limitate la 2 GiB per depozit; seturile mai mari sunt respinse.'}
limits.update({'nb':'Lokale vektorkilder er begrenset til totalt 2 GiB per datalager; større samlinger avvises.',
'fi':'Paikallisten vektorilähteiden yhteiskoko on enintään 2 GiB tietovarastoa kohden; suuremmat aineistot hylätään.',
'da':'Lokale vektorkilder er begrænset til i alt 2 GiB pr. datalager; større samlinger afvises.'})
sections=list(re.finditer(r'^## (?:이번 판에서 달라진 것|What\'s new \[([^]]+)\])$',text,re.M))
assert {s[1] or 'ko' for s in sections} <= limits.keys()
for section in reversed(sections):
 lang=section[1] or 'ko';start=section.end();end=text.find('\n## ',start);end=len(text) if end<0 else end
 body=text[start:end];lines=body.splitlines();index=next(i for i,line in enumerate(lines) if line.startswith('- ') and 'Shapefile' in line and 'GeoPackage' in line)
 assert limits[lang] not in lines[index]
 lines[index]+=' '+limits[lang]
 text=text[:start]+'\n'.join(lines)+ ('\n' if body.endswith('\n') else '')+text[end:]
p.write_text(text,encoding='utf-8',newline='\n');print('2GiB support boundary added to',len(sections),'language sections.')
