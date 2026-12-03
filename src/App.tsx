import { useEffect } from "react";
import { LibraryView } from "./components/LibraryView";
import { LibraryPicker } from "./components/LibraryPicker";
import { SettingsPage } from "./components/SettingsPage";
import { Sidebar } from "./components/Sidebar";
import { useLibrary } from "./state/store";

function App() {
  const status = useLibrary((s) => s.status);
  const page = useLibrary((s) => s.page);

  useEffect(() => {
    useLibrary.getState().init();
  }, []);

  if (status === "loading") return null;
  if (status === "picker") {
    return (
      <div className="app">
        <LibraryPicker />
      </div>
    );
  }

  return (
    <div className="app">
      <Sidebar />
      <main className="main">{page === "settings" ? <SettingsPage /> : <LibraryView />}</main>
    </div>
  );
}

export default App;
