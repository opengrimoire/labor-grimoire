import type { Texts } from "./en";

const failures: Texts["failures"] = {
  unconnected: "Este navegador no está conectado con la app. Abre Labor Grimoire y conéctalo en Ajustes.",
  closed: "Labor Grimoire no está abierta, o no puede usar sus datos.",
  busy: "Labor Grimoire está ocupada. Inténtalo de nuevo en un momento.",
  old_app: "Labor Grimoire es más antigua que esta extensión. Actualiza la app.",
  old_extension:
    "Esta extensión es más antigua que la app. Abre Labor Grimoire y vuelve a cargar la extensión.",
  unreadable: "La app y la extensión no se entienden. Actualiza la app.",
  too_large: "Esta página tiene demasiado texto.",
  not_kept: "Labor Grimoire no puede guardar nada ahora. Ábrela para ver por qué.",
  refused: "Labor Grimoire no acepta este contenido.",
  not_ready: "Los archivos de esta postulación aún no están listos.",
  no_job: "Esta postulación ya no está en Labor Grimoire.",
  changed: "La respuesta o los archivos cambiaron en Labor Grimoire. Llena el formulario de nuevo.",
  full: "Hay demasiadas vacantes en espera. Abre Labor Grimoire para agregarlas.",
};

const problems: Texts["problems"] = {
  ...failures,
  no_form: "Esta página no muestra un formulario que la extensión pueda llenar.",
  not_allowed:
    "Sin ese permiso, la extensión no puede llenar este formulario. Las respuestas están en Labor Grimoire.",
  too_big: "Este formulario es demasiado grande para la extensión. Copia las respuestas de Labor Grimoire.",
  unread: "La página cambió o no deja trabajar a la extensión. Recarga la página e inténtalo de nuevo.",
};

export const es: Texts = {
  old: "La app tiene una nueva versión de esta extensión.",
  renew: "Usar la nueva versión",
  closedSite: (site) => `${site} no permite que los programas lean sus páginas.`,
  unread: "La extensión no encontró una vacante en esta página.",
  paste: "Selecciona el texto de la vacante, cópialo y pégalo en Labor Grimoire, en Vacantes.",
  title: "Puesto",
  company: "Empresa",
  posted: (day) => `Publicada el ${day}`,
  save: "Guardar esta vacante",
  willWait: "Labor Grimoire está cerrada. La vacante se agregará cuando abras la app.",
  saved: "Guardada en Labor Grimoire.",
  known: "Esta vacante ya estaba en Labor Grimoire.",
  waits: "La vacante se agregará cuando abras Labor Grimoire.",
  toForm: "Llenar el formulario de esta página",
  here: "Esta vacante está en Labor Grimoire.",
  asAnother: "Guardar como otra vacante",
  application: "Postulación para este formulario",
  mostChoices: (count) => `Aquí solo están las ${String(count)} postulaciones más recientes.`,
  another: "Elegir otra",
  sendsAtOnce:
    "Algunas páginas envían el correo o un archivo a la empresa en cuanto se llena el campo. Deshacer no lo evita.",
  fill: "Llenar este formulario",
  elsewhere: (site) =>
    `El formulario de esta página es de ${site}. El navegador pregunta si la extensión puede trabajar ahí.`,
  allow: "Permitir y llenar",
  working: "Trabajando en la página.",
  groups: {
    filled: (count) => `Llenos: ${String(count)}`,
    confirm: (count) => `Por confirmar: ${String(count)}`,
    open: (count) => `Pendientes: ${String(count)}`,
    yours: (count) => `Solo tú puedes responder: ${String(count)}`,
  },
  use: "Usar",
  useFor: (label) => `Usar la respuesta para: ${label}`,
  keep: "Guardar la respuesta",
  keepFor: (label) => `Guardar la respuesta para otros formularios: ${label}`,
  unnamed: (position) => `Campo ${String(position)}, sin nombre`,
  reasons: {
    has_value: "El campo tiene otra cosa.",
    answered: "Respondida en la página.",
    reusable: "Respondida en la página. Puede servir en otros formularios.",
    kept: "Respondida en la página y guardada para otros formularios.",
    not_kept: "La página no aceptó la respuesta.",
    by_hand: "Respóndela en la página.",
    gone: "La página ya no la muestra.",
    no_file: "La app aún no tiene el archivo.",
    unknown: "La app no reconoce esta pregunta. Respóndela en la página.",
  },
  undo: "Deshacer",
  again: "Llenar de nuevo",
  undone: "El formulario quedó como estaba.",
  left: "El formulario quedó como estaba, salvo estos campos. Revísalos en la página:",
  failures,
  problems,
};
