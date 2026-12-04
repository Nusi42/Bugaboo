import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { BarChart, type ChartRow } from "./Chart.tsx";
import { partWords } from "./tokens.ts";

/** Words of the tests, not text for people. */
const labels = { name: "Chart", names: "Group", values: "Issues", asTable: "Table" };
const none = "";

/** The bars of a chart by status group and a chart by priority. */
const byGroup: readonly ChartRow[] = [
  { key: "a", name: "Not started", value: 3, text: "3", group: { statusGroup: "not-started" } },
  { key: "b", name: "In progress", value: 2, text: "2", group: { statusGroup: "in-progress" } },
  { key: "c", name: "Done", value: 1, text: "1", group: { statusGroup: "done" } },
];
const byPriority: readonly ChartRow[] = [
  { key: "a", name: "Critical", value: 1, text: "1", group: { priority: "critical" } },
  { key: "b", name: "High", value: 2, text: "2", group: { priority: "high" } },
  { key: "c", name: "Normal", value: 4, text: "4", group: { priority: "normal" } },
];

/** The table of a chart, as markup. */
function tableOf(rows: readonly ChartRow[]): string {
  const markup = renderToStaticMarkup(<BarChart rows={rows} labels={labels} none={none} />);
  return String(/<table.*<\/table>/su.exec(markup));
}

describe("cfg_03 bars by status group and priority take their colours", () => {
  it("a bar of a group or a priority carries the state the theme styles", () => {
    const markup = renderToStaticMarkup(<BarChart rows={byGroup} labels={labels} none={none} />);
    for (const word of ["group-not-started", "group-in-progress", "group-done"]) {
      expect(markup).toContain(`data-part="chart-bar.fill" data-state="${word}"`);
      expect(partWords["chart-bar.fill"].state).toContain(word);
    }
  });

  it("only High and Critical are coloured by priority; the other bars keep the one color", () => {
    const markup = renderToStaticMarkup(<BarChart rows={byPriority} labels={labels} none={none} />);
    expect(markup).toContain('data-state="priority-critical"');
    expect(markup).toContain('data-state="priority-high"');
    expect(markup.match(/data-part="chart-bar.fill"/gu)).toHaveLength(3);
    expect(markup.match(/data-state=/gu)).toHaveLength(2);
  });

  it("the table for screen readers is the same with or without a color", () => {
    const plain = byGroup.map(({ group: _group, ...row }): ChartRow => row);
    expect(tableOf(byGroup)).not.toBe("null");
    expect(tableOf(byGroup)).toBe(tableOf(plain));
  });
});
