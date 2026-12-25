import { expect, test } from "vitest";
import { FirstLetters, fold, move } from "./options";

test("the arrows go around a menu, and stop at the ends of a table", () => {
  expect(move("ArrowDown", 2, 3)).toBe(0);
  expect(move("ArrowUp", 0, 3)).toBe(2);
  expect(move("ArrowDown", 2, 3, false)).toBe(2);
  expect(move("ArrowUp", 0, 3, false)).toBe(0);
  expect(move("End", 0, 3)).toBe(2);
  expect(move("a", 0, 3)).toBeUndefined();
  expect(move("ArrowDown", 0, 0)).toBeUndefined();
});

test("accents and capitals do not count when texts are compared", () => {
  expect(fold("Área de Diseño")).toBe("area de diseno");
});

test("the first letters find a label, and the same letter goes to the next one", () => {
  const labels = ["Enviada", "En proceso", "Árbol", "Guardada"];
  /** An event of a key with its own time. */
  const type = (key: string, timeStamp: number): KeyboardEvent => {
    const event = new KeyboardEvent("keydown", { key });
    Object.defineProperty(event, "timeStamp", { value: timeStamp });
    return event;
  };
  const letters = new FirstLetters();
  expect(letters.find(type("e", 0), labels, -1)).toBe(0);
  expect(letters.find(type("e", 100), labels, 0)).toBe(1);
  expect(letters.find(type("a", 5000), labels, 1)).toBe(2);
  expect(letters.find(type("e", 9000), labels, 3)).toBe(0);
  expect(letters.find(type("n", 9100), labels, 0)).toBe(0);
  expect(letters.find(type(" ", 9200), labels, 0)).toBe(1);
});
