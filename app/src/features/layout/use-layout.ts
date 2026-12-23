import { useEffect, useState } from "react";

import { loadLayout, saveLayout, type Layout } from "./layout";

/** The main area's layout, kept in local storage from one launch to the next. */
export function useLayout() {
  const [layout, setLayout] = useState<Layout>(loadLayout);
  useEffect(() => saveLayout(layout), [layout]);
  return [layout, setLayout] as const;
}
