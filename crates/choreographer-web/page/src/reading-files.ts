// Reads the list of files and the open file. Nothing says that the branch has moved, so the page asks
// again when that can have happened. While nothing has changed, the answer is very short.

import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json" with { type: "json" };
import { ask } from "./api";
import { type KnownFiles, knownFilesOf } from "./paths.ts";
import { problemIn } from "./status";
import { type Folder, treeOf } from "./tree.ts";
import type { ListedFile, OpenFile, ProjectId, Section, ToPage } from "./types";

const whyNot = (answer: ToPage | undefined) => (answer && problemIn(answer)?.[1]) ?? texts.connection.no_answer.web;

export type ListRead = {
  /** Nothing until it was read. */
  files?: { commit: string; all: ListedFile[]; root: Folder; leftOut: number; known: KnownFiles };
  /** No work was merged yet. */
  hasNoBranch?: boolean;
  /** Why it could not be read the last time. */
  problem?: string;
};

/** Reads it when it can, and again with each change of the sections: merged work changes them. */
export function useFileList(
  project: ProjectId,
  sections: Section[] | undefined,
  canRead: boolean,
): [ListRead, readAgain: () => void] {
  const [read, setRead] = useState<ListRead>({});
  const [attempt, setAttempt] = useState(0);
  const readAgain = () => setAttempt((last) => last + 1);
  const newest = useRef({ read, sections });
  newest.current = { read, sections };
  /** For which sections it was read last, and whether the answer is still on its way. */
  const asked = useRef<{ sections: Section[] | undefined; isWaiting: boolean }>(undefined);
  useEffect(() => {
    if (!canRead) return;
    const now = { sections: newest.current.sections, isWaiting: true };
    asked.current = now;
    const known = newest.current.read.files?.commit ?? null;
    const leave = ask({ type: "list_files", project, known }, (answer) => {
      now.isWaiting = false;
      setRead((last) => {
        if (answer?.type !== "files") return { ...last, problem: whyNot(answer) };
        const { list } = answer;
        if (list.type === "unchanged") return { files: last.files };
        if (list.type === "no_branch") return { hasNoBranch: true };
        const { commit, files: all, left_out: leftOut, roots } = list;
        return { files: { commit, all, root: treeOf(all), leftOut, known: knownFilesOf(all, leftOut, roots) } };
      });
      if (newest.current.sections !== now.sections) readAgain();
    });
    return () => {
      now.isWaiting = false;
      leave();
    };
  }, [project, canRead, attempt]);
  // Not while an answer is on its way: a long list would never arrive while much happens.
  useEffect(() => {
    if (canRead && asked.current && !asked.current.isWaiting && asked.current.sections !== sections) readAgain();
  }, [sections]);
  return [read, readAgain];
}

type FileRead = {
  file?: OpenFile;
  /** Why it could not be read the last time. */
  problem?: string;
};

/** Reads the file at this path, and again for another commit. The last one stays until then. */
export function useFile(
  project: ProjectId,
  path: string | undefined,
  commit: string | undefined,
  canRead: boolean,
): [FileRead, readAgain: () => void] {
  const [last, setLast] = useState<FileRead & { path?: string }>({});
  const [attempt, setAttempt] = useState(0);
  const read: FileRead = last.path === path ? last : {};
  useEffect(() => {
    if (!path || !commit || !canRead || (read.file?.commit === commit && !read.problem)) return;
    return ask({ type: "read_file", project, path }, (answer) =>
      setLast((last) =>
        answer?.type === "file"
          ? { path, file: answer.file }
          : { path, file: last.path === path ? last.file : undefined, problem: whyNot(answer) }));
  }, [project, path, commit, canRead, attempt]);
  return [read, () => setAttempt((last) => last + 1)];
}
