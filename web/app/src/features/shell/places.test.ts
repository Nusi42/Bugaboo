import { describe, expect, it } from "vitest";

import { paths, savedSearchAddress } from "../../shared/paths.ts";
import type { Permissions } from "../../shared/permissions.ts";
import {
  guestScreens,
  howCurrent,
  mayOpen,
  pageKindAt,
  placeAt,
  placeCurrent,
  places,
  placesFor,
  topicGroups,
  trailTo,
} from "../../shared/places.ts";
import { pagesSource } from "./quick-search-pages.ts";
import { askerFor } from "../../shared/quick-search-testing.ts";

const asker = askerFor();

/** The addresses of the pages before sign-in, which are not screens of the signed-in app. */
const guestPaths: ReadonlySet<string> = new Set(guestScreens);

/** The addresses quick search finds for these words. */
async function found(query: string, permissions: Permissions): Promise<readonly string[]> {
  return (await pagesSource.search(query, { ...asker, permissions })).flatMap(
    (result) => result.path ?? [],
  );
}

/** What an administrator holds for the whole organization, as far as the screens ask for it. */
const administrator: Permissions = [
  "manage-people",
  "manage-invitations",
  "manage-groups",
  "manage-roles",
  "decide-roles",
  "see-status",
  "change-organization-settings",
];

/** The addresses of the screens that a person who holds these permissions may open. */
function visible(held: Permissions): readonly string[] {
  return placesFor(held).map((place) => place.path);
}

describe("ux_01 the screens that exist", () => {
  it("has a place for every address of the signed-in app, and no other", () => {
    const signedIn = Object.values(paths).filter((path) => !guestPaths.has(path));
    expect(places.map((place) => place.path).toSorted()).toEqual(signedIn.toSorted());
  });

  it("hides the screens that ask for a permission from people who do not hold one", () => {
    const names = placesFor([]).map((place) => place.path);
    expect(names).not.toContain(paths.organizationSettings);
    expect(names).not.toContain(paths.people);
    expect(placesFor(administrator).map((place) => place.path)).toContain(paths.people);
  });

  it("shows each topic of the organization only to people who hold its permission", () => {
    expect(visible(["see-status"])).toContain(paths.status);
    expect(visible(["see-status"])).toContain(paths.organizationSettings);
    expect(visible(["see-status"])).not.toContain(paths.people);
    expect(visible(["manage-invitations"])).toContain(paths.people);
    expect(visible(["manage-invitations"])).not.toContain(paths.status);
    expect(visible(["manage-groups"])).toContain(paths.groups);
    expect(visible(["manage-groups"])).toContain(paths.group);
    expect(visible(["manage-groups"])).not.toContain(paths.roles);
    expect(visible(["decide-roles"])).toContain(paths.roles);
    expect(visible(["manage-roles"])).toContain(paths.role);
    expect(visible(["manage-issue-types"])).toContain(paths.issueTypes);
    expect(visible(["manage-issue-types"])).toContain(paths.organizationSettings);
    expect(visible(["manage-groups"])).not.toContain(paths.issueTypes);
    expect(mayOpen(paths.status, [])).toBe(false);
    expect(mayOpen(paths.backups, [])).toBe(false);
    expect(mayOpen(paths.backups, ["change-organization-settings"])).toBe(true);
    expect(mayOpen(paths.backups, ["see-status"])).toBe(false);
    // *About* is for everybody who is signed in.
    expect(mayOpen(paths.about, [])).toBe(true);
    expect(mayOpen(paths.status, ["see-status"])).toBe(true);
  });

  it("says where a screen is, from the start page down", () => {
    expect(trailTo(paths.security).map((place) => place.path)).toEqual([
      paths.home,
      paths.mySettings,
      paths.security,
    ]);
    expect(trailTo("/nothing")).toEqual([]);
    expect(placeAt(paths.home)?.parent).toBeNull();
  });
});

describe("ux_01 the topics of a settings screen", () => {
  it("groups the topics of a settings screen by heading, only those that exist for the person", () => {
    const mine = topicGroups(paths.mySettings, []);
    expect(mine.flatMap((group) => group.topics.map((topic) => topic.path))).toEqual([
      paths.appearance,
      paths.region,
      paths.startPage,
      paths.shortcuts,
      paths.workTimes,
      paths.notificationSettings,
      paths.handle,
      paths.assistantSettings,
      paths.profile,
      paths.security,
      paths.sessions,
      paths.accessKeys,
      paths.connectAiApp,
      paths.connectedApps,
      paths.myData,
      paths.about,
    ]);
    expect(topicGroups(paths.organizationSettings, [])).toEqual([]);
    expect(
      topicGroups(paths.organizationSettings, administrator).flatMap((group) =>
        group.topics.map((topic) => topic.path),
      ),
    ).toEqual([
      paths.people,
      paths.groups,
      paths.roles,
      paths.signInRules,
      paths.themes,
      paths.workingHours,
      paths.readyMadePages,
      paths.mailServer,
      paths.aiApps,
      paths.ai,
      paths.organizationAgents,
      paths.keepRules,
      paths.organizationSecurity,
      paths.virusCheck,
      paths.fileStorage,
      paths.backups,
      paths.status,
    ]);
  });
});

describe("sec_01 who may open organization settings", () => {
  it("does not open the organization to somebody who holds only a permission of projects", () => {
    // A Viewer holds a permission, and still has nothing to look after.
    expect(mayOpen(paths.organizationSettings, ["see-projects"])).toBe(false);
    expect(mayOpen(paths.organizationSettings, ["see-status"])).toBe(true);
  });
});

describe("cfg_08 quick search finds the pages of the app", () => {
  it("matches every word in any order and leaves out what the person may not open", async () => {
    expect(await found("security sign", [])).toEqual([paths.security]);
    expect(await found("people", [])).toEqual([]);
    expect(await found("people", administrator)).toEqual([paths.people]);
    expect(await found("roles", administrator)).toEqual([paths.roles]);
    expect((await found("", [])).length).toBeGreaterThan(3);
    expect(await found("", [])).not.toContain(paths.issue);
  });
});

describe("ux_5 the screen that is open, for the sidebar and the bar of a phone alike", () => {
  it("is a screen or a page under it, and Home only at its own address", () => {
    expect(howCurrent(paths.mySettings, paths.appearance)).toBe(placeCurrent.page);
    expect(howCurrent(paths.notifications, paths.notifications)).toBe(placeCurrent.page);
    expect(howCurrent(paths.home, paths.home)).toBe(placeCurrent.page);
    expect(howCurrent(paths.home, paths.notifications)).toBeUndefined();
  });

  it("is Search on the Search page, and by the trail on a saved search, whose own link is the page (M5 exit F-A2)", () => {
    const saved = savedSearchAddress("s1");
    expect(howCurrent(paths.search, paths.search)).toBe(placeCurrent.page);
    expect(howCurrent(paths.search, saved)).toBe(placeCurrent.trail);
    expect(howCurrent(saved, saved)).toBe(placeCurrent.page);
    expect(howCurrent(paths.search, paths.notifications)).toBeUndefined();
  });
});

describe("ux_01 My agents is a screen of its own beside My settings", () => {
  it("does not mark My settings at /me/agents, and still marks it at its own topics", () => {
    expect(howCurrent(paths.mySettings, paths.myAgents)).toBeUndefined();
    expect(howCurrent(paths.myAgents, paths.myAgents)).toBe(placeCurrent.page);
    expect(howCurrent(paths.mySettings, paths.appearance)).toBe(placeCurrent.page);
  });
});

describe("the kind of a page (UX §3.1)", () => {
  it("ux_wide a list, a search, a dashboard and Home are work pages", () => {
    for (const address of [
      paths.home,
      paths.notifications,
      "/p/WEB/issues",
      "/p/WEB/releases",
      paths.search,
      savedSearchAddress("01a232d8-4138-7029-82d2-f57fa39cd9c5"),
    ]) {
      expect(pageKindAt(address)).toBe("work");
    }
  });

  it("ux_wide the topics of the settings are settings pages", () => {
    for (const address of [
      paths.appearance,
      paths.fieldPermissions,
      paths.accessKeys,
      "/p/WEB/settings",
    ]) {
      expect(pageKindAt(address)).toBe("settings");
    }
  });

  it("ux_wide an issue, the AI guide and a project's overview stay reading pages", () => {
    for (const address of ["/issues/WEB-142", paths.aiGuide, "/p/WEB"]) {
      expect(pageKindAt(address)).toBeUndefined();
    }
  });
});

describe("Connect an AI app in quick search (AI-20)", () => {
  it("ai_22 the words MCP, Claude and AI app find it", async () => {
    const results = await Promise.all(
      ["MCP", "Claude", "AI app", "connect"].map((words) => found(words, [])),
    );
    for (const result of results) {
      expect(result).toContain(paths.connectAiApp);
    }
  });
});
