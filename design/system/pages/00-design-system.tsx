import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { DetailField, ProblemRow, SEVERITIES, SeverityMark, TreeRow } from "../components/shell.tsx";

export default function DesignSystem(): Markup {
  return (
    <Page title="Design system" subtitle="Shared components and their states. App code uses these exactly.">
      <Section title="Severity mark" description="The ✖ / ▲ / ● on a View row or Problems list entry.">
        <Row columns={SEVERITIES.length}>
          {SEVERITIES.map((level) => (
            <Figure title={level}>
              <div class="rounded-panel bg-panel p-3 shadow-panel">
                <SeverityMark level={level} />
              </div>
            </Figure>
          ))}
        </Row>
      </Section>

      <Section title="Tree row" description="One Document tree row: indent, optional severity mark, label.">
        <Row columns={4}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<title>" state="default" />
            </div>
          </Figure>
          <Figure title="selected">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<title>" state="selected" />
            </div>
          </Figure>
          <Figure title="dimmed" caption="A Comment node.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<!-- note -->" state="dimmed" />
            </div>
          </Figure>
          <Figure title="with severity" caption="Bubbles from a descendant Problem.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<body>" state="default" severity="error" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section title="Detail field" description="One row of the Detail panel's Attribute key-value table.">
        <Row columns={1}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <DetailField name="id" value="main" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section title="Problem row" description="One Problems list entry: severity mark, message, selectable.">
        <Row columns={2}>
          <Figure title="default">
            <div class="w-64 rounded-panel bg-panel p-2 shadow-panel">
              <ProblemRow severity="warning" message="Heading skips a level" />
            </div>
          </Figure>
          <Figure title="selected">
            <div class="w-64 rounded-panel bg-panel p-2 shadow-panel">
              <ProblemRow severity="warning" message="Heading skips a level" state="selected" />
            </div>
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
