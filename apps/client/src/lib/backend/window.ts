/** A side or a corner of the window that the pointer can move. */
export type Edge =
  "North" | "South" | "East" | "West" | "NorthEast" | "NorthWest" | "SouthEast" | "SouthWest";

/** The window around the interface. The app draws its bar and its buttons, so it also asks for what they do. */
export interface WindowFrame {
  minimize(): Promise<void>;
  /** The window fills the screen, or gets its own size again. */
  toggleMaximized(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** The window follows the pointer until the person leaves the button. */
  move(): Promise<void>;
  /** An edge of the window follows the pointer until the person leaves the button. */
  resize(edge: Edge): Promise<void>;
  /** The person closes the window, as with the button of the system. `Backend.closing` tells it. */
  close(): Promise<void>;
}
