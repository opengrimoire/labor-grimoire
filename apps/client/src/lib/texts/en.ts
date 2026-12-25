/** Texts of the interface in English. The Spanish catalog must have the same keys. */
export const en = {
  navigation: {
    label: "Sections",
    menu: "Menu",
    today: "Today",
    jobs: "Jobs",
    find: "Find",
    profile: "Profile",
    settings: "Settings",
  },
  start: {
    paste: "Drop your CV here, or paste its text",
    without: "Start without a CV",
  },
  settings: {
    theme: "Theme",
    themes: { system: "System", light: "Light", dark: "Dark" },
    language: "Language",
    languages: { es: "Español", en: "English" },
  },
  notKept: {
    newer:
      "A newer version of the app saved your data. Update the app to open it. What you write now is lost when you close the app.",
    damaged:
      "The app cannot read your data, and left the file as it was. What you write now is lost when you close the app.",
    full: "The disk is full. What you write now is lost when you close the app.",
    folder: "The app cannot use its folder. What you write now is lost when you close the app.",
  },
};

export type Texts = typeof en;
