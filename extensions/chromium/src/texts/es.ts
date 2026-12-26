import type { Texts } from "./en";

export const es: Texts = {
  old: "La app tiene una nueva versión de esta extensión.",
  renew: "Usar la nueva versión",
  closedSite: (site) => `${site} no permite que los programas lean sus páginas.`,
  unread: "Esta página no tiene el texto de una vacante que la extensión pueda leer.",
  paste: "Selecciona el texto de la vacante, cópialo y pégalo en Labor Grimoire, en Vacantes.",
  title: "Puesto",
  company: "Empresa",
  posted: (day) => `Publicada el ${day}`,
  save: "Guardar esta vacante",
  willWait: "Labor Grimoire está cerrada. La vacante espera y entra cuando abras la app.",
  saved: "Guardada en Labor Grimoire.",
  known: "Esta vacante ya estaba en Labor Grimoire.",
  waits: "La vacante espera. Entra cuando abras Labor Grimoire.",
  failures: {
    unconnected: "Este navegador no llega a la app. Abre Labor Grimoire y conéctalo en Ajustes.",
    closed: "Labor Grimoire no está abierta, o no puede usar sus datos.",
    old_app: "Labor Grimoire es más antigua que esta extensión. Actualiza la app.",
    old_extension:
      "Esta extensión es más antigua que la app. Abre Labor Grimoire y vuelve a cargar la extensión.",
    unreadable: "La app y la extensión no se entienden. Actualiza la app.",
    too_large: "Esta página tiene demasiado texto.",
    not_kept: "Labor Grimoire no puede guardar nada ahora. Ábrela para ver por qué.",
    refused: "Labor Grimoire no acepta este contenido.",
    not_ready: "Los archivos de esta postulación aún no están listos.",
    no_job: "Esta postulación ya no está en Labor Grimoire.",
    changed: "Los archivos cambiaron. Inténtalo de nuevo.",
    full: "Demasiadas vacantes esperan a la app. Abre Labor Grimoire para recibirlas.",
  },
};
