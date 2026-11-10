from pathlib import Path
notes={
 'ko':'PostGIS에서 기존 ID를 지정해 추가할 때 빈 문자 복합키를 잘못 거부하던 문제를 수정했습니다.',
 'en':'PostGIS inserts using an existing ID no longer incorrectly reject empty text components in composite keys.',
 'ja':'PostGISで既存のIDを指定して追加する際、複合キーの空文字成分を誤って拒否する問題を修正しました。',
 'zh':'修复 PostGIS 使用现有 ID 插入时错误拒绝复合键中空文本分量的问题。',
 'zh-hant':'修正 PostGIS 使用既有 ID 新增時錯誤拒絕複合鍵中空文字分量的問題。',
 'de':'PostGIS-Einfügungen mit vorhandener ID lehnen leere Textbestandteile zusammengesetzter Schlüssel nicht mehr fälschlich ab.',
 'fr':'Les insertions PostGIS utilisant un ID existant ne rejettent plus à tort les composants textuels vides des clés composites.',
 'es':'Las inserciones de PostGIS con un ID existente ya no rechazan incorrectamente componentes de texto vacíos en claves compuestas.',
 'pt':'As inserções PostGIS com um ID existente deixaram de rejeitar incorretamente componentes de texto vazios em chaves compostas.',
 'it':'Gli inserimenti PostGIS con un ID esistente non rifiutano più erroneamente i componenti testuali vuoti delle chiavi composite.',
 'ru':'Исправлено ошибочное отклонение пустых текстовых компонентов составного ключа при вставке PostGIS с существующим ID.',
 'uk':'Виправлено помилкове відхилення порожніх текстових компонентів складеного ключа під час вставлення PostGIS з наявним ID.',
 'pl':'Wstawianie w PostGIS z istniejącym ID nie odrzuca już błędnie pustych składników tekstowych kluczy złożonych.',
 'cs':'Vkládání do PostGIS s existujícím ID již chybně neodmítá prázdné textové části složených klíčů.',
 'hu':'A meglévő azonosítót használó PostGIS-beszúrások már nem utasítják el tévesen az összetett kulcsok üres szöveges elemeit.',
 'ro':'Inserările PostGIS cu un ID existent nu mai resping incorect componentele textuale goale ale cheilor compuse.',
 'nl':'PostGIS-invoegingen met een bestaande ID weigeren lege tekstonderdelen van samengestelde sleutels niet langer ten onrechte.',
 'sv':'PostGIS-infogningar med ett befintligt ID avvisar inte längre felaktigt tomma textdelar i sammansatta nycklar.',
 'da':'PostGIS-indsættelser med et eksisterende ID afviser ikke længere fejlagtigt tomme tekstdele i sammensatte nøgler.',
 'nb':'PostGIS-innsettinger med en eksisterende ID avviser ikke lenger feilaktig tomme tekstdeler i sammensatte nøkler.',
 'fi':'PostGIS-lisäykset olemassa olevalla ID-tunnuksella eivät enää virheellisesti hylkää yhdistelmäavainten tyhjiä tekstiosia.',
 'el':'Οι εισαγωγές PostGIS με υπάρχον ID δεν απορρίπτουν πλέον λανθασμένα κενά τμήματα κειμένου σε σύνθετα κλειδιά.',
 'tr':'Mevcut kimlik kullanan PostGIS eklemelerinde bileşik anahtarların boş metin bileşenlerinin yanlışlıkla reddedilmesi düzeltildi.',
 'id':'Penyisipan PostGIS dengan ID yang ada tidak lagi keliru menolak komponen teks kosong dalam kunci gabungan.',
 'vi':'Đã sửa lỗi PostGIS từ chối nhầm thành phần văn bản rỗng trong khóa ghép khi thêm bằng ID hiện có.',
}
p=Path('docs/releases/next.md');old=p.read_text(encoding='utf-8');new=old
for lang,note in notes.items():
 heading='## 이번 판에서 달라진 것' if lang=='ko' else f"## What's new [{lang}]"
 assert new.count(heading+'\n')==1
 if '- '+note not in new:new=new.replace(heading+'\n',heading+'\n\n- '+note+'\n',1)
assert all(line in new for line in old.splitlines() if line.startswith('- '))
p.write_text(new,encoding='utf-8',newline='\n');print('Verified empty-key fix merged into 25 release-note sections; prior work preserved')
