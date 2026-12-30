import type { Backend, Send } from "./backend";
import { cvText, cvView, savedCv } from "./cv";
import { readError } from "./errors";
import { extensionView } from "./extension";
import { filesView } from "./files";
import { companyOffers, findView, localCompanies, remoteView } from "./find";
import { libraryView, sheetView, todayView } from "./forms";
import { addedJob, linkedJob, jobsView, jobView, moved, progress, rows, stepsView } from "./job";
import { journalView } from "./journal";
import { help, helpMarks, helpStep, proposals } from "./help";
import { models, serverStep, serverView } from "./server";
import { letterView } from "./letter";
import { profileView, received } from "./profile";
import { nothing, nullable, string, type Schema } from "./schema";
import { sentView } from "./sent";
import { about, backupView, lefts } from "./settings";
import { preferences } from "./types";

/** The commands that every core has, wherever it runs. Each answer is checked before the interface uses it. */
export function commands(
  send: Send,
): Omit<Backend, "window" | "showWindow" | "closing" | "stayOpen" | "closeWindow"> {
  async function ask<T>(
    command: string,
    schema: Schema<T>,
    input: Readonly<Record<string, unknown>> = {},
  ): Promise<T> {
    let answer: unknown;
    try {
      answer = await send(command, input);
    } catch (thrown) {
      throw readError(thrown);
    }
    return schema(answer, command);
  }
  return {
    preferences: () => ask("preferences", preferences),
    saveSetting: (setting) => ask("save_setting", nothing, { setting }),
    profile: () => ask("profile", profileView),
    change: (changes, writing) => ask("change", profileView, { changes, writing: writing ?? null }),
    undo: () => ask("undo", moved),
    redo: () => ask("redo", moved),
    receive: (name, data) => ask("receive", received, { name, data }),
    jobs: () => ask("jobs", jobsView),
    job: (id) => ask("job", jobView, { id }),
    addJob: (text) => ask("add_job", addedJob, { text }),
    readLink: (text) => ask("read_link", linkedJob, { text }),
    addFound: (found) => ask("add_found", addedJob, { found }),
    find: (filter) => ask("find", findView, { filter }),
    searchCompanies: (text, country) => ask("search_companies", companyOffers, { text, country }),
    localCompanies: (country, most) => ask("local_companies", localCompanies, { country, most }),
    follow: (board) => ask("follow", stepsView, { board }),
    unfollow: (board) => ask("unfollow", stepsView, { board }),
    checkCompany: (board) => ask("check_company", nothing, { board }),
    readOpening: (board, id) => ask("read_opening", linkedJob, { board, id }),
    searchRemote: (search) => ask("search_remote", remoteView, { search }),
    openPage: (address) => ask("open_page", nothing, { address }),
    changeJob: (id, changes, writing) =>
      ask("change_job", jobView, { id, changes, writing: writing ?? null }),
    answer: (id, answer) => ask("answer", moved, { id, answer }),
    cv: (id) => ask("cv", cvView, { id }),
    cvText: (id, kind) => ask("cv_text", cvText, { id, kind }),
    saveCv: (id, kind, title) => ask("save_cv", nullable(savedCv), { id, kind, title }),
    happen: (ids, happened) => ask("happen", rows, { ids, happened }),
    remind: (id, remind) => ask("remind", rows, { id, remind }),
    progress: (since) => ask("progress", progress, { since }),
    files: (id) => ask("files", filesView, { id }),
    showFiles: (id) => ask("show_files", filesView, { id }),
    openAddress: (id) => ask("open_address", nothing, { id }),
    extension: () => ask("extension", nullable(extensionView), {}),
    connectBrowsers: () => ask("connect_browsers", nullable(extensionView), {}),
    showExtension: () => ask("show_extension", nothing, {}),
    sheet: (id) => ask("sheet", sheetView, { id }),
    reply: (targets, reply, writing) => ask("reply", rows, { targets, reply, writing: writing ?? null }),
    chooseCountry: (id, country) => ask("choose_country", sheetView, { id, country }),
    today: () => ask("today", todayView),
    library: (language) => ask("library", libraryView, { language }),
    changeLibrary: (change, language, writing) =>
      ask("change_library", libraryView, { change, language, writing: writing ?? null }),
    sent: (id) => ask("sent", sentView, { id }),
    journal: (id) => ask("journal", journalView, { id }),
    changeJournal: (id, change, writing) =>
      ask("change_journal", journalView, { id, change, writing: writing ?? null }),
    letter: (id) => ask("letter", letterView, { id }),
    changeLetter: (id, change, writing) =>
      ask("change_letter", letterView, { id, change, writing: writing ?? null }),
    saveLetter: (id, kind, title) => ask("save_letter", nullable(savedCv), { id, kind, title }),
    askHelp: (request, language) => ask("ask_help", help, { ask: request, language }),
    readHelp: (id, answer) => ask("read_help", proposals, { id, answer }),
    lookHelp: (id, index, text) => ask("look_help", helpMarks, { id, index, text }),
    useHelp: (id, index, text) => ask("use_help", helpStep, { id, index, text }),
    affirmHelp: (id, index, text, truth) => ask("affirm_help", helpStep, { id, index, text, truth }),
    endHelp: (id) => ask("end_help", nothing, { id }),
    server: () => ask("server", serverView),
    connectServer: (server) => ask("connect_server", serverStep, { server }),
    serverModels: () => ask("server_models", models),
    chooseModel: (id) => ask("choose_model", serverView, { id }),
    disconnectServer: () => ask("disconnect_server", serverStep),
    about: () => ask("about", about),
    saveBackup: (title) => ask("save_backup", nullable(string), { title }),
    chooseBackup: (title) => ask("choose_backup", nullable(backupView), { title }),
    leaveBackup: () => ask("leave_backup", nothing),
    restore: () => ask("restore", nothing),
    deleteEverything: () => ask("delete_everything", lefts),
    sendHelp: (id, address, model) => ask("send_help", proposals, { id, address, model }),
    stopHelp: (id) => ask("stop_help", nothing, { id }),
    saveTable: (language, title) => ask("save_table", nullable(string), { language, title }),
    removeJob: (id) => ask("remove_job", jobsView, { id }),
  };
}
