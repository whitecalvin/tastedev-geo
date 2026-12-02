from pathlib import Path
import hashlib
import json
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
key_path = 'apps/admin/lib/i18n/keys.json'
key = '연결 대상이 바뀌었습니다. 비밀번호 또는 토큰을 다시 입력하세요.'
keys = json.loads(subprocess.check_output(['git', 'show', 'HEAD:' + key_path], cwd=ROOT).decode())
if key not in keys:
    keys.append(key)
(ROOT / key_path).write_text(json.dumps(keys, ensure_ascii=False, indent=2) + '\n', encoding='utf8')
inputs = json.loads((OUT / 'admin-inputs.json').read_text(encoding='utf8'))
changed = [n for n, digest in inputs.items() if hashlib.sha256((ROOT / n).read_bytes()).hexdigest() != digest]
assert changed == [key_path], changed
(OUT / 'metadata-overlay.json').write_text(json.dumps(dict(path=key_path, before=inputs[key_path], after=hashlib.sha256((ROOT / key_path).read_bytes()).hexdigest(), reason='Preserve original tooling key order, add only new key. keys.json is used by i18n tooling, not imported by runtime; application source/catalogs unchanged after build.'), indent=2), encoding='utf8')

notes = {
 'cs': 'Při změně cíle připojení je nutné znovu zadat heslo nebo token. Po změně poskytovatele SSO nebo klienta se musíte znovu přihlásit.',
 'da': 'Når forbindelsens destination ændres, skal adgangskoden eller tokenet indtastes igen. Ændring af SSO-udbyder eller klient kræver nyt login.',
 'de': 'Bei Änderung des Verbindungsziels muss das Passwort oder Token erneut eingegeben werden. Nach einem Wechsel des SSO-Anbieters oder Clients ist eine erneute Anmeldung erforderlich.',
 'el': 'Η αλλαγή προορισμού σύνδεσης απαιτεί εκ νέου εισαγωγή κωδικού ή διακριτικού. Η αλλαγή παρόχου SSO ή πελάτη απαιτεί νέα σύνδεση.',
 'en': 'Changing a connection target now requires re-entering its password or token. Changing the SSO provider or client requires signing in again.',
 'es': 'Al cambiar el destino de una conexión, debe volver a introducir la contraseña o el token. Cambiar el proveedor o cliente de SSO requiere iniciar sesión de nuevo.',
 'fi': 'Yhteyden kohteen muuttaminen edellyttää salasanan tai tunnuksen antamista uudelleen. SSO-palveluntarjoajan tai asiakkaan vaihtaminen edellyttää uutta kirjautumista.',
 'fr': 'Le changement de destination d’une connexion nécessite de saisir à nouveau le mot de passe ou le jeton. Un changement de fournisseur ou de client SSO nécessite une nouvelle connexion.',
 'hu': 'A kapcsolat céljának módosításakor újra meg kell adni a jelszót vagy tokent. Az SSO-szolgáltató vagy kliens módosítása után újra be kell jelentkezni.',
 'id': 'Perubahan tujuan koneksi kini mengharuskan kata sandi atau token dimasukkan kembali. Perubahan penyedia atau klien SSO mengharuskan login ulang.',
 'it': 'La modifica della destinazione di una connessione richiede di reinserire la password o il token. Dopo una modifica del provider o client SSO è necessario accedere di nuovo.',
 'ja': '接続先を変更する際は、パスワードまたはトークンの再入力が必要です。SSOプロバイダーまたはクライアントの変更後は、再ログインが必要です。',
 'nb': 'Når tilkoblingsmålet endres, må passordet eller tokenet skrives inn på nytt. Endring av SSO-leverandør eller klient krever ny innlogging.',
 'nl': 'Bij het wijzigen van een verbindingsdoel moet het wachtwoord of token opnieuw worden ingevoerd. Na wijziging van de SSO-provider of client moet u opnieuw inloggen.',
 'pl': 'Zmiana celu połączenia wymaga ponownego wprowadzenia hasła lub tokenu. Zmiana dostawcy SSO lub klienta wymaga ponownego zalogowania.',
 'pt': 'A alteração do destino de uma conexão exige inserir novamente a senha ou o token. A alteração do provedor ou cliente SSO exige um novo login.',
 'ro': 'Schimbarea destinației unei conexiuni necesită reintroducerea parolei sau a tokenului. Schimbarea furnizorului sau clientului SSO necesită autentificare din nou.',
 'ru': 'При изменении адреса назначения подключения необходимо повторно ввести пароль или токен. После смены поставщика или клиента SSO нужно войти снова.',
 'sv': 'När anslutningens mål ändras måste lösenordet eller token anges igen. Byte av SSO-leverantör eller klient kräver ny inloggning.',
 'tr': 'Bağlantı hedefi değiştirildiğinde parola veya belirteç yeniden girilmelidir. SSO sağlayıcısı veya istemcisi değiştiğinde yeniden oturum açılmalıdır.',
 'uk': 'Після зміни адреси призначення підключення потрібно повторно ввести пароль або токен. Зміна постачальника або клієнта SSO потребує повторного входу.',
 'vi': 'Khi đổi đích kết nối, bạn phải nhập lại mật khẩu hoặc mã thông báo. Khi đổi nhà cung cấp hoặc ứng dụng khách SSO, bạn phải đăng nhập lại.',
 'zh': '更改连接目标时，必须重新输入密码或令牌。更改 SSO 提供商或客户端后，必须重新登录。',
 'zh-hant': '變更連線目標時，必須重新輸入密碼或權杖。變更 SSO 提供者或用戶端後，必須重新登入。',
}
release = ROOT / 'docs/releases/next.md'
text = release.read_text(encoding='utf8')
if '연결 대상을 바꾸면 저장된 비밀번호' not in text:
    text += '\n## 이번 판에서 달라진 것\n\n- 연결 대상을 바꾸면 저장된 비밀번호·토큰을 자동으로 넘기지 않고 다시 입력하도록 보호합니다.\n- SSO 발급자·클라이언트 변경 후 이전 세션을 거부합니다. 이번 보안 수정 적용 후 기존 SSO 사용자는 한 번 다시 로그인해야 합니다.\n'
    for language, note in notes.items():
        text += f"\n## What's new [{language}]\n\n- {note}\n"
    release.write_text(text, encoding='utf8')
status = ROOT / 'IMPLEMENTATION_STATUS.md'
text = status.read_text(encoding='utf8')
block = '''<!-- BEGIN SECURITY FIX 20261117 -->
> 2026-11-17: 연결 시험의 저장 비밀값 재지정과 IdP 변경 후 이전 SSO 세션 유지 취약점 2건을 수정하고 범위 한정 개발 검증을 완료했다. 연결 시험·저장 모두 대상 URL/종류/Basic 사용자 변경 시 비밀값 재입력을 요구한다. SSO 세션은 issuer/clientId에 결합하며 이전 미결합 세션은 재로그인이 필요하다. Admin 405건+서버4건·전체 lint·운영 모드 컴파일 및 격리한 새 실행본의 HTTP 시험 통과. 실제 IdP 로그인·설치·운영 배포·전체 보안 인수는 수행하지 않았다. 기존 소스/운영 데이터·버전·기존 근거 보존. 정본 resources/verification/security-audit-20261117/RESULT.ko.md. 아래 로드맵 기록의 다른 기능 상태를 이번 작업으로 승격하지 않는다.
<!-- END SECURITY FIX 20261117 -->

'''
if '<!-- BEGIN SECURITY FIX 20261117 -->' not in text:
    status.write_text(block + text, encoding='utf8')
