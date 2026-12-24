import type { Markup } from "@design/jsx/jsx-runtime";
import { AppIcon } from "../components/icon.tsx";
import { Figure, Page, Row, Section } from "../components/page.tsx";

/// The sizes of a home screen, a dock and a browser tab, on one background.
function Sizes(props: { background: "bg-panel" | "bg-rule" }): Markup {
  return (
    <div class={`flex w-80 items-center gap-6 p-4 ${props.background}`}>
      <AppIcon size={180} />
      <AppIcon size={32} />
      <AppIcon size={16} />
    </div>
  );
}

export default function AppIconPage(): Markup {
  return (
    <Page title="App icon" subtitle="For the browser tab, the dock and the home screen.">
      <Section title="The letter in a tag" description="The first letter of tagy between the brackets of a tag.">
        <Row columns={2}>
          <Figure title="Large" caption="Drawn once as a vector; the 512-pixel file has the same shape.">
            <AppIcon size={256} />
          </Figure>
          <Figure
            title="Cut to a circle"
            caption="Some systems cut the icon to their own shape; this is the most they take."
          >
            <AppIcon size={256} shape="circle" />
          </Figure>
        </Row>
        <Row columns={2}>
          <Figure title="180, 32 and 16 pixels, dark">
            <Sizes background="bg-panel" />
          </Figure>
          <Figure title="180, 32 and 16 pixels, light">
            <Sizes background="bg-rule" />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
