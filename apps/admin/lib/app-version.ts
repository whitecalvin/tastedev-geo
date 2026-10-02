import packageJson from "../package.json";

/** 이 앱의 판 번호(`package.json` 하나만 고치면 따라온다) — 공지 요청의 User-Agent(TASTEGEO/<판>)에 쓴다. */
export const APP_VERSION: string = packageJson.version;
