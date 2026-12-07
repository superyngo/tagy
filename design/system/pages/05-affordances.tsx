import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Button, InlineField, Refusal, Region, TreeRow } from "../components/shell.tsx";

const SMALL_WIDTH = 200;
const SMALL_HEIGHT = 110;

/// Wrap opens an editable tag, pre-filled from the Source format; the wrapped Text node
/// becomes its pending child one level deeper.
function WrapEditing(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Document tree" grow>
        <div class="flex h-5 items-center gap-1 pl-4 text-body">
          <InlineField value="<span>" />
        </div>
        <div class="flex h-5 items-center pl-7 text-body text-dim">Hello world</div>
      </Region>
    </AppWindow>
  );
}

/// Markdown cannot express the tag an automatic Wrap would need, so the Intent is refused.
function WrapRefused(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Document tree" grow>
        <div class="flex h-5 items-center pl-4 text-body text-text">Hello world</div>
        <Refusal reason="Markdown has no inline tag — Wrap refused" />
      </Region>
    </AppWindow>
  );
}

/// Remark turns a Node into a Comment holding its source text.
function RemarkTransition(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Document tree" grow>
        <TreeRow depth={1} label="<p class=…>" state="default" />
        <div class="pl-4 text-micro text-dim">↓ Remark</div>
        <TreeRow depth={1} label="<!-- <p class=…>…</p> -->" state="dimmed" />
      </Region>
    </AppWindow>
  );
}

/// Un-Remark parses the Comment text as a fragment; a nested comment cannot close early, so
/// it is refused and the Comment stays.
function UnRemarkRefused(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Document tree" grow>
        <TreeRow depth={1} label="<!-- <li>broken<li> -->" state="dimmed" />
        <Refusal reason="Nested comment — un-Remark refused" />
      </Region>
    </AppWindow>
  );
}

function InsertFooter(): Markup {
  return (
    <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border bg-surface px-2 py-1.5">
      <Button variant="secondary">Cancel</Button>
      <Button variant="primary">Apply</Button>
    </div>
  );
}

/// Insert opens a field prefilled with a template for the Source format; the user edits it,
/// then it goes through paste unchanged.
function InsertTemplate(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Insert" grow>
        <InlineField value="<tag></tag>" />
      </Region>
      <InsertFooter />
    </AppWindow>
  );
}

/// Text that does not parse as a fragment in the target parent's context is refused with the
/// parser's reason; the document stays unchanged.
function InsertRefused(): Markup {
  return (
    <AppWindow width={SMALL_WIDTH} height={SMALL_HEIGHT}>
      <Region title="Insert" grow>
        <InlineField value="<p>unclosed" />
        <Refusal reason="Unexpected end of input — Insert refused" />
      </Region>
      <InsertFooter />
    </AppWindow>
  );
}

export default function Affordances(): Markup {
  return (
    <Page
      title="Wrap, Remark, Insert"
      subtitle="Three Intents that edit in place on the Document tree, each refused with a reason rather than producing invalid markup."
    >
      <Section
        title="Wrap"
        description="Puts a new Element around a selected Text node; the only way text gains a tag."
      >
        <Row columns={2}>
          <Figure
            title="Tag editable, pre-filled"
            caption="HTML pre-fills 'span'; the user can change the tag before confirming."
          >
            <WrapEditing />
          </Figure>
          <Figure title="Refused (Markdown)" caption="Markdown refuses any Intent that would need an automatic Wrap.">
            <WrapRefused />
          </Figure>
        </Row>
      </Section>

      <Section
        title="Remark"
        description="Turns a Node into a Comment and back; refused when the result would break the document."
      >
        <Row columns={2}>
          <Figure title="Node → Comment" caption="Remark acts on the Node alone, not its Extent.">
            <RemarkTransition />
          </Figure>
          <Figure title="Un-Remark refused" caption="The Comment stays until its text parses as markup in place.">
            <UnRemarkRefused />
          </Figure>
        </Row>
      </Section>

      <Section
        title="Insert"
        description="Paste of typed text: a field prefilled with a template, no form-based insert by Node kind."
      >
        <Row columns={2}>
          <Figure
            title="Template opened"
            caption="XML and HTML prefill '<tag></tag>'; Markdown prefills an empty paragraph."
          >
            <InsertTemplate />
          </Figure>
          <Figure title="Refused" caption="Insert, paste, and un-Remark share one path and one failure mode.">
            <InsertRefused />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
