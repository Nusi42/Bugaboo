// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/shell";

export { AppLayout } from "./AppLayout.tsx";
export { GuestLayout } from "./GuestLayout.tsx";
export { ErrorPage, NotFoundPage, UnknownAddressPage, PendingPage } from "./Pages.tsx";
export { QueryGate, type QueryGateProps } from "./QueryGate.tsx";
export {
  addQuickSearchSource,
  type QuickResult,
  type QuickSearchAsker,
  type QuickSearchSource,
} from "./quick-search-sources.ts";
export { addQuickAction, type QuickAction } from "./quick-search-actions.ts";
export { mayOpen } from "../../shared/places.ts";
export { useQuickResults } from "./use-quick-results.ts";
export { NavButton, NavLink, type NavButtonProps, type NavLinkProps } from "./NavItem.tsx";
export { startOf } from "./screen-start.ts";
export { useItemTrail, usePageTrail, type TrailStep } from "./page-trail.ts";
export { SectionFrame, type SectionFrameProps } from "./SectionFrame.tsx";
export {
  MineAndShared,
  type MadeList,
  type MadeThing,
  type MineAndSharedProps,
} from "./MineAndShared.tsx";
export {
  addSidebarSection,
  madeListShown,
  type SidebarSection,
  type SidebarSectionView,
} from "./sidebar-sections.ts";
export { Keys } from "./Keys.tsx";
export { describeKeys } from "./key-words.ts";
export { FocusView, type FocusViewProps } from "./FocusView.tsx";
export { CONTENT_ID } from "./content-id.ts";
export { SidePanel, type SidePanelProps } from "./SidePanel.tsx";
export { addOverlayHost, type OverlayHost } from "./overlay-hosts.ts";
export {
  closeAssistantPanel,
  openAssistantPanel,
  useAssistantDocked,
  useAssistantPanelOpen,
} from "./assistant-open.ts";
export { useEscape } from "./use-escape.ts";
export { addTopBarAction, type TopBarAction } from "./top-bar-actions.ts";
export {
  closeOverlay,
  openOverlay,
  useOverlay,
  useOverlayOpen,
  type OverlayName,
} from "./overlay-state.ts";
export { useNarrowSidebarWhile } from "./sidebar-state.ts";
export { BarSlot } from "./bar-slot.ts";
export {
  BarMoreButton,
  BarPlace,
  PageBarButton,
  PageBarItem,
  type BarPlaceProps,
} from "./BarPlace.tsx";
export { useHideAppBar } from "./app-bar.ts";
export { TimeSlot } from "./TimeSlot.tsx";
export {
  addTimePart,
  timePlace,
  type TimePartHost,
  type TimePartView,
  type TimePlace,
} from "./time-parts.ts";
