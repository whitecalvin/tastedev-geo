from pathlib import Path
notes={
 'ko':'브라우저 초안이 없어도 내 저장 작업에서 미확정 피처 편집을 원래 키와 수정 기준으로 복원하고 명시적으로 재시도할 수 있습니다.',
 'en':'Unconfirmed feature edits can be restored from My save operations without a browser draft, retaining the original key and baseline for an explicit retry.',
 'ja':'ブラウザーの下書きがなくても、自分の保存作業から未確定のフィーチャ編集を元のキーと変更基準で復元し、明示的に再試行できます。',
 'zh':'即使没有浏览器草稿，也可从“我的保存任务”恢复未确认的要素编辑，保留原始键和修改基准后明确重试。',
 'zh-hant':'即使沒有瀏覽器草稿，也可從「我的儲存工作」復原未確認的圖徵編輯，保留原始鍵和修改基準後明確重試。',
 'de':'Unbestätigte Objektänderungen können ohne Browserentwurf aus den eigenen Speichervorgängen mit ursprünglichem Schlüssel und Ausgangsstand wiederhergestellt und ausdrücklich erneut versucht werden.',
 'fr':'Les modifications d’entités non confirmées peuvent être restaurées depuis vos opérations de sauvegarde sans brouillon du navigateur, en conservant la clé et la référence d’origine pour une relance explicite.',
 'es':'Las ediciones de entidades sin confirmar pueden restaurarse desde Mis operaciones de guardado sin un borrador del navegador, conservando la clave y la referencia originales para reintentarlas explícitamente.',
 'pt':'As edições de elementos não confirmadas podem ser restauradas a partir das suas operações de gravação sem um rascunho do navegador, mantendo a chave e a referência originais para uma nova tentativa explícita.',
 'it':'Le modifiche alle geometrie non confermate possono essere ripristinate dalle proprie operazioni di salvataggio senza una bozza del browser, mantenendo chiave e riferimento originali per un nuovo tentativo esplicito.',
 'ru':'Неподтверждённые изменения объектов можно восстановить из своих операций сохранения без черновика браузера, сохранив исходный ключ и базовое состояние для явного повтора.',
 'uk':'Непідтверджені зміни об’єктів можна відновити зі своїх операцій збереження без чернетки браузера, зберігши початковий ключ і базовий стан для явного повтору.',
 'pl':'Niepotwierdzone zmiany obiektów można przywrócić z własnych operacji zapisu bez szkicu przeglądarki, zachowując pierwotny klucz i stan bazowy do jawnego ponowienia.',
 'cs':'Nepotvrzené úpravy prvků lze obnovit z vlastních operací ukládání bez konceptu v prohlížeči, se zachováním původního klíče a výchozího stavu pro výslovné opakování.',
 'hu':'A nem megerősített objektummódosítások böngészőpiszkozat nélkül is visszaállíthatók a saját mentési műveletekből, az eredeti kulcs és alapállapot megőrzésével, majd kifejezetten újrapróbálhatók.',
 'ro':'Modificările de obiecte neconfirmate pot fi restaurate din propriile operațiuni de salvare fără o ciornă în browser, păstrând cheia și starea de referință originale pentru o reîncercare explicită.',
 'nl':'Onbevestigde objectbewerkingen kunnen zonder browserconcept vanuit de eigen opslagbewerkingen worden hersteld, met de oorspronkelijke sleutel en uitgangssituatie voor een uitdrukkelijke nieuwe poging.',
 'sv':'Obekräftade objektändringar kan återställas från dina sparåtgärder utan ett webbläsarutkast, med ursprunglig nyckel och utgångsläge för ett uttryckligt nytt försök.',
 'da':'Ubekræftede objektændringer kan gendannes fra dine lagringshandlinger uden en browserkladde med den oprindelige nøgle og udgangstilstand til et udtrykkeligt nyt forsøg.',
 'nb':'Ubekreftede objektendringer kan gjenopprettes fra dine lagringsoperasjoner uten et nettleserutkast, med opprinnelig nøkkel og utgangstilstand for et uttrykkelig nytt forsøk.',
 'fi':'Vahvistamattomat kohdemuokkaukset voi palauttaa omista tallennustoiminnoista ilman selainluonnosta. Alkuperäinen avain ja lähtötilanne säilyvät nimenomaista uudelleenyritystä varten.',
 'el':'Οι μη επιβεβαιωμένες αλλαγές αντικειμένων μπορούν να αποκατασταθούν από τις δικές σας εργασίες αποθήκευσης χωρίς πρόχειρο του προγράμματος περιήγησης, με το αρχικό κλειδί και την αρχική κατάσταση για ρητή επανάληψη.',
 'tr':'Onaylanmamış nesne düzenlemeleri, tarayıcı taslağı olmadan kendi kaydetme işlemlerinizden özgün anahtar ve başlangıç durumu korunarak geri yüklenebilir ve açıkça yeniden denenebilir.',
 'id':'Suntingan fitur yang belum terkonfirmasi dapat dipulihkan dari operasi penyimpanan sendiri tanpa draf peramban, dengan kunci dan acuan awal tetap dipertahankan untuk percobaan ulang secara eksplisit.',
 'vi':'Có thể khôi phục chỉnh sửa đối tượng chưa được xác nhận từ các thao tác lưu của mình mà không cần bản nháp trình duyệt, giữ nguyên khóa và trạng thái gốc để chủ động thử lại.',
}
p=Path('docs/releases/next.md');old=p.read_text(encoding='utf-8');new=old
for lang,note in notes.items():
 heading='## 이번 판에서 달라진 것' if lang=='ko' else f"## What's new [{lang}]"
 assert new.count(heading+'\n')==1
 if '- '+note not in new:new=new.replace(heading+'\n',heading+'\n\n- '+note+'\n',1)
assert all(line in new for line in old.splitlines() if line.startswith('- '))
p.write_text(new,encoding='utf-8',newline='\n');print('Server-backed edit restore added to all 25 release-note sections; earlier notes retained')
