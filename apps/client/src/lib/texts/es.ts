import type { Texts } from "./en";

/** Texts of the interface in Spanish, for a reader in Mexico. */
export const es: Texts = {
  navigation: {
    label: "Secciones",
    menu: "Menú",
    today: "Hoy",
    jobs: "Vacantes",
    find: "Buscar",
    profile: "Perfil",
    settings: "Ajustes",
  },
  start: {
    paste: "Suelta aquí tu CV o pega su texto",
    without: "Empezar sin CV",
  },
  settings: {
    theme: "Tema",
    themes: { system: "Sistema", light: "Claro", dark: "Oscuro" },
    language: "Idioma",
    languages: { es: "Español", en: "English" },
  },
  notKept: {
    newer:
      "Una versión más nueva de la app guardó tus datos. Actualiza la app para abrirlos. Lo que escribas ahora se pierde al cerrarla.",
    damaged:
      "La app no puede leer tus datos y dejó el archivo como estaba. Lo que escribas ahora se pierde al cerrarla.",
    full: "El disco está lleno. Lo que escribas ahora se pierde al cerrar la app.",
    folder: "La app no puede usar su carpeta. Lo que escribas ahora se pierde al cerrarla.",
  },
};
