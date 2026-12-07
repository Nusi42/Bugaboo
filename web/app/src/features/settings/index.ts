// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/settings";

export {
  ProjectSettingsSection,
  type ProjectSettingsSectionProps,
} from "./ProjectSettingsSection.tsx";
export { type SettingActions } from "./setting-actions.ts";
export { type ControlRenderer } from "./SettingRow.tsx";
export { SettingsForm, type SettingsFormProps } from "./SettingsForm.tsx";
export { AiPage } from "./AiPage.tsx";
export { AiAppsCard } from "./AiAppsCard.tsx";
export { NeverSentFields } from "./NeverSentFields.tsx";
export { OrganizationTopic, type OrganizationTopicProps } from "./OrganizationTopic.tsx";
export { ProjectAiSection } from "./ProjectAiSection.tsx";
export { AgentsPage } from "./AgentsPage.tsx";
export { SecurityPage } from "./SecurityPage.tsx";
export { SignInRulesPage } from "./SignInRulesPage.tsx";
export { ThemesPage } from "./ThemesPage.tsx";
export { useThemeControl } from "./theme-control.tsx";
export { WorkingHoursPage } from "./WorkingHoursPage.tsx";
export { KeepRulesPage } from "./KeepRulesPage.tsx";
export { ReadyMadePagesPage } from "./ReadyMadePagesPage.tsx";
export { ReadyMadePageScreen } from "./ReadyMadePageScreen.tsx";
export { OldRecords } from "./OldRecords.tsx";
export { DataExportsPage } from "./DataExportsPage.tsx";
// *My data* shows the same rules as *Keep and delete rules*, read only.
export { KeepRulesTables } from "./KeepRulesTables.tsx";
export { documentsKind, keepRulesOptions, periodText } from "./keep-rules.ts";
export { sourceInWords, wordsOf } from "./texts.ts";
export { useOrganizationSettings } from "./organization.ts";
export { SettingsFrame, TopicList, type TopicListProps } from "./SettingsFrame.tsx";
export { SettingsScreens, type SettingsScreensProps } from "./SettingsScreens.tsx";
