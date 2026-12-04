import { partOf, part } from "@bugaboo/ui";

import { QueryGate } from "../shell/index.ts";
import { useAiSetup } from "./ai.ts";
import { AiIntro } from "./AiIntro.tsx";
import { AssistantCards } from "./AssistantCards.tsx";

/**
 * *Organization settings › Connections › AI* (AI-01, AI-02, PRIV-08, COMP-08): *Set up the
 * assistant* with everything that is only about the assistant; AI apps have a topic of their own.
 * Agents, AI apps and the assistant are each their own switch, in this order (agents are on their
 * own page); the assistant stays off until it is switched on here.
 */
export function AiPage() {
  const setup = useAiSetup();
  return (
    <div {...partOf(part.aiPage)}>
      <AiIntro />
      <QueryGate error={setup.error} data={setup.data} loading={null}>
        {(shown) => <AssistantCards setup={shown} />}
      </QueryGate>
    </div>
  );
}
