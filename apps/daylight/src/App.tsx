import { Navigate, Route, Routes } from "react-router-dom";
import { Shell } from "./components/Shell";
import { Article } from "./screens/Article";
import { Attestations } from "./screens/Attestations";
import { Desk } from "./screens/Desk";
import { Feed } from "./screens/Feed";
import { Inbox } from "./screens/Inbox";
import { Institution } from "./screens/Institution";
import { Outlet } from "./screens/Outlet";
import { Settings } from "./screens/Settings";
import { Check } from "./screens/Check";
import { Ledger } from "./screens/Ledger";
import { Bill, LegacyBillRedirect } from "./screens/Bill";
import { Civic } from "./screens/Civic";
import { ShareIntake } from "./components/ShareIntake";

/**
 * First run lands on the feed — no onboarding screen
 * (owner decision, 2026-09-13). Reading needs no identity
 * and no setup; "Publish" and "Send something to a reporter" are a
 * masthead action and Settings rows instead of a landing choice.
 */
export function App() {
  return (
    <>
      <ShareIntake />
      <Routes>
        <Route path="/" element={<Navigate to="/feed" replace />} />
        <Route element={<Shell />}>
          <Route path="/feed" element={<Feed />} />
          <Route path="/article/:ref" element={<Article />} />
          <Route path="/desk" element={<Desk />} />
          <Route path="/inbox" element={<Inbox />} />
          <Route path="/inbox/:channelId" element={<Inbox />} />
          <Route path="/attestations" element={<Attestations />} />
          <Route path="/outlet" element={<Outlet />} />
          <Route path="/outlet/institution" element={<Institution />} />
          <Route path="/check" element={<Check />} />
          <Route path="/ledger/:id" element={<Ledger />} />
          <Route path="/civic" element={<Civic />} />
          <Route path="/measure/*" element={<Bill />} />
          <Route path="/bill/:id" element={<LegacyBillRedirect />} />
          <Route path="/settings" element={<Settings />} />
        </Route>
        <Route path="*" element={<Navigate to="/feed" replace />} />
      </Routes>
    </>
  );
}
