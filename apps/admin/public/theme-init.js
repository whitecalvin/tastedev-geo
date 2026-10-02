// 그리기 전에 남긴 테마를 먼저 적는다(app/layout.tsx). 밝은 쪽을 고른 사람에게 어두운 화면이 번쩍이지 않게.
// 테마는 레일 맨 아래 단추가 바꾸고 브라우저에 남긴다(lib/shell/rail.tsx useTheme, 열쇠 tastegeo-admin-theme).
try {
  if (localStorage.getItem("tastegeo-admin-theme") === "light") document.documentElement.dataset.theme = "light";
} catch {
  // 남긴 값을 읽지 못하면 어두운 쪽 그대로다.
}
