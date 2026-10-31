from pathlib import Path
notes={
'ko':'WCS 2의 비어 있거나 대소문자가 잘못된 SERVICE를 거부하고, 권한 확인 뒤 표준 오류를 반환합니다.',
'en':'WCS 2 rejects empty or incorrectly cased SERVICE values and returns a standard error after authorization.',
'ja':'WCS 2で空または大文字小文字が不正なSERVICEを拒否し、権限確認後に標準エラーを返します。',
'zh':'WCS 2 拒绝空白或大小写错误的 SERVICE 值，并在权限检查后返回标准错误。',
'zh-hant':'WCS 2 拒絕空白或大小寫錯誤的 SERVICE 值，並在權限檢查後傳回標準錯誤。',
'de':'WCS 2 weist leere oder falsch geschriebene SERVICE-Werte zurück und gibt nach der Berechtigungsprüfung einen Standardfehler zurück.',
'fr':'WCS 2 refuse les valeurs SERVICE vides ou de casse incorrecte et renvoie une erreur standard après le contrôle des droits.',
'es':'WCS 2 rechaza valores SERVICE vacíos o con mayúsculas incorrectas y devuelve un error estándar tras comprobar los permisos.',
'it':'WCS 2 rifiuta valori SERVICE vuoti o con maiuscole errate e restituisce un errore standard dopo la verifica dei permessi.',
'pt':'O WCS 2 rejeita valores SERVICE vazios ou com capitalização incorreta e retorna um erro padrão após verificar as permissões.',
'nl':'WCS 2 weigert lege SERVICE-waarden of een onjuist hoofdlettergebruik en geeft na de rechtencontrole een standaardfout terug.',
'sv':'WCS 2 avvisar tomma SERVICE-värden eller fel skiftläge och ger ett standardfel efter behörighetskontrollen.',
'da':'WCS 2 afviser tomme SERVICE-værdier eller forkert brug af store bogstaver og giver en standardfejl efter rettighedskontrollen.',
'nb':'WCS 2 avviser tomme SERVICE-verdier eller feil bruk av store bokstaver og gir en standardfeil etter rettighetskontrollen.',
'fi':'WCS 2 hylkää tyhjät tai kirjainkooltaan virheelliset SERVICE-arvot ja palauttaa vakiovirheen käyttöoikeustarkistuksen jälkeen.',
'pl':'WCS 2 odrzuca puste wartości SERVICE lub nieprawidłową wielkość liter i zwraca standardowy błąd po sprawdzeniu uprawnień.',
'cs':'WCS 2 odmítá prázdné hodnoty SERVICE či nesprávnou velikost písmen a po kontrole oprávnění vrací standardní chybu.',
'hu':'A WCS 2 elutasítja az üres vagy hibás kis- és nagybetűzésű SERVICE-értékeket, és a jogosultság ellenőrzése után szabványos hibát ad.',
'ro':'WCS 2 respinge valorile SERVICE goale sau cu majuscule incorecte și returnează o eroare standard după verificarea permisiunilor.',
'el':'Το WCS 2 απορρίπτει κενές τιμές SERVICE ή λανθασμένη χρήση πεζών και κεφαλαίων και επιστρέφει τυπικό σφάλμα μετά τον έλεγχο δικαιωμάτων.',
'ru':'WCS 2 отклоняет пустые значения SERVICE и неверный регистр, возвращая стандартную ошибку после проверки прав.',
'uk':'WCS 2 відхиляє порожні значення SERVICE та неправильний регістр, повертаючи стандартну помилку після перевірки прав.',
'tr':'WCS 2, boş veya harf büyüklüğü yanlış SERVICE değerlerini reddeder ve yetki kontrolünden sonra standart hata döndürür.',
'id':'WCS 2 menolak nilai SERVICE kosong atau dengan huruf besar-kecil yang salah dan mengembalikan galat standar setelah pemeriksaan izin.',
'vi':'WCS 2 từ chối giá trị SERVICE trống hoặc sai chữ hoa, chữ thường và trả về lỗi chuẩn sau khi kiểm tra quyền.'}
p=Path('docs/releases/next.md');s=p.read_text(encoding='utf-8')
for lang,note in notes.items():
    h='## 이번 판에서 달라진 것' if lang=='ko' else f"## What's new [{lang}]"
    assert s.splitlines().count(h)==1
    if note not in s:s=s.replace('\n'+h+'\n','\n'+h+'\n\n- '+note+'\n',1)
p.write_bytes((s.rstrip()+'\n').encode());assert len(notes)==25
