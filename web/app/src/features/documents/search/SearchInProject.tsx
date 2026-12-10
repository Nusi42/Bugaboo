import { useState } from "react";

import { DocumentTree } from "../DocumentTree.tsx";
import { useSection } from "../section.ts";
import { TreeHead } from "../TreeHead.tsx";
import { SearchBox } from "./SearchBox.tsx";
import { SearchHits } from "./SearchHits.tsx";

/**
 * *Search documents* at the top of the documents of a project (DOC-05, UX §4.8): the box stands over the tree, and while
 * words are typed the hits of this project stand in the column in place of the tree and its *+ New*. The tree comes back when the box
 * is empty, as it was left.
 */
export function SearchInProject() {
  const section = useSection();
  const [words, setWords] = useState("");
  return (
    <>
      <SearchBox value={words} onChange={setWords} />
      {words.trim() === "" ? (
        <>
          <TreeHead />
          <DocumentTree />
        </>
      ) : (
        <SearchHits words={words} project={section.project} />
      )}
    </>
  );
}
