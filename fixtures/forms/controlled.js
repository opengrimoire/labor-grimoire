// Makes the text fields of a handmade form behave as React does. The page keeps its own value. A value that did not pass
// through the setter of the browser is not a change, and the page writes its own value back.
for (const field of document.querySelectorAll(
  "input[type=text], input[type=email], input[type=tel], input[type=number], textarea",
)) {
  const native = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value");
  let state = native.get.call(field);
  let seen = state;
  Object.defineProperty(field, "value", {
    configurable: true,
    get: () => native.get.call(field),
    set: (value) => {
      seen = value;
      native.set.call(field, value);
    },
  });
  field.addEventListener("input", () => {
    const now = native.get.call(field);
    if (now !== seen) {
      seen = now;
      state = now;
    }
    queueMicrotask(() => native.set.call(field, state));
  });
  field.addEventListener("blur", () => native.set.call(field, state));
  field.setFromPage = (value) => {
    state = value;
    seen = value;
    native.set.call(field, value);
  };
}

// The page takes the file, shows its name, and empties the field.
for (const field of document.querySelectorAll("input[type=file]")) {
  field.addEventListener("change", () => {
    const name = document.getElementById(`${field.id}-name`);
    if (field.files[0]) name.textContent = field.files[0].name;
    field.value = "";
  });
}

// A test must never get here. The page counts what would have been sent, and sends nothing.
globalThis.submits = 0;
document.querySelector("form").addEventListener("submit", (event) => {
  event.preventDefault();
  globalThis.submits += 1;
});
