interface Selectable {
  name: string;
  available: boolean;
}

/** The selection if it is still listed and available, else the first available name. */
export function effectiveInterface(selected: string, interfaces: Selectable[]): string {
  const usable = interfaces.find((i) => i.name === selected && i.available);
  return usable?.name ?? interfaces.find((i) => i.available)?.name ?? "";
}
