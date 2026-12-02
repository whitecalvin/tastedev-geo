from pathlib import Path
import json

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
s = (OUT / 'reproduce.mjs').read_text(encoding='utf8')
s = s.replace("process.env.TASTEGEO_OIDC_ISSUER = 'https://issuer-a.invalid';", "process.env.TASTEGEO_OIDC_ISSUER = 'https://issuer-a.invalid'; process.env.TASTEGEO_OIDC_CLIENT_ID = 'fixture-client';")
s = s.replace("assert.equal(after?.role, 'admin');", "assert.equal(after, null);")
s = s.replace('oldIssuerSessionAcceptedUnderNewIssuer: true, role: after.role', 'oldIssuerSessionAcceptedUnderNewIssuer: false')
s = s.replace('assert.equal(response.status, 200);', 'assert.equal(response.status, 400);')
s = s.replace("assert.ok(captured.some(x => x.destination === 'https://untrusted.invalid' && x.credentialMatched));", 'assert.equal(captured.length, 0);')
s = s.replace('reproduced: true', 'fixed: true').replace('reproduction-results.json', 'fix-results.json')
(OUT / 'verify.mjs').write_text(s, encoding='utf8')

key = '연결 대상이 바뀌었습니다. 비밀번호 또는 토큰을 다시 입력하세요.'
translations = {
 'en': 'The connection target has changed. Enter the password or token again.',
 'ar': 'تغيّرت وجهة الاتصال. أدخل كلمة المرور أو الرمز مجددًا.',
 'cs': 'Cíl připojení se změnil. Zadejte znovu heslo nebo token.',
 'da': 'Forbindelsens destination er ændret. Indtast adgangskoden eller tokenet igen.',
 'de': 'Das Verbindungsziel wurde geändert. Geben Sie das Passwort oder Token erneut ein.',
 'el': 'Ο προορισμός σύνδεσης άλλαξε. Εισαγάγετε ξανά τον κωδικό πρόσβασης ή το διακριτικό.',
 'es': 'El destino de la conexión ha cambiado. Introduzca de nuevo la contraseña o el token.',
 'fi': 'Yhteyden kohde on muuttunut. Anna salasana tai tunnus uudelleen.',
 'fr': 'La destination de la connexion a changé. Saisissez à nouveau le mot de passe ou le jeton.',
 'he': 'יעד החיבור השתנה. יש להזין שוב את הסיסמה או האסימון.',
 'hu': 'A kapcsolat célja megváltozott. Adja meg újra a jelszót vagy a tokent.',
 'id': 'Tujuan koneksi telah berubah. Masukkan kembali kata sandi atau token.',
 'it': 'La destinazione della connessione è cambiata. Inserisci di nuovo la password o il token.',
 'ja': '接続先が変更されました。パスワードまたはトークンを再入力してください。',
 'nl': 'Het verbindingsdoel is gewijzigd. Voer het wachtwoord of token opnieuw in.',
 'nb': 'Tilkoblingsmålet er endret. Skriv inn passordet eller tokenet på nytt.',
 'pl': 'Cel połączenia został zmieniony. Wprowadź ponownie hasło lub token.',
 'pt': 'O destino da conexão foi alterado. Insira novamente a senha ou o token.',
 'ro': 'Destinația conexiunii s-a schimbat. Introduceți din nou parola sau tokenul.',
 'ru': 'Адрес назначения подключения изменён. Введите пароль или токен повторно.',
 'sv': 'Anslutningens mål har ändrats. Ange lösenordet eller token igen.',
 'tr': 'Bağlantı hedefi değişti. Parolayı veya belirteci yeniden girin.',
 'uk': 'Адресу призначення підключення змінено. Введіть пароль або токен повторно.',
 'vi': 'Đích kết nối đã thay đổi. Nhập lại mật khẩu hoặc mã thông báo.',
 'zh': '连接目标已更改。请重新输入密码或令牌。',
 'zh-hant': '連線目標已變更。請重新輸入密碼或權杖。',
}
for path in (ROOT / 'apps/admin/lib/i18n/messages').glob('*.json'):
    data = json.loads(path.read_text(encoding='utf8'))
    assert path.stem in translations, path
    data[key] = translations[path.stem]
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n', encoding='utf8')
path = ROOT / 'apps/admin/lib/i18n/keys.json'
keys = json.loads(path.read_text(encoding='utf8'))
assert isinstance(keys, list)
if key not in keys:
    keys.append(key)
path.write_text(json.dumps(sorted(keys), ensure_ascii=False, indent=2) + '\n', encoding='utf8')
